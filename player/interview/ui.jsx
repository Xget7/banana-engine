import { createRef, useImperativeHandle, useLayoutEffect, useRef, useState } from 'react';
import { flushSync } from 'react-dom';
import { createRoot } from 'react-dom/client';
import { paths, attach as start } from '../planner.js';
import { asSketch, keep, request, saved, validCard } from './runtime.js';

function Icon({ name }) {
  return (
    <svg
      aria-hidden="true"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={name === 'grip' ? 3 : 1.8}
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <path d={paths[name]} />
    </svg>
  );
}

function Action({ name, label, className, onClick }) {
  return (
    <button type="button" className={className} aria-label={label} title={label} onClick={onClick}>
      <Icon name={name} />
    </button>
  );
}

// The build controller owns live rows, job details, sound and placement.
function ProjectRail() {
  return (
    <>
      <aside aria-label="Banana planner">
        <header>
          <img src="./banana.svg" alt="" draggable={false} />
          <strong>Banana</strong>
          <span title="Builds reset on reload">Local</span>
          <button className="sound" type="button" aria-label="Interface sounds" />
        </header>
        <section className="project">
          <h2>
            BananaEngine{' '}
            <button type="button" className="tickets">
              <Icon name="tickets" />
              Quests
            </button>
          </h2>
        </section>
        <section className="builds" hidden>
          <nav>
            <button type="button" data-do="active">
              Active <span>0</span>
            </button>
            <button type="button" data-do="builds">
              Accepted <span>0</span>
            </button>
          </nav>
          <div className="roster" />
          <section className="task" aria-label="Selected build" hidden />
          <div className="controls">
            <small className="count" />
            <button type="button" data-do="all" aria-label="Pause or resume all" />
          </div>
        </section>
      </aside>
      <button type="button" data-do="toggle" aria-label="Toggle planner" />
    </>
  );
}

function Placement() {
  return (
    <div className="modes">
      <button
        type="button"
        data-do="point"
        data-sites="1"
        aria-pressed="false"
        title="Choose one location (Q)"
      >
        <Icon name="pin" />
        Point <kbd>Q</kbd>
      </button>
      <button
        type="button"
        data-do="many"
        data-sites="2"
        aria-pressed="false"
        title="Choose two locations (M)"
      >
        <Icon name="layers" />
        Many <kbd>M</kbd>
      </button>
    </div>
  );
}

