import {
  createRef,
  useEffect,
  useImperativeHandle,
  useLayoutEffect,
  useRef,
  useState,
} from 'react';
import { flushSync } from 'react-dom';
import { createRoot } from 'react-dom/client';
import { paths, recipes, attach as start } from '../planner.js';
import { animateExample } from './runtime/example.js';
import { roles, workflow } from './runtime/workflow.js';
import { asSketch, remember, request, saved, validCard } from './runtime.js';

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

function CancelWork({ job, task, send }) {
  const [confirm, setConfirm] = useState(false);
  const label = task ? 'Cancel task' : 'Cancel job';
  return confirm ? (
    <div className="work-confirm">
      <span>{label}?</span>
      <button type="button" onClick={() => setConfirm(false)}>
        Keep
      </button>
      <button
        type="button"
        className="danger"
        onClick={() => send({ action: 'cancel', job, task })}
      >
        Confirm
      </button>
    </div>
  ) : (
    <button type="button" className="cancel-work" onClick={() => setConfirm(true)}>
      {label}
    </button>
  );
}

function WorkerTask({ job, task, send }) {
  const [draft, setDraft] = useState(null);
  const goal = draft?.trim();
  const field = useRef(null);
  const details = useRef(null);
  const [anchor, setAnchor] = useState(null);
  function reveal(event) {
    if (
      !send ||
      details.current.open ||
      !matchMedia('(min-width: 921px) and (hover: hover)').matches
    )
      return;
    const row = details.current.querySelector('summary').getBoundingClientRect();
    const rail = event.currentTarget.closest('aside').getBoundingClientRect();
    setAnchor({ left: rail.right - 18, top: row.top + row.height / 2 });
  }
  useEffect(() => {
    if (!anchor) return;
    const dismiss = () => setAnchor(null);
    const dismissKey = (event) => {
      if (event.key !== 'Escape') return;
      if (event.target.closest('.worker-hover')) details.current.querySelector('summary').focus();
      dismiss();
    };
    window.addEventListener('keydown', dismissKey);
    window.addEventListener('scroll', dismiss, true);
    window.addEventListener('resize', dismiss);
    return () => {
      window.removeEventListener('keydown', dismissKey);
      window.removeEventListener('scroll', dismiss, true);
      window.removeEventListener('resize', dismiss);
    };
  }, [anchor]);
  function expand(edit) {
    setAnchor(null);
    details.current.open = true;
    if (edit) setDraft(task.goal);
    else details.current.querySelector('summary').focus();
  }
  const editing = draft !== null && !!send;
  useLayoutEffect(() => {
    if (editing) field.current.focus();
  }, [editing]);
  return (
    <fieldset
      className="worker-row"
      onPointerEnter={reveal}
      onPointerLeave={() => setAnchor(null)}
      onFocus={(event) => {
        if (event.target.matches('summary:focus-visible')) reveal(event);
      }}
      onBlur={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget)) setAnchor(null);
      }}
    >
      <details
        ref={details}
        className="worker"
        data-task={task.id}
        onToggle={() => setAnchor(null)}
      >
        <summary>
          <Robot accent={{ models: '#0055ff', gameplay: '#ff6400', vfx: '#a400ff' }[task.role]} />
          <span>
            <b>{roles[task.role]}</b>
            <span data-state={task.state}>{task.state}</span>
          </span>
          <Icon name="right" />
        </summary>
        <div className="worker-detail">
          <small>
            {task.id}
            {task.attempt > 0 && ' / Attempt ' + task.attempt}
          </small>
          {!editing ? (
            <>
              <p>{task.goal}</p>
              {task.requests && <p className="worker-requests">{task.requests.join('\n')}</p>}
              {send && (
                <div className="work-actions">
                  <button type="button" onClick={() => setDraft(task.goal)}>
                    Edit goal
                  </button>
                  {task.state !== 'cancelled' && (
                    <CancelWork job={job} task={task.id} send={send} />
                  )}
                </div>
              )}
            </>
          ) : (
            <>
              <textarea
                ref={field}
                aria-label="Task goal"
                maxLength={2000}
                rows={4}
                value={draft}
                onChange={(event) => setDraft(event.target.value)}
                onKeyDown={(event) => {
                  if (event.key === 'Escape') setDraft(null);
                }}
              />
              <div className="work-actions">
                <button type="button" onClick={() => setDraft(null)}>
                  Discard
                </button>
                <button
                  type="button"
                  className="save-goal"
                  disabled={!goal || goal === task.goal}
                  onClick={async () => {
                    if (await send({ action: 'correct', job, task: task.id, goal })) setDraft(null);
                  }}
                >
                  Save goal
                </button>
              </div>
            </>
          )}
        </div>
      </details>
      {anchor && send && (
        <div className="worker-hover" style={anchor}>
          <fieldset aria-label={roles[task.role]}>
            <button type="button" onClick={() => expand(false)}>
              Open card
            </button>
            <button type="button" onClick={() => expand(true)}>
              <Icon name="edit" />
              Edit goal
            </button>
          </fieldset>
        </div>
      )}
    </fieldset>
  );
}