function Composer({ ref, beforeOpen }) {
  const input = useRef(null),
    answer = useRef(null),
    toggle = useRef(null),
    panel = useRef(null);
  const [active, setActive] = useState(false),
    [card, setCard] = useState(saved);
  const [live, setLive] = useState(false),
    [editing, setEditing] = useState(false);
  const [issue, setIssue] = useState(''),
    [busy, setBusy] = useState(false);
  const pending = useRef(null),
    history = useRef([]),
    draft = useRef('');
  const editingLocally = editing && !live;
  const showActions = !!card?.brief && !busy && !editing;
  const asking = card?.move === 'ask' && !editing && !busy;
  const title = busy
    ? 'Thinking…'
    : editingLocally
      ? 'Local brief'
      : editing
        ? 'Edit brief'
        : card
          ? 'Game brief'
          : 'Game idea';
  const placeholder = editing
    ? 'Game brief'
    : asking
      ? 'Your answer'
      : card
        ? 'Change the idea'
        : 'Your game idea';
  const question = issue || (busy || editing ? '' : (card?.reply ?? 'What’s your game idea?'));

  useLayoutEffect(() => {
    if (active) {
      answer.current.focus({ preventScroll: true });
      panel.current.scrollTop = panel.current.scrollHeight;
    }
  }, [active, card, editing, issue, busy]);

  function leave() {
    pending.current?.abort();
    pending.current = null;
    setBusy(false);
    setActive(false);
    setEditing(false);
    setIssue('');
    answer.current.value = '';
    draft.current = '';
    requestAnimationFrame(() => toggle.current?.focus({ preventScroll: true }));
  }

  function update(next) {
    history.current.push(card);
    if (history.current.length > 20) history.current.shift();
    setCard(next);
    setEditing(false);
    setIssue('');
    answer.current.value = '';
  }

  async function send(data) {
    const current = new AbortController();
    pending.current = current;
    setBusy(true);
    setIssue('');
    try {
      const response = await request(
        data,
        AbortSignal.any([current.signal, AbortSignal.timeout(35000)]),
      );
      if (pending.current !== current) return;
      if (data.action === 'open') {
        setLive(response?.live === true);
        if (!response?.live) {
          setEditing(true);
          answer.current.value ||= card?.brief || '';
        }
      } else {
        if (!validCard(response)) throw Error('Invalid reply');
        if (response.move === 'stop') return leave();
        update(response);
      }
    } catch (error) {
      if (pending.current !== current) return;
      if (data.action === 'open') {
        setEditing(true);
        answer.current.value ||= card?.brief || '';
      } else if (error.message === 'busy') setIssue('Another interview turn is running.');
      else if (error.message === 'limit') setIssue('This session reached its interview limit.');
      else setIssue('Couldn’t reach the Interviewer. Your answer is still here.');
    } finally {
      if (pending.current === current) {
        pending.current = null;
        setBusy(false);
      }
    }
  }

  function open() {
    beforeOpen();
    setActive(true);
    setLive(false);
    answer.current.value = input.current.value;
    input.current.value = '';
    send({ action: 'open' });
  }
  function save(brief) {
    try {
      keep(brief);
    } catch {
      setIssue('Storage unavailable. Brief kept in this page.');
      return;
    }
    setCard(asSketch(brief));
    leave();
  }
  function skip() {
    if (card?.brief) update(asSketch(card.brief));
    else leave();
  }
  function submit() {
    if (pending.current) return;
    const message = answer.current.value.trim();
    if (!message) return answer.current.focus();
    if (!editing && /^(?:stop|cancel|par[aá]|detente)[.!]?$/i.test(message)) return leave();
    if (!editing && /^(?:skip|pasar|saltar)[.!]?$/i.test(message)) return skip();
    if (editing) {
      if (message.length > 2000) return setIssue('The brief is limited to 2,000 characters.');
      update(asSketch(message));
      if (!live) save(message);
    } else send({ action: 'reply', previous: card, message });
  }
  useImperativeHandle(ref, () => ({ active, submit, leave, open }));
  function undo() {
    if (!history.current.length) return;
    setCard(history.current.pop());
    setIssue('');
    answer.current.value = '';
  }
  function edit() {
    if (!editing) draft.current = answer.current.value;
    setEditing(!editing);
    setIssue('');
    answer.current.value = editing ? draft.current : card.brief;
  }
  function onKeyDown(event) {
    if (event.key === 'Enter' && !event.shiftKey && !event.nativeEvent.isComposing) {
      event.preventDefault();
      event.currentTarget.form.requestSubmit();
    }
  }

  return (
    <form aria-label={active ? 'Game interview' : 'Build'} className={active ? 'interviewing' : ''}>
      <output aria-live="polite" />
      <section className="idea-card" aria-label="Game idea" hidden={!active}>
        <div className="idea-actions">
          <Icon name="idea" />
          <b className="idea-heading">{title}</b>
          {!busy && !editing && history.current.length > 0 && (
            <Action className="idea-undo" name="undo" label="Undo" onClick={undo} />
          )}
          {live && card && !busy && !editing && (
            <Action
              className="idea-new"
              name="plus"
              label="New idea"
              onClick={() => update(null)}
            />
          )}
          {card?.brief &&
            !busy &&
            live &&
            (editing ? (
              <button type="button" className="idea-edit" onClick={edit}>
                Cancel
              </button>
            ) : (
              <Action className="idea-edit" name="edit" label="Edit brief" onClick={edit} />
            ))}
          <Action name="close" className="idea-close" label="Close" onClick={leave} />
        </div>
        <div ref={panel} className="idea-copy" aria-live="polite">
          <p className="idea-brief">{editing ? '' : card?.brief}</p>
          <p className="idea-line">{question}</p>
        </div>
      </section>
      <div className="prompt">
        <button type="button" className="emblem" aria-label="Move command bar">
          <Icon name="grip" />
        </button>
        <input
          ref={input}
          hidden={active}
          aria-label="Build command"
          placeholder="Build command"
          maxLength={6000}
          autoComplete="off"
        />
        <textarea
          ref={answer}
          hidden={!active}
          rows={1}
          maxLength={editing ? 2000 : 6000}
          readOnly={busy}
          placeholder={busy ? '' : placeholder}
          aria-label={placeholder}
          onKeyDown={onKeyDown}
        />
        <button
          type="submit"
          className="go"
          disabled={active && busy}
          aria-label={!active ? 'Build' : editing ? 'Save brief' : 'Send idea'}
        >
          <Icon name={editing ? 'check' : 'up'} />
        </button>
      </div>
      <div className="sites" hidden>
        <span role="status" />
        <button type="button" data-do="clear">
          Clear
        </button>
      </div>
      <div className="tools">
        <Placement />
        <button type="button" ref={toggle} className="idea-toggle" hidden={active} onClick={open}>
          <Icon name="idea" />
          {card ? 'Game brief' : 'Game idea'}
        </button>
        <button
          type="button"
          data-do="menu"
          aria-label="Builds"
          title="Builds"
          aria-expanded="false"
        >
          <Icon name="plus" />
        </button>
        <Action className="immerse" name="expand" label="Hide editor (F8)" />
        {asking && (
          <button type="button" className="idea-skip" onClick={skip}>
            Skip
          </button>
        )}
        {showActions && (
          <button type="button" className="idea-keep" onClick={() => save(card.brief)}>
            <Icon name="check" />
            Keep brief
          </button>
        )}
      </div>
      <div className="options" hidden />
    </form>
  );
}

function mount(root, beforeOpen) {
  const editor = createRoot(root);
  const ref = createRef();
  flushSync(() =>
    editor.render(
      <>
        <ProjectRail />
        <Composer ref={ref} beforeOpen={beforeOpen} />
      </>,
    ),
  );
  return {
    get active() {
      return ref.current.active;
    },
    open: () => ref.current.open(),
    leave: () => ref.current.leave(),
    submit: () => ref.current.submit(),
  };
}

export function attach(api) {
  return start(api, mount);
}