function WorkerJob({ job, send }) {
  const closed = ['accepted', 'cancelled'].includes(job.state);
  return (
    <article className="job" data-job={job.id}>
      <h3>
        {job.id}
        <span data-state={job.state}>{job.state}</span>
      </h3>
      {job.tasks.map((task) => (
        <WorkerTask key={task.id} job={job.id} task={task} send={closed ? null : send} />
      ))}
      {!closed && <CancelWork job={job.id} send={send} />}
    </article>
  );
}

function Robot({ accent = '#007aff' }) {
  return (
    <svg className="robot" viewBox="0 0 32 36" aria-hidden="true">
      <path d="M3 33v-4q0-6 13-6t13 6v4l-8 3H11Z" fill={accent} />
      <path d="m10 24 6 5 6-5-2 12h-8Z" fill="white" />
      <path d="M15 28h2l1 8h-4Z" fill="#050913" />
      <path d="M16 7V2" stroke="white" strokeWidth="2" />
      <circle cx="16" cy="2" r="2" fill={accent} />
      <rect x="2" y="11" width="28" height="9" rx="3" fill="#050913" />
      <rect x="5" y="5" width="22" height="19" rx="5" fill={accent} />
      <rect x="7" y="9" width="18" height="9" rx="3" fill="#020611" />
      <path d="M8 7h15" stroke="#fff" opacity=".45" />
      <path
        className="eyes"
        d="M11 12v3m10-3v3"
        stroke="#fff"
        strokeWidth="2.6"
        strokeLinecap="round"
      />
      <path d="M14 21h4" stroke="white" strokeWidth="1.5" strokeLinecap="round" />
    </svg>
  );
}

function Workers() {
  const [open, setOpen] = useState(false);
  const [jobs, setJobs] = useState([]);
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const request = useRef(null);
  const panel = useRef(null);

  async function send(data = { action: 'status' }, passive = false) {
    if (request.current?.writing || (request.current && passive)) return false;
    request.current?.controller.abort();
    const controller = new AbortController();
    const current = { controller, writing: data.action !== 'status' };
    request.current = current;
    setBusy(!passive);
    try {
      const result = await workflow(
        data,
        AbortSignal.any([controller.signal, AbortSignal.timeout(10000)]),
      );
      if (request.current !== current) return false;
      setJobs(result || []);
      setError(result === null ? 'Coordinator offline' : '');
      return result !== null;
    } catch {
      if (request.current === current)
        setError(current.writing ? 'Change unconfirmed' : 'Status unavailable');
      return false;
    } finally {
      if (request.current === current) {
        request.current = null;
        setBusy(false);
      }
    }
  }

  useEffect(() => {
    if (!open || error) return;
    const timer = setInterval(() => {
      if (!document.hidden && panel.current?.getClientRects().length) send(undefined, true);
    }, 3000);
    return () => clearInterval(timer);
  }, [open, error]);

  return (
    <div className="workers">
      <div className="team-tabs">
        <button
          type="button"
          className="rail-link worker-toggle"
          aria-expanded={open}
          aria-controls="worker-list"
          onClick={() => {
            if (!open) send();
            setOpen(!open);
          }}
        >
          Robots <span>{1 + jobs.reduce((sum, job) => sum + job.tasks.length, 0)}</span>
        </button>
        <button type="button" disabled>
          Friends
        </button>
      </div>
      <div className="team-heading">
        <Icon name="spark" />
        Active session
        <span>
          {1 +
            jobs
              .flatMap((job) => job.tasks)
              .filter((task) => ['running', 'waiting', 'pending'].includes(task.state)).length}
        </span>
      </div>
      <button type="button" className="rail-link interviewer" data-do="interview">
        <Robot />
        <span>
          Game Interviewer
          <span className="interview-state" />
        </span>
      </button>
      <div id="worker-list" ref={panel} hidden={!open}>
        <div className="worker-status">
          <span role="status">
            {error ||
              (busy
                ? 'Updating…'
                : jobs.length
                  ? jobs.length + (jobs.length === 1 ? ' job' : ' jobs')
                  : 'No jobs')}
          </span>
          <button type="button" aria-label="Refresh workers" disabled={busy} onClick={() => send()}>
            <Icon name="refresh" />
          </button>
        </div>
        <fieldset disabled={busy || !!error} aria-label="Worker jobs">
          {jobs.map((job) => (
            <WorkerJob key={job.id} job={job} send={send} />
          ))}
        </fieldset>
      </div>
    </div>
  );
}

function Profile({ ref }) {
  const [player, setPlayer] = useState(null);
  const [missing, setMissing] = useState(false);
  useImperativeHandle(ref, () => setPlayer, []);
  if (!player)
    return (
      <span className="local-profile">
        <span className="avatar">
          <Icon name="person" />
        </span>
        <b>Local</b>
      </span>
    );
  return (
    <div className="profile" title={'@' + player.name}>
      <span className="avatar" aria-hidden="true">
        {missing ? (
          player.name[0].toUpperCase()
        ) : (
          <img src={'/avatar/' + player.id + '.png'} alt="" onError={() => setMissing(true)} />
        )}
      </span>
      <b>{player.name}</b>
    </div>
  );
}

// The build controller owns live rows, job details, sound and placement.
function ProjectRail({ player, versions, restore, freeze, localWorld }) {
  const [frozen, setFrozen] = useState(false);
  const latest = versions.at(-1);
  const download = latest && 'data:text/plain;charset=utf-8,' + encodeURIComponent(latest.text);
  const [expanded, setExpanded] = useState(true);
  const [name, setName] = useState('');
  const account = useRef(null);
  const menu = useRef(null);
  useEffect(() => {
    const dismiss = (event) => {
      if (!menu.current?.open || menu.current.contains(event.target)) return;
      menu.current.open = false;
    };
    document.addEventListener('pointerdown', dismiss);
    document.addEventListener('focusin', dismiss);
    return () => {
      document.removeEventListener('pointerdown', dismiss);
      document.removeEventListener('focusin', dismiss);
    };
  }, []);
  useImperativeHandle(
    player,
    () => (identity) => {
      setName(identity.name);
      account.current(identity);
    },
    [],
  );

  return (
    <>
      <aside aria-label="Banana workspace">
        <header>
          <img src="./banana.svg" alt="" draggable={false} />
          <strong>Banana</strong>
        </header>
        <section className="versions">
          <div className="project-name">
            <b>{name || 'Untitled game'}</b>
            {download && (
              <a href={download} download="game-brief.txt" aria-label="Download brief">
                <Icon name="download" />
              </a>
            )}
          </div>
          {latest ? (
            <>
              <button
                type="button"
                className="revision current"
                aria-expanded={versions.length > 1 ? expanded : undefined}
                onClick={() => setExpanded(!expanded)}
                data-do={versions.length === 1 ? 'interview' : undefined}
              >
                <b>v{latest.number}</b>
                <span>{latest.text}</span>
                {versions.length > 1 && <Icon name="right" />}
              </button>
              {expanded &&
                versions
                  .slice(0, -1)
                  .reverse()
                  .map((version) => (
                    <button
                      type="button"
                      className="revision"
                      key={version.number}
                      onClick={() => restore(version.text)}
                    >
                      <span>v{version.number}</span>
                      <span>{version.text}</span>
                      {version.time && <time>{version.time}</time>}
                    </button>
                  ))}
            </>
          ) : (
            <button type="button" className="revision current" data-do="interview">
              <Icon name="idea" />
              Game idea
            </button>
          )}
        </section>
        <div className="rail-scroll">
          <section className="workflow" aria-label="Workflow">
            <Workers />
          </section>
          <section className="project">
            <h2>Local builds</h2>
            <button type="button" className="rail-link tickets">
              <Icon name="tickets" />
              Quests
            </button>
            <button
              type="button"
              className="rail-link"
              data-do="models"
              aria-controls="models"
              aria-expanded="false"
            >
              <Icon name="models" />
              Models
            </button>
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
        </div>
        <footer>
          <div className="profile-row">
            <Profile ref={account} />
            <button className="sound" type="button" aria-label="Interface sounds" />
            <button
              type="button"
              className="hide-editor"
              aria-label="Hide editor"
              onClick={() => document.querySelector('#planner .immerse').click()}
            >
              <Icon name="expand" />
            </button>
          </div>
          <button type="button" className="brief-link" data-do="interview">
            <Icon name="idea" />
            {latest ? 'Game brief' : 'Game idea'}
          </button>
        </footer>
      </aside>
      <button type="button" data-do="toggle" aria-label="Toggle planner" />
      <div className="game-actions">
        <button
          type="button"
          className="freeze"
          aria-pressed={frozen}
          onClick={() => {
            freeze(!frozen);
            setFrozen(!frozen);
          }}
        >
          <Icon name="pause" />
          Freeze Game
          <span />
        </button>
        <details className="export-menu" ref={menu}>
          <summary>
            <Icon name="download" />
            Export
          </summary>
          <div>
            {localWorld && (
              <a
                href="/world"
                download
                onClick={() => {
                  menu.current.open = false;
                }}
              >
                Original place
              </a>
            )}
            {download && (
              <a
                href={download}
                download="game-brief.txt"
                onClick={() => {
                  menu.current.open = false;
                }}
              >
                Game brief
              </a>
            )}
            {!localWorld && !download && <span>Nothing to export</span>}
          </div>
        </details>
        <button type="button" className="toolbar-grip" aria-label="Move game controls">
          <Icon name="grip" />
        </button>
      </div>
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

function PlayExample({ answer }) {
  const scene = useRef(null);
  const [choice, setChoice] = useState(null);
  const [won, setWon] = useState(false);
  useLayoutEffect(() => animateExample(scene.current, choice, () => setWon(true)), [choice]);

  function play(next) {
    setWon(false);
    setChoice(next);
    answer.current.focus({ preventScroll: true });
  }

  return (
    <fieldset className="example-scene" aria-label="Playable example">
      <canvas ref={scene} width="320" height="80" aria-label="A cat and a flag on two islands" />
      <div className="example-line" aria-live="polite">
        {choice ? (
          <>
            <span>
              {choice === 'bridge'
                ? 'Players hit a switch and a bridge grows.'
                : 'Players hit a switch and fly to the flag.'}
            </span>
            <button type="button" onClick={() => play(null)}>
              <Icon name={won ? 'check' : 'undo'} /> {won ? 'Play again' : 'Reset'}
            </button>
          </>
        ) : (
          <>
            <span>Players hit a switch…</span>
            <button type="button" onClick={() => play('bridge')}>
              A bridge grows
            </button>
            <button type="button" onClick={() => play('fly')}>
              They fly
            </button>
          </>
        )}
      </div>
    </fieldset>
  );
}

function Miniature({ kind }) {
  const day = kind === 'tree' || kind === 'bench';
  return (
    <svg viewBox="0 0 100 72" aria-hidden="true">
      <path fill={day ? '#009dff' : '#001455'} d="M0 0h100v72H0z" />
      <path fill={day ? '#00daff' : '#002899'} d="m0 27 21-12 12 12L58 6l24 20 18-9v42H0Z" />
      <path fill={day ? '#00903c' : '#0050df'} d="M0 35 22 24l17 7 26-9 35 14v28H0Z" />
      <path fill={day ? '#00c455' : '#001438'} d="M0 39h100v33H0z" />
      <path fill="#0005" d="m12 57 50-7 29 6-50 8Z" />
      {kind === 'tree' && (
        <>
          <path fill="#ff5a00" d="M36 47h29l-4 14H40Z" />
          <path fill="#713100" d="M47 20h7v30h-7Z" />
          <path fill="#003b1b" d="M25 37 50 6l25 31-25 6Z" />
          <path fill="#00ff48" d="M25 30 50 5v33l-25-1Z" />
          <path fill="#009b27" d="M50 5 70 21l5 16-25 1Z" />
          <path fill="#7aff00" d="M27 25 50 4l18 14-18 6Z" />
        </>
      )}
      {kind === 'bench' && (
        <>
          <path stroke="#131829" strokeWidth="5" d="M25 58V24m49 34V24M20 62V48m49 14V48" />
          <path stroke="#ff6300" strokeWidth="7" d="M21 27h58m-58 9h58" />
          <path fill="#ffb000" d="M22 42h59l-10 8H12Z" />
          <path fill="#9c3100" d="M12 50h59v4H12Z" />
        </>
      )}
      {kind === 'lights' && (
        <>
          <path stroke="#000615" strokeWidth="5" d="M50 55V14m-24 9v-8h48v8M41 56h18" />
          <path stroke="#ffe600" strokeWidth="8" d="M19 24h14m34 0h14" />
          <path fill="#ffcc0066" d="m20 28-13 33h40L32 28Zm48 0L53 61h40L80 28Z" />
          <path stroke="#fff" strokeWidth="3" d="M19 24h14m34 0h14" />
        </>
      )}
      {kind === 'path' && (
        <>
          <path fill="#0055ff" stroke="#0ff" strokeWidth="3" d="M8 75 44 36h14l34 39Z" />
          <path stroke="#000b2f" strokeWidth="3" d="M34 45h33M24 53h51M15 63h70" />
          <path stroke="white" strokeWidth="2" d="m22 72 25-34m34 34L55 38" />
        </>
      )}
    </svg>
  );
}

function Visuals({ answer, dismiss }) {
  const [query, setQuery] = useState('');
  const search = useRef(null);
  useLayoutEffect(() => {
    search.current.focus({ preventScroll: true });
  }, []);
  const matches = Object.keys(recipes).filter((kind) =>
    (' ' + recipes[kind][0].toLowerCase()).includes(' ' + query.trim().toLowerCase()),
  );
  useEffect(() => {
    const close = (event) => {
      if (event.type === 'keydown') {
        if (event.key !== 'Escape') return;
        answer.current.focus();
      } else if (event.target.closest('.visual-options, .visuals')) return;
      dismiss(false);
    };
    window.addEventListener('keydown', close);
    document.addEventListener('pointerdown', close);
    return () => {
      window.removeEventListener('keydown', close);
      document.removeEventListener('pointerdown', close);
    };
  }, [answer, dismiss]);
  function add(kind) {
    const text = answer.current;
    const prefix =
      text.selectionStart && !/\s/.test(text.value[text.selectionStart - 1]) ? ' ' : '';
    const suffix = text.value.slice(text.selectionEnd);
    const label = prefix + recipes[kind][0].toLowerCase() + (/^\w/.test(suffix) ? ' ' : '');
    if (
      text.value.length - (text.selectionEnd - text.selectionStart) + label.length <=
      text.maxLength
    ) {
      text.setRangeText(label, text.selectionStart, text.selectionEnd, 'end');
      dismiss(false);
    }
    text.focus();
  }
  return (
    <section className="visual-options" aria-label="Visuals">
      <div>
        <button type="button" data-do="models" onClick={() => dismiss(false)}>
          <Icon name="models" />
          Models
        </button>
        <input
          ref={search}
          type="search"
          aria-label="Search visuals"
          placeholder="Search"
          value={query}
          onChange={(event) => setQuery(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === 'Enter' && !event.nativeEvent.isComposing) {
              event.preventDefault();
              if (matches.length === 1) add(matches[0]);
            }
          }}
        />
        <Action
          name="close"
          label="Close visuals"
          onClick={() => {
            dismiss(false);
            answer.current.focus();
          }}
        />
      </div>
      {matches.map((kind) => (
        <button type="button" key={kind} className="scene-pick" onClick={() => add(kind)}>
          <Miniature kind={kind} />
          {recipes[kind][0]}
        </button>
      ))}
      {!matches.length && <span role="status">No matches</span>}
    </section>
  );
}

function Composer({ ref, beforeOpen, record }) {
  const input = useRef(null),
    answer = useRef(null),
    toggle = useRef(null),
    panel = useRef(null);
  const [expanded, setExpanded] = useState(false),
    [card, setCard] = useState(saved);
  const [example, setExample] = useState(false);
  const [visuals, setVisuals] = useState(false);
  const [live, setLive] = useState(false),
    [editing, setEditing] = useState(false);
  const [issue, setIssue] = useState(''),
    [busy, setBusy] = useState(false);
  const pending = useRef(null),
    history = useRef([]),
    draft = useRef('');
  const active = expanded || !card;
  const editingLocally = editing && !live;
  const asking = card?.move === 'ask' && !editing && !busy;
  const status = busy
    ? 'Thinking…'
    : editingLocally
      ? 'Local brief'
      : editing
        ? 'Edit brief'
        : 'Game brief';
  const placeholder = editing
    ? 'Game brief'
    : asking
      ? 'Your answer'
      : card
        ? 'Change the idea'
        : 'Your game idea';
  const title = busy || editing ? status : card ? card.reply || status : 'What’s your game idea?';
  const description = asking && card.description;
  function toggleExample() {
    setVisuals(false);
    setExample(!example);
  }
  const phase = busy
    ? 'thinking'
    : issue
      ? 'error'
      : !card
        ? 'idea'
        : card.move === 'sketch'
          ? 'brief'
          : 'question';

  useLayoutEffect(() => {
    if (active) {
      answer.current.focus({ preventScroll: true });
      for (const text of panel.current.children) text.scrollTop = 0;
    }
  }, [active, card, editing, issue, busy]);

  function leave() {
    pending.current?.abort();
    pending.current = null;
    setBusy(false);
    setVisuals(false);
    setExample(false);
    setExpanded(false);
    setEditing(false);
    setIssue('');
    if (card || !busy) answer.current.value = '';
    draft.current = '';
    requestAnimationFrame(() => toggle.current?.focus({ preventScroll: true }));
  }

  function show(next) {
    setExpanded(true);
    setCard(next);
    setEditing(false);
    answer.current.value = '';
    const stored = remember(next);
    record(next?.brief);
    setIssue(stored ? '' : 'Storage unavailable. Changes last until reload.');
    return stored;
  }

  function update(next) {
    history.current.push(card);
    if (history.current.length > 20) history.current.shift();
    return show(next);
  }

  async function send(data) {
    const current = new AbortController();
    pending.current = current;
    setBusy(true);
    setVisuals(false);
    setExample(false);
    setIssue('');
    try {
      const signal = AbortSignal.any([current.signal, AbortSignal.timeout(35000)]);
      if (data.action === 'reply' && !card && !live) {
        const availability = await request({ action: 'open' }, signal);
        if (pending.current !== current) return;
        if (availability.live === false) {
          if (data.message.length > 2000)
            return setIssue('The brief is limited to 2,000 characters.');
          if (update(asSketch(data.message))) leave();
          return;
        }
        if (availability.live !== true) throw Error('Invalid interview status');
        setLive(true);
      }
      const response = await request(data, signal);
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
    setExpanded(true);
    setLive(false);
    answer.current.value = input.current.value;
    input.current.value = '';
    send({ action: 'open' });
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
      const stored = update(asSketch(message));
      if (!live && stored) leave();
    } else send({ action: 'reply', previous: card, message });
  }
  useImperativeHandle(ref, () => ({
    active,
    starting: !card,
    submit,
    leave,
    open,
    restore(text) {
      if (pending.current) return;
      beforeOpen();
      update(asSketch(text));
      if (!live) send({ action: 'open' });
    },
  }));
  function undo() {
    if (!history.current.length) return;
    show(history.current.pop());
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
    <form
      data-interview={phase}
      data-opening={!card && !busy && !issue}
      aria-label={active ? 'Game interview' : 'Build'}
      className={active ? 'interviewing' : ''}
    >
      <button
        type="button"
        className="chat-avatar"
        aria-label="Game Interviewer"
        data-do="interview"
      >
        <svg className="guide" viewBox="0 0 40 40" aria-hidden="true">
          <path fill="#0055ff" d="M20 1 36 18l2 9-7 8-11 3L9 35l-7-8 2-9Z" />
          <path fill="#00c8ff" d="m20 1 8 9-8 11-8-11Z" />
          <path fill="#fff" d="m20 1-1 11-7-2Z" />
          <path fill="#0090ff" d="M20 1v20l8-11Z" />
          <path fill="#00133d" d="m11 13 9 10 9-10 7 10-4 8-12 5-12-5-4-8Z" />
          <path fill="#000815" d="M7 24q3-11 11 0t15 0q-1 10-13 10T7 24" />
          <path
            className="eyes"
            d="m10 23 5 3m15-3-5 3"
            stroke="#00ffff"
            strokeWidth="4.5"
            strokeLinecap="round"
          />
          <path
            d="M16 30q4 4 8 0"
            fill="none"
            stroke="#00c8ff"
            strokeWidth="2"
            strokeLinecap="round"
          />
        </svg>
      </button>
      <output aria-live="polite" />
      <section className="idea-card" aria-label="Game idea" hidden={!active}>
        <div ref={panel} className="idea-copy" aria-live="polite">
          <h2 className="idea-heading">
            <button type="button" aria-keyshortcuts="ArrowUp ArrowDown ArrowLeft ArrowRight Home">
              {title}
            </button>
          </h2>
          {description ? (
            <p className="idea-description">{description}</p>
          ) : (
            !editing && !busy && card?.brief && <p className="idea-brief">{card.brief}</p>
          )}
          {issue && <p role="alert">{issue}</p>}
        </div>
        <div className="idea-actions">
          {!busy && !editing && history.current.length > 0 && (
            <Action className="idea-undo" name="undo" label="Undo" onClick={undo} />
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
          {(card || busy) && (
            <Action
              name="close"
              className="idea-close"
              label={busy ? 'Cancel' : 'Close'}
              onClick={leave}
            />
          )}
        </div>
        {!card && !busy && example && <PlayExample answer={answer} />}
      </section>
      <div className="composer-controls">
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
            placeholder={busy ? '' : !card ? title : placeholder}
            aria-label={placeholder}
            onKeyDown={onKeyDown}
          />
          <button
            type="submit"
            className="go"
            disabled={active && busy}
            aria-label={!active ? 'Build' : editing ? 'Save brief' : 'Send idea'}
          >
            <Icon name={editing ? 'check' : 'send'} />
          </button>
        </div>
        <div className="chat-drag" hidden={!!card || busy}>
          <button
            type="button"
            className="visuals"
            aria-expanded={visuals}
            onClick={() => setVisuals(!visuals)}
          >
            <span aria-hidden="true">
              <Miniature kind="tree" />
              <Miniature kind="bench" />
              <Miniature kind="path" />
            </span>
            Visuals
          </button>
          <button
            className="lift"
            type="button"
            aria-label={example ? 'Collapse example' : 'Expand example'}
            aria-expanded={example}
            onClick={toggleExample}
          >
            <Icon name="right" />
          </button>
          <button
            type="button"
            className="example-toggle"
            aria-expanded={example}
            onClick={toggleExample}
          >
            <Icon name={example ? 'close' : 'play'} />
            {example ? 'Hide example' : 'Play example'}
          </button>
          <button type="button" className="chat-grip" aria-label="Move interview">
            <Icon name="grip" />
          </button>
          {visuals && <Visuals answer={answer} dismiss={setVisuals} />}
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
            Game brief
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
        </div>
      </div>
      <div className="options" hidden />
    </form>
  );
}

function Workspace({ player, composer, beforeOpen, freeze, localWorld }) {
  const [versions, setVersions] = useState(() => {
    const card = saved();
    return card ? [{ number: 1, text: card.brief }] : [];
  });
  function record(text) {
    const time = new Date().toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
    setVersions((previous) => {
      if (!text) return [];
      const last = previous.at(-1);
      if (last?.text === text) return previous;
      return [...previous.slice(-19), { number: (last?.number || 0) + 1, text, time }];
    });
  }
  return (
    <>
      <ProjectRail
        player={player}
        versions={versions}
        restore={(text) => composer.current.restore(text)}
        freeze={freeze}
        localWorld={localWorld}
      />
      <Composer ref={composer} beforeOpen={beforeOpen} record={record} />
    </>
  );
}

function mount(root, beforeOpen, freeze, localWorld) {
  const editor = createRoot(root);
  const ref = createRef();
  const player = createRef();
  flushSync(() =>
    editor.render(
      <Workspace
        player={player}
        composer={ref}
        beforeOpen={beforeOpen}
        freeze={freeze}
        localWorld={localWorld}
      />,
    ),
  );
  return {
    showPlayer: (identity) => player.current(identity),
    get starting() {
      return ref.current.starting;
    },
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
