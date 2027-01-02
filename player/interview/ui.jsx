import { motion } from 'motion/react';
import {
  createRef,
  Fragment,
  useEffect,
  useId,
  useImperativeHandle,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from 'react';
import { createPortal, flushSync } from 'react-dom';
import { createRoot } from 'react-dom/client';
import { paths, attach as start } from '../planner.js';
import {
  buildArea,
  building,
  caption,
  carrier,
  crew,
  holder,
  present,
  stepLabel,
  stepState,
  working,
} from './runtime/crew.js';
import { imageTypes, pastedImages, readImage } from './runtime/images.js';
import {
  aimAtObjects,
  continueBuild,
  correct,
  dismissQuestion,
  markObjects,
  matching,
  mention,
  moving,
  prompt,
  questions,
  recipient,
  shortLabel,
  targetName,
} from './runtime/omnibox.js';
import { connections, flows, lead, thingGroups, thingStates } from './runtime/overview.js';
import { received, savedRequests, saveRequests } from './runtime/retries.js';
import { revise, sections } from './runtime/sections.js';
import {
  approve,
  draw,
  hud,
  live,
  mountUnits,
  rateBuild,
  robotThread,
  roles,
  undo,
  workflow,
} from './runtime/workflow.js';
import { asSketch, remember, request, saved, signIn, takeDraft, validCard } from './runtime.js';

const faces = [
  'interviewer',
  'designer',
  'planner',
  'models',
  'map',
  'gameplay',
  'ui',
  'vfx',
  'sfx',
  'animation',
  'testing',
  'supervisor',
];

function Robot({ role }) {
  const face = faces.indexOf(role);
  if (face < 0) return <img className="robot" src="./banana.png" alt="" draggable={false} />;
  return <span aria-hidden="true" className="robot" data-role={role} style={{ '--face': face }} />;
}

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

function preview(work, job) {
  if (!job) return null;
  const draft = work?.drafts?.find((item) => item.job === job);
  if (!draft) return null;
  const review = work.reviews.find((item) => item.job === job);
  const photos = (draft.photos ?? review?.photos ?? []).slice(0, 4);
  return { photos };
}

function Progress({ done, total }) {
  if (!(total > 1)) return <progress className="robot-bar" aria-label="Working" />;
  return <progress className="robot-bar" aria-label="Finished tasks" value={done} max={total} />;
}

function Pill({ robot }) {
  return (
    <>
      <Robot role={robot.role} />
      <span>
        <b>{caption(robot)}</b>
        {(robot.step === 'work' || robot.step === 'playtesting') && (
          <Progress done={robot.done} total={robot.total} />
        )}
      </span>
    </>
  );
}

function PreviewPicture({ photo }) {
  return (
    <span className="preview-picture">
      <img src={photo.url} width="160" height="90" alt="" draggable={false} />
    </span>
  );
}

function MapPreview({ robot, photos }) {
  if (photos.length) return <PreviewPicture photo={photos.at(-1)} />;
  return (
    <span className="preview-say">
      <small>Map preview</small>
      <b>{caption(robot)}</b>
    </span>
  );
}

function RobotChat({ project, selection, close, drafts }) {
  const { robot, mode } = selection;
  const { job, task, role } = robot;
  const current = project.crew.find((item) => item.job === job && item.task?.id === task.id);
  const build = project.jobs?.find((item) => item.id === job);
  const target = build?.tasks.find((item) => item.id === task.id);
  const name = project.nameOf(role) ?? role;
  const title = robot.request ?? robot.title ?? name;
  const closed = !target || ['accepted', 'cancelled'].includes(build.state);
  const field = useRef(null);
  const keep = useRef(null);
  const feed = useRef(null);
  const key = job + '/' + task.id;
  const [thread, setThread] = useState(null);
  const [draft, setDraft] = useState(() => drafts.get(key)?.message ?? '');
  function write(message) {
    if (message) drafts.set(key, { message });
    else drafts.delete(key);
    setDraft(message);
  }
  const [edit, setEdit] = useState(null);
  const [confirm, setConfirm] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const editing = edit !== null;
  const value = editing ? edit : draft;
  const goal = target?.goal ?? task.goal;
  const latest = thread?.rows.at(-1)?.seq;
  const follow = useRef(true);
  const [logs, setLogs] = useState(false);
  useLayoutEffect(() => {
    setEdit(mode === 'edit' ? goal : null);
    setConfirm(mode === 'kick');
    setLogs(mode === 'logs');
  }, [selection]);
  useLayoutEffect(() => {
    if (confirm) keep.current?.focus();
    else if (logs || closed) feed.current.focus();
    else if (editing) field.current?.select();
    else field.current?.focus();
  }, [selection, editing, logs, confirm, closed]);
  useLayoutEffect(() => {
    if (follow.current) feed.current.scrollTop = feed.current.scrollHeight;
  }, [latest, busy, logs]);
  useEffect(() => {
    if (busy) return;
    const controller = new AbortController();
    robotThread(job, task.id, {}, controller.signal)
      .then((data) => {
        if (!controller.signal.aborted) setThread(data);
      })
      .catch(() => {
        if (!controller.signal.aborted && !thread) setError('Chat unavailable');
      });
    return () => controller.abort();
  }, [job, task.id, project.activity, busy]);
  async function submit() {
    const message = value.trim();
    if (!message || busy || closed || (editing && message === goal)) return;
    setBusy(true);
    setError('');
    follow.current = true;
    try {
      if (editing) {
        await project.edit(robot, message);
        setEdit(null);
      } else {
        const pending = drafts.get(key);
        const turn = pending?.id ? pending : { id: crypto.randomUUID(), message };
        drafts.set(key, turn);
        setThread(await robotThread(job, task.id, turn));
        if (drafts.get(key) === turn) write('');
      }
    } catch {
      setError(editing ? 'Change unconfirmed' : 'Message not confirmed');
    } finally {
      setBusy(false);
      field.current?.focus();
    }
  }
  const [now, setNow] = useState(Date.now);
  const since = current && working(current) && (current.since ?? thread?.rows[0]?.at);
  useEffect(() => {
    if (!since) return;
    const timer = setInterval(() => setNow(Date.now()), 15000);
    return () => clearInterval(timer);
  }, [since]);
  const info = thread?.calls ? [thread.calls + (thread.calls === 1 ? ' call' : ' calls')] : [];
  if (since && now - since >= 60000) info.unshift(duration(now - since));
  if (thread?.costMicroUsd !== undefined) info.push('$' + (thread.costMicroUsd / 1e6).toFixed(2));
  const state = current ? caption(current) : (target?.state ?? 'Closed');
  const location = target?.location;
  return (
    <section
      className="robot-chat"
      data-role={role}
      aria-label={'Chat with ' + name}
      onKeyDown={(event) => {
        if (event.key !== 'Escape' || event.nativeEvent.isComposing) return;
        event.preventDefault();
        event.stopPropagation();
        if (confirm) setConfirm(false);
        else if (editing) setEdit(null);
        else close();
      }}
    >
      <div className="robot-heading">
        <Robot role={role} />
        <div>
          <h3 title={title} dir="auto">
            {title}
          </h3>
          <div className="robot-metrics">
            <span>{state}</span>
            {info.map((text) => (
              <span key={text}>{text}</span>
            ))}
          </div>
          {current && building(current) && <Progress done={current.done} total={current.total} />}
        </div>
        {location && (
          <button
            type="button"
            aria-label="Teleport"
            onClick={(event) => teleport(event, location)}
          >
            <Icon name="pin" />
          </button>
        )}
        <button type="button" aria-label="Close chat" onClick={close}>
          <Icon name="close" />
        </button>
      </div>
      <div className="robot-goal">
        <details>
          <summary>
            <Icon name="right" />
            Whole goal
          </summary>
          <p dir="auto">{goal}</p>
        </details>
        {!closed && (
          <button
            type="button"
            className="robot-edit"
            disabled={busy}
            onClick={() => {
              setEdit(editing ? null : goal);
              setConfirm(false);
              setLogs(false);
            }}
          >
            {editing ? 'Discard' : 'Edit prompt'}
          </button>
        )}
        {!closed && (
          <button type="button" disabled={busy} onClick={() => setConfirm(true)}>
            Kick
          </button>
        )}
      </div>
      <div
        className="robot-feed"
        ref={feed}
        role="log"
        aria-label="Task activity"
        tabIndex={-1}
        onScroll={({ currentTarget: node }) => {
          follow.current = node.scrollHeight - node.scrollTop - node.clientHeight < 48;
        }}
      >
        <div className="robot-request" dir="auto">
          {robot.request ?? goal}
        </div>
        {thread?.rows.map((row) =>
          row.activity ? (
            <div className="robot-event" key={row.seq}>
              <span>{row.activity}</span>
              {row.at && (
                <time>
                  {new Date(row.at).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}
                </time>
              )}
            </div>
          ) : (
            !logs && (
              <Fragment key={row.seq}>
                <div className="robot-request" dir="auto">
                  {row.message}
                </div>
                <div className="robot-answer" dir="auto">
                  {row.answer}
                </div>
              </Fragment>
            )
          ),
        )}
        {busy && !editing && !confirm && (
          <div className="robot-request" dir="auto">
            {draft}
          </div>
        )}
        {busy && <span role="status" aria-label="Working" className="robot-spin" />}
      </div>
      {error && <p role="alert">{error}</p>}
      {confirm ? (
        <div className="robot-composer">
          <strong>{robot.total > 1 ? 'Kick the whole team?' : 'Kick ' + name + '?'}</strong>
          <button type="button" ref={keep} disabled={busy} onClick={() => setConfirm(false)}>
            Keep
          </button>
          <button
            type="button"
            disabled={busy}
            className="danger"
            onClick={async () => {
              setBusy(true);
              try {
                await project.kick(job);
                close();
              } catch {
                setError('Could not cancel');
                setBusy(false);
              }
            }}
          >
            Kick
          </button>
        </div>
      ) : logs ? (
        <div className="robot-composer">
          <button type="button" onClick={() => project.talk(robot)}>
            Back to chat
          </button>
        </div>
      ) : (
        !closed && (
          <div className="robot-composer">
            <textarea
              ref={field}
              aria-label={editing ? 'Task goal' : 'Ask ' + name}
              placeholder={editing ? undefined : 'Tell the robot something'}
              dir="auto"
              rows={editing ? 5 : 1}
              maxLength={2000}
              value={value}
              readOnly={busy}
              onChange={(event) => (editing ? setEdit : write)(event.target.value)}
              onKeyDown={(event) => {
                if (
                  event.key === 'Enter' &&
                  !event.nativeEvent.isComposing &&
                  !event.shiftKey &&
                  !editing
                ) {
                  event.preventDefault();
                  submit();
                }
              }}
            />
            <button
              type="button"
              className="robot-send"
              disabled={!value.trim() || busy || (editing && value.trim() === goal)}
              onClick={submit}
            >
              {editing ? 'Save' : 'Send'}
            </button>
          </div>
        )
      )}
    </section>
  );
}

function teleport(event, location) {
  event.currentTarget.dispatchEvent(
    new CustomEvent('banana-teleport', { detail: location, bubbles: true }),
  );
}

function Steer({ role, many, ask, kick }) {
  const [busy, setBusy] = useState(false);
  const [sure, setSure] = useState(false);
  const [error, setError] = useState('');
  async function act(run) {
    setBusy(true);
    setError('');
    try {
      await run();
    } catch {
      setError('Not sent');
    }
    setBusy(false);
  }
  return (
    <div className="robot-steer">
      {sure ? (
        <>
          <span>Kick the whole team?</span>
          <button type="button" onClick={() => setSure(false)}>
            Keep
          </button>
          <button type="button" className="danger" disabled={busy} onClick={() => act(kick)}>
            Kick
          </button>
        </>
      ) : (
        <>
          <button type="button" className="robot-ask" onClick={ask}>
            Ask Robot...
          </button>
          <button
            type="button"
            className="robot-kick"
            disabled={busy}
            onClick={() => (many ? setSure(true) : act(kick))}
          >
            Kick
            <Robot role={role} />
          </button>
        </>
      )}
      {error && <p role="alert">{error}</p>}
    </div>
  );
}

function RobotCard({ robot, name, map, ask, kick, close }) {
  const { role, job, goal, done, total, progress } = robot;
  const title = goal ?? name;
  const photos = map?.photos ?? [];
  return (
    <>
      {photos.length > 0 && (
        <div className="robot-photos" data-count={photos.length}>
          {photos.map((photo, index) => (
            <img key={index} src={photo.url} alt={'Photo ' + (index + 1)} />
          ))}
        </div>
      )}
      <div className="robot-panel">
        <header>
          <span className="robot-spin" aria-hidden="true" />
          <b dir="auto" title={goal}>
            {title}
          </b>
          <button type="button" className="robot-fold" aria-label="Close" onClick={close}>
            <Icon name="fold" />
          </button>
        </header>
        <p>{caption(robot)}</p>
        {(total > 1 || progress?.step || robot.step === 'playtesting') && (
          <Progress done={done} total={total} />
        )}
        {job && robot.task && (
          <Steer key={job + robot.task.id} role={role} many={total > 1} ask={ask} kick={kick} />
        )}
      </div>
    </>
  );
}

const ideas = [
  ['house', 'Build a small house'],
  ['path', 'Lay a stone path'],
  ['fence', 'Put up a fence'],
  ['hill', 'Raise a hill'],
  ['tree', 'Plant a row of trees'],
  ['pond', 'Dig a pond'],
  ['lamp', 'Add street lamps'],
  ['bench', 'Place a bench'],
  ['fire', 'Light a campfire'],
  ['tower', 'Build a lookout tower'],
];
const drift = 16;
const lift = 29;
const gap = 8;

function useReducedMotion() {
  const [query] = useState(() => matchMedia('(prefers-reduced-motion: reduce)'));
  const [reduced, setReduced] = useState(query.matches);
  useEffect(() => {
    const change = () => setReduced(query.matches);
    query.addEventListener('change', change);
    return () => query.removeEventListener('change', change);
  }, []);
  return reduced;
}

function Ideas({ choose }) {
  const row = useRef(null);
  const still = useReducedMotion();
  useLayoutEffect(() => {
    const el = row.current;
    const first = el.firstElementChild;
    const copy = el.children[ideas.length];
    const half = copy ? copy.offsetLeft - first.offsetLeft : 0;
    let at = Math.max(half - (el.clientWidth - first.offsetWidth) / 2, 0);
    el.scrollLeft = at;
    if (!half) return;
    let frame, last;
    function step(now) {
      frame = requestAnimationFrame(step);
      const passed = Math.min(now - (last ?? now), 100);
      last = now;
      if (el.matches(':hover, :focus-within')) {
        at = el.scrollLeft;
        return;
      }
      at = (at + (drift * passed) / 1000) % half;
      el.scrollLeft = at;
    }
    frame = requestAnimationFrame(step);
    return () => cancelAnimationFrame(frame);
  }, [still]);
  return (
    <fieldset
      ref={row}
      className="point-ideas"
      aria-label="Suggestions"
      onWheel={(event) => {
        event.currentTarget.scrollLeft += event.deltaY;
      }}
    >
      {(still ? ideas : [...ideas, ...ideas]).map(([icon, text], index) => (
        <button
          type="button"
          key={index}
          aria-hidden={index >= ideas.length || undefined}
          tabIndex={index >= ideas.length ? -1 : undefined}
          onClick={() => choose(text)}
        >
          <span>
            <Icon name={icon} />
          </span>
          {text}
        </button>
      ))}
    </fieldset>
  );
}

function stand(node, spot) {
  const { offsetWidth: width, offsetHeight: height } = node;
  const left = Math.max(spot.left + gap, Math.min(spot.x - width / 2, spot.right - width - gap));
  let top = Math.max(gap, Math.min(spot.y - lift, innerHeight - gap) - height);
  for (const part of document.querySelectorAll('#planner form, #planner .chat-history')) {
    const box = part.getBoundingClientRect();
    if (!box.height || left + width <= box.left || left >= box.right) continue;
    if (top + height <= box.top - gap || top >= box.bottom + gap) continue;
    const above = box.top - gap - height;
    top = above >= gap ? above : box.bottom + gap;
  }
  node.style.translate = `${Math.round(left)}px ${Math.round(top)}px`;
  node.dataset.found = true;
}

function PointCard({ target, send, close, setDraft }) {
  const card = useRef(null);
  const field = useRef(null);
  const draft = target.draft ?? '';
  useLayoutEffect(() => {
    let spot, frame;
    function place() {
      frame = requestAnimationFrame(place);
      if (spot) stand(card.current, spot);
    }
    function locate({ detail }) {
      if (detail.id !== target.mark) return;
      spot = detail.spot;
      stand(card.current, spot);
    }
    function dismiss(event) {
      if (event.key !== 'Escape' || event.defaultPrevented) return;
      event.preventDefault();
      close();
    }
    document.addEventListener('banana-aim', locate);
    window.addEventListener('keydown', dismiss);
    document
      .getElementById('planner')
      .dispatchEvent(new CustomEvent('banana-beacon', { detail: target.mark }));
    frame = requestAnimationFrame(place);
    field.current.focus({ preventScroll: true });
    return () => {
      cancelAnimationFrame(frame);
      document.removeEventListener('banana-aim', locate);
      window.removeEventListener('keydown', dismiss);
    };
  }, [target.mark]);
  useEffect(
    () => () =>
      document
        .getElementById('planner')
        ?.dispatchEvent(new CustomEvent('banana-beacon', { detail: null })),
    [],
  );
  function submit() {
    const message = draft.trim();
    if (!message) return field.current.focus();
    send(message);
  }
  function choose(text) {
    setDraft(text);
    field.current.focus({ preventScroll: true });
  }
  return (
    <div ref={card} className="point-card" role="dialog" aria-label={'At ' + target.label}>
      <Ideas choose={choose} />
      <div className="point-box">
        <div className="point-head">
          <Icon name="point" />
          <span title={target.path}>
            At <bdi>{target.label}</bdi>
          </span>
          <button type="button" aria-label="Close" onClick={close}>
            <Icon name="close" />
          </button>
        </div>
        <div className="point-row">
          <input
            ref={field}
            aria-label={target.spot ? 'What goes here?' : 'What should change?'}
            maxLength={2000}
            autoComplete="off"
            value={draft}
            onChange={(event) => setDraft(event.target.value)}
            onKeyDown={(event) => {
              if (event.key !== 'Enter' || event.nativeEvent.isComposing) return;
              event.preventDefault();
              submit();
            }}
          />
          <button type="button" aria-label="Send" disabled={!draft.trim()} onClick={submit}>
            <Icon name="send" />
          </button>
        </div>
      </div>
    </div>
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
  const [logging, setLogging] = useState(false);
  const [events, setEvents] = useState([]);
  useEffect(() => {
    const entry = {
      state: task.state,
      attempt: task.attempt,
      goal: task.goal,
      at: new Date().toLocaleTimeString(),
    };
    setEvents((previous) => [...previous.slice(-39), entry]);
  }, [task.state, task.attempt, task.goal]);
  function teleport(event) {
    event.currentTarget.dispatchEvent(
      new CustomEvent('banana-teleport', {
        detail: task.location,
        bubbles: true,
      }),
    );
    setAnchor(null);
  }

  const field = useRef(null);
  const details = useRef(null);
  const [anchor, setAnchor] = useState(null);
  function reveal(event) {
    if (details.current.open || !matchMedia('(min-width: 921px) and (hover: hover)').matches)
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
  function expand(log) {
    setAnchor(null);
    setLogging(log);
    details.current.open = true;
    details.current.querySelector('summary').focus();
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
          <Robot role={task.role} />
          <span>
            <b>{roles[task.role] ?? task.role}</b>
            <span data-state={task.state}>{task.state}</span>
          </span>
          <Icon name="right" />
        </summary>
        <div className="worker-detail">
          {!editing ? (
            <>
              <p>{task.goal}</p>
              {task.requests && <p className="worker-requests">{task.requests.join('\n')}</p>}
              <div className="work-actions">
                {task.location && (
                  <button type="button" className="teleport" onClick={teleport}>
                    Teleport
                  </button>
                )}
                <button type="button" aria-expanded={logging} onClick={() => setLogging(!logging)}>
                  {logging ? 'Hide logs' : 'Check logs'}
                </button>
                {send && (
                  <>
                    <button type="button" onClick={() => setDraft(task.goal)}>
                      Edit goal
                    </button>
                    {task.state !== 'cancelled' && (
                      <CancelWork job={job} task={task.id} send={send} />
                    )}
                  </>
                )}
              </div>
              {logging && (
                <ol className="worker-log" aria-label="Task activity">
                  {events.map(({ state, attempt, at, goal }, i) => (
                    <li key={i}>
                      <time>{at}</time>
                      <span data-state={state}>{state}</span>
                      {attempt > 0 && <small>Attempt {attempt}</small>}
                      {(i === 0 || events[i - 1].goal !== goal) && <p>{goal}</p>}
                    </li>
                  ))}
                </ol>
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
                    if (
                      await send({
                        action: 'correct',
                        job,
                        task: task.id,
                        goal,
                      })
                    )
                      setDraft(null);
                  }}
                >
                  Save goal
                </button>
              </div>
            </>
          )}
        </div>
      </details>
      {anchor && (
        <div className="worker-hover" style={anchor}>
          <fieldset aria-label={roles[task.role] ?? task.role}>
            {task.location && (
              <button type="button" className="teleport" onClick={teleport}>
                Teleport
              </button>
            )}
            <button type="button" onClick={() => expand(false)}>
              Open card
            </button>
            <button type="button" onClick={() => expand(true)}>
              Check logs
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
        <Icon name="layers" />
        <b>{job.id}</b>
        <span data-state={job.state}>{job.state}</span>
      </h3>
      <div className="job-robots">
        {job.tasks.map((task) => (
          <WorkerTask key={task.id} job={job.id} task={task} send={closed ? null : send} />
        ))}
      </div>
      {!closed && (
        <details className="job-menu">
          <summary aria-label={'Manage ' + job.id}>
            <svg aria-hidden="true" viewBox="0 0 18 18" fill="currentColor">
              <circle cx="3" cy="9" r="1.5" />
              <circle cx="9" cy="9" r="1.5" />
              <circle cx="15" cy="9" r="1.5" />
            </svg>
          </summary>
          <div>
            <CancelWork job={job.id} send={send} />
          </div>
        </details>
      )}
    </article>
  );
}

function duration(ms) {
  const minutes = Math.floor(ms / 60000);
  return (minutes || '<1') + ' min';
}

const interviewer = { role: 'interviewer', label: 'Game Interviewer' };
function shortName(robots, role) {
  const robot = robots.find((item) => item.role === role);
  return robot && shortLabel(robot.label);
}
const askerName = (role, nameOf) => (role === 'models' ? '3D Agent' : nameOf(role));

function StuckChoices({ item, name, retry, discard }) {
  const [busy, setBusy] = useState(false);
  const running = useRef(false);
  async function again() {
    if (running.current) return;
    running.current = true;
    setBusy(true);
    try {
      await retry(item.job, name);
    } finally {
      running.current = false;
      setBusy(false);
    }
  }
  async function remove() {
    if (running.current) return;
    running.current = true;
    setBusy(true);
    try {
      await discard(item.job);
    } finally {
      running.current = false;
      setBusy(false);
    }
  }
  return (
    <div className="choices">
      <button type="button" disabled={busy} onClick={again}>
        Try again
      </button>
      <button type="button" disabled={busy} onClick={remove}>
        Discard
      </button>
    </div>
  );
}

function Stuck({ item, name, retry, discard }) {
  return (
    <li data-role={item.role} data-step="stuck">
      <div>
        <Robot role={item.role} />
        <b>{name}</b>
        <span data-state="stuck" title={item.reason}>
          {item.done}/{item.total} {item.reason}
        </span>
        <StuckChoices item={item} name={name} retry={retry} discard={discard} />
      </div>
    </li>
  );
}

function Team({ nameOf, team, stuck, review, retry, discard, talk, chat }) {
  const [menu, setMenu] = useState(null);
  useEffect(() => {
    if (!menu) return;
    const hide = () => setMenu(null);
    window.addEventListener('scroll', hide, true);
    window.addEventListener('resize', hide);
    return () => {
      window.removeEventListener('scroll', hide, true);
      window.removeEventListener('resize', hide);
    };
  }, [menu]);
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    if (!team.some(working)) return;
    const timer = setInterval(() => setNow(Date.now()), 15000);
    return () => clearInterval(timer);
  }, [team]);
  if (!team.length && !stuck.length) return null;
  const groups = Map.groupBy([...team, ...stuck], ({ request }) => request);
  return (
    <div className="team">
      {[...groups].map(([request, members]) => {
        const { done, total } = members[0];
        return (
          <section key={request ?? ''} aria-label={request ?? 'Robots'}>
            {request && (
              <h3 title={request}>
                <Icon name="chat" />
                <span dir="auto">{request}</span>
                <small>{total > 1 ? done + '/' + total : members.length}</small>
              </h3>
            )}
            <ul>
              {members.map((robot) => {
                const name = nameOf(robot.role) ?? robot.role;
                if (robot.reason)
                  return (
                    <Stuck
                      key={robot.job}
                      item={robot}
                      name={roles[robot.profile] ?? name}
                      retry={retry}
                      discard={discard}
                    />
                  );
                const reviewing = robot.step === 'review';
                const canTalk = !reviewing && robot.job && robot.task;
                const Row = reviewing || canTalk ? 'button' : 'div';
                const select = (mode) => {
                  setMenu(null);
                  talk(robot, mode);
                };
                const since = robot.progress?.since ?? robot.since;
                const spent = working(robot) && !robot.progress?.made && since ? now - since : 0;
                const title = robot.title && robot.title !== request ? robot.title : name;
                return (
                  <li
                    key={robot.role}
                    data-role={robot.role}
                    data-step={robot.step}
                    onPointerEnter={(event) => {
                      if (!canTalk || event.pointerType !== 'mouse' || innerWidth <= 920) return;
                      const row = event.currentTarget.getBoundingClientRect();
                      setMenu({ role: robot.role, top: row.top + row.height / 2, left: row.right });
                    }}
                    onPointerLeave={() => setMenu(null)}
                  >
                    <Row
                      {...(Row === 'button' && {
                        type: 'button',
                        'aria-pressed': canTalk
                          ? chat?.robot.job === robot.job && chat.robot.task.id === robot.task.id
                          : undefined,
                        onClick: () => (reviewing ? review(robot.job) : select('ask')),
                      })}
                      title={title}
                    >
                      <Robot role={robot.role} />
                      <b dir="auto">{title}</b>
                      <span data-state={stepState(robot)}>
                        {stepLabel(robot)} {spent >= 60000 && <time>{duration(spent)}</time>}
                      </span>
                      {title !== name && <small>{name}</small>}
                    </Row>
                    {canTalk && menu?.role === robot.role && (
                      <fieldset
                        className="robot-actions"
                        style={{ top: menu.top, left: menu.left }}
                      >
                        {robot.task.location && (
                          <button
                            type="button"
                            onClick={(e) => {
                              teleport(e, robot.task.location);
                              setMenu(null);
                            }}
                          >
                            Teleport
                          </button>
                        )}
                        <button type="button" onClick={() => select('ask')}>
                          Ask
                        </button>
                        <button type="button" onClick={() => select('edit')}>
                          Edit prompt
                        </button>
                        <button type="button" onClick={() => select('logs')}>
                          Check logs
                        </button>
                        <button type="button" className="danger" onClick={() => select('kick')}>
                          Kick
                        </button>
                      </fieldset>
                    )}
                  </li>
                );
              })}
            </ul>
          </section>
        );
      })}
    </div>
  );
}

function Agent({ cell, stopped, nameOf }) {
  const { role, parts, done, step } = cell;
  const labels = { check: 'Finished', stuck: 'Failed', queue: stopped && 'Waiting' };
  const label = (
    <>
      <Robot role={role} />
      <b>
        {roles[role] ?? nameOf(role) ?? role}
        {parts.length > 1 && <Icon name="chevron" />}
      </b>
      <span data-state={stepState(cell)}>{labels[step] || stepLabel(cell)}</span>
    </>
  );
  if (parts.length < 2) return <div className="agent">{label}</div>;
  return (
    <details className="agent">
      <summary>{label}</summary>
      <small>
        {done} of {parts.length} parts finished
      </small>
      <ul>
        {parts.map(({ id, name, step }) => (
          <li key={id} data-state={step}>
            <span dir="auto">{name}</span>
          </li>
        ))}
      </ul>
    </details>
  );
}

function BuildGraph({ cells, failed, recovery, nameOf, stopped }) {
  const links = connections(cells);
  const branches = new Set(links.filter(({ from, to }) => to > from + 1).map(({ from }) => from));
  const lanes = [...branches];
  const depends = Map.groupBy(links, ({ to }) => to);
  return (
    <ol className="build-graph" style={{ '--lanes': Math.min(4, lanes.length) }}>
      {links.map(({ from, to }) => (
        <li
          key={from + '-' + to}
          className="connection"
          aria-hidden="true"
          data-branch={to > from + 1 || undefined}
          style={{ gridRow: from + 1 + ' / ' + (to + 1), '--lane': lanes.indexOf(from) % 4 }}
        />
      ))}
      {cells.map((cell, row) => (
        <li
          key={cell.parts[0]?.id ?? cell.role}
          style={{ gridRow: row + 1 }}
          aria-description={
            depends.has(row)
              ? 'Depends on ' +
                depends
                  .get(row)
                  .map(
                    ({ from }) =>
                      roles[cells[from].role] ?? nameOf(cells[from].role) ?? cells[from].role,
                  )
                  .join(', ')
              : undefined
          }
          data-failed={cell === failed || undefined}
        >
          <Agent cell={cell} stopped={stopped} nameOf={nameOf} />
          {cell === failed && recovery}
        </li>
      ))}
    </ol>
  );
}

function Flow({ flow, nameOf, review, retry, discard }) {
  const { job, state, title, stopped, done, total, stages } = flow;
  const cells = stages.flat();
  const failed =
    cells.find((cell) => cell.parts.some((part) => part.id === stopped?.task)) ??
    cells.find(({ step }) => step === 'stuck');
  const heading =
    title ?? (stopped ? 'Build stopped' : state === 'review' ? 'Ready for review' : 'Building');
  const recovery = stopped && (
    <div className="stopped">
      <p>{stopped.reason}</p>
      <StuckChoices
        item={stopped}
        name={roles[stopped.profile] ?? nameOf(failed?.role ?? stopped.role)}
        retry={retry}
        discard={discard}
      />
    </div>
  );
  return (
    <section className="flow" aria-label={heading}>
      {(title || total > 1) && (
        <h3 title={heading}>
          <span dir="auto">{heading}</span>
          {total > 1 && (
            <small>
              {done} of {total} done
            </small>
          )}
        </h3>
      )}
      {total > 1 && <progress value={done} max={total} aria-label="Finished parts" />}
      <BuildGraph
        cells={cells}
        failed={failed}
        recovery={recovery}
        nameOf={nameOf}
        stopped={stopped}
      />
      {!failed && recovery}
      {state === 'review' && (
        <button type="button" className="save-goal" onClick={() => review(job)}>
          Review
        </button>
      )}
    </section>
  );
}

function Branch({ icon, label, text, count, children }) {
  return (
    <details className="branch">
      <summary>
        <Icon name={icon} />
        <b>{label}</b>
        {count !== undefined && <small>{count}</small>}
        {text && <span dir="auto">{text}</span>}
      </summary>
      {children ?? <p dir="auto">{text}</p>}
    </details>
  );
}

const compactThings = 6;

function Things({ things }) {
  const [shown, setShown] = useState(null);
  const [open, setOpen] = useState({});
  return thingGroups(things).map(({ state, members }) => {
    const fold = members.length > compactThings + 1;
    const all = !fold || !!open[state];
    const visible = all ? members : members.slice(0, compactThings);
    const about = visible.find(({ name }) => name === shown)?.about;
    return (
      <section key={state} className="things" data-state={state} aria-label={thingStates[state]}>
        <h4>
          {thingStates[state]} <small>{members.length}</small>
        </h4>
        <ul>
          {visible.map(({ name, about }) => (
            <li key={name}>
              {about ? (
                <button
                  type="button"
                  aria-expanded={shown === name}
                  onClick={() => setShown(shown === name ? null : name)}
                >
                  {name}
                </button>
              ) : (
                <span>{name}</span>
              )}
            </li>
          ))}
          {fold && (
            <li>
              <button
                type="button"
                className="things-more"
                aria-expanded={all}
                onClick={() => setOpen((was) => ({ ...was, [state]: !all }))}
              >
                {all ? 'Less' : '+' + (members.length - compactThings) + ' more'}
              </button>
            </li>
          )}
        </ul>
        {about && <p dir="auto">{about}</p>}
      </section>
    );
  });
}

function GameMap({ game }) {
  const { idea, loop, rules, world, choices, things } = game;
  const { first, rest } = lead(idea ?? '');
  return (
    <section className="game-map" aria-label="Game map">
      {idea &&
        (rest ? (
          <details className="idea">
            <summary>
              <span dir="auto">{first}</span>
            </summary>
            <p dir="auto">{rest}</p>
          </details>
        ) : (
          <p className="idea" dir="auto">
            {first}
          </p>
        ))}
      <div className="branches">
        {loop && <Branch icon="refresh" label="Loop" text={loop} />}
        {rules && <Branch icon="gameplay" label="Rules" text={rules} />}
        {world && <Branch icon="map" label="World" text={world} />}
        {choices.length > 0 && (
          <Branch icon="check" label="Decisions" count={choices.length}>
            <ul>
              {choices.map((choice) => (
                <li key={choice} dir="auto">
                  {choice}
                </li>
              ))}
            </ul>
          </Branch>
        )}
        {things.length > 0 && <Things things={things} />}
      </div>
    </section>
  );
}

function Overview({ jobs, team, stuck, game, nameOf, review, retry, discard }) {
  const found = flows(jobs, team, stuck);
  if (!found.length && !game)
    return (
      <div className="overview" data-empty>
        <Robot role={carrier} />
        <b>No game yet</b>
      </div>
    );
  return (
    <div className="overview">
      {found.map((flow) => (
        <Flow
          key={flow.job}
          flow={flow}
          nameOf={nameOf}
          review={review}
          retry={retry}
          discard={discard}
        />
      ))}
      {game &&
        (found.length ? (
          <details className="game-plan">
            <summary>
              Game plan <Icon name="chevron" />
            </summary>
            <GameMap game={game} />
          </details>
        ) : (
          <GameMap game={game} />
        ))}
    </div>
  );
}

function Workers({
  talk,
  chat,
  game,
  released,
  activity,
  robots,
  nameOf,
  crew: everyone,
  stuck,
  review,
  retry,
  discard,
  issue,
}) {
  const team = everyone.filter(present);
  const [chosen, setChosen] = useState('overview');
  const view = robots ? chosen : 'robots';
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
  useEffect(() => {
    if (open && activity) send(undefined, true);
  }, [open, activity]);

  const tab = (name) => ({
    role: 'tab',
    'aria-selected': view === name,
    'aria-controls': name + '-panel',
    tabIndex: view === name ? 0 : -1,
    onClick: () => setChosen(name),
  });
  function turn(event) {
    if (!robots || !['ArrowLeft', 'ArrowRight'].includes(event.key)) return;
    event.preventDefault();
    const next = view === 'overview' ? 'robots' : 'overview';
    setChosen(next);
    document.getElementById(next + '-tab').focus();
  }

  return (
    <div className="workers">
      <div className="team-tabs" role="tablist" aria-label="Game and robots" onKeyDown={turn}>
        {robots && (
          <button type="button" className="rail-link" id="overview-tab" {...tab('overview')}>
            Overview
          </button>
        )}
        <button type="button" className="rail-link" id="robots-tab" {...tab('robots')}>
          Robots{' '}
          <span>
            {robots
              ? team.length + stuck.length
              : 1 + jobs.reduce((sum, job) => sum + job.tasks.length, 0)}
          </span>
        </button>
      </div>
      {robots && (
        <div
          id="overview-panel"
          role="tabpanel"
          aria-labelledby="overview-tab"
          hidden={view !== 'overview'}
        >
          <Overview
            jobs={released}
            team={team}
            stuck={stuck}
            game={game}
            nameOf={nameOf}
            review={review}
            retry={retry}
            discard={discard}
          />
        </div>
      )}
      <div
        id="robots-panel"
        role="tabpanel"
        aria-labelledby="robots-tab"
        hidden={view !== 'robots'}
      >
        <button
          type="button"
          className="rail-link interviewer"
          data-do="interview"
          hidden={!!robots}
        >
          <Robot role={interviewer.role} />
          <span>
            {interviewer.label}
            <span className="interview-state" />
          </span>
        </button>
        {robots && (
          <Team
            talk={talk}
            chat={chat}
            nameOf={nameOf}
            team={team}
            stuck={stuck}
            review={review}
            retry={retry}
            discard={discard}
          />
        )}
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
          Jobs
          <Icon name="right" />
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
            <button
              type="button"
              aria-label="Refresh workers"
              disabled={busy}
              onClick={() => send()}
            >
              <Icon name="refresh" />
            </button>
          </div>
          {issue && <p role="alert">{issue}</p>}
          <fieldset disabled={busy || !!error} aria-label="Worker jobs">
            {jobs.map((job) => (
              <WorkerJob key={job.id} job={job} send={send} />
            ))}
          </fieldset>
        </div>
      </div>
    </div>
  );
}

const underway = ({ jobs }) => jobs.find(({ state }) => state === 'running' || state === 'ready');
const finished = ({ tasks }) => tasks.filter(({ state }) => state === 'verified').length;

function stage({ build, jobs }, stopped) {
  const job = underway({ jobs });
  if (job) {
    const done = finished(job);
    if (done === job.tasks.length) return 'Checking';
    const retry = job.tasks.some(({ state, attempt }) => state === 'running' && attempt > 1);
    return (retry ? 'Repairing ' : 'Building ') + done + '/' + job.tasks.length;
  }
  if (build === 'active') return 'Planning';
  return stopped && jobs.some(({ state }) => state === 'blocked') ? 'Blocked' : '';
}

const itemStates = {
  ready: 'Ready',
  review: 'Review',
  adding: 'Adding',
  live: 'Live',
  failed: 'Failed',
};
function LiveItem({ label, state, children }) {
  return (
    <article className="job">
      <h3>
        <Icon name="layers" />
        <b>{label.length > 90 ? label.slice(0, 89) + '…' : label}</b>
        <span data-state={state}>{itemStates[state]}</span>
      </h3>
      <div className="work-actions">{children}</div>
    </article>
  );
}

const failures = {
  failed: ({ reason }) => reason,
  cancelled: () => 'Cancelled',
};
function LiveWork({
  work,
  refresh,
  accept,
  discard,
  revert,
  activity,
  units,
  revise,
  drawing,
  localWorld,
}) {
  const [folded, setFolded] = useState(true);
  const uncovered = work.hud ? [] : work.reviews;
  const [mounted, setMounted] = useState(new Map());
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState('');
  useEffect(() => {
    units.listen(setMounted);
    units.show(work.units);
  }, [units, work]);
  async function act(run) {
    setBusy(true);
    setNotice('');
    try {
      await run();
    } catch (error) {
      if (error.message === 'signed out') return signIn('');
      setNotice(error.message);
    }
    await refresh();
    setBusy(false);
  }
  const proposal = activity?.proposal;
  const decide = (approve) =>
    act(() =>
      request({
        action: 'decide',
        id: (approve ? 'build-' : 'decline-') + proposal.id,
        proposal: proposal.id,
        approve,
      }),
    );
  const stalled = proposal?.state === 'approved' && activity.build === 'failed';
  const stopped = !work.hud || work.stuck?.length > 0;
  const status = activity && stage(activity, stopped);
  const latestByJob = new Map(work.units.map((unit) => [unit.job, unit]));
  const versions = [...latestByJob.keys()];
  const latest = work.units.findLast(({ job }) => job === work.undo)?.id;
  return (
    <div className="live-work">
      {card()}
      {status && (
        <p role="status" className={work.hud ? 'spoken' : undefined}>
          {status}
        </p>
      )}
      {notice && <p role="alert">{notice}</p>}
      {(proposal?.state === 'pending' || stalled) && (
        <LiveItem
          label={(stalled && work.problem) || 'Game build'}
          state={stalled ? 'failed' : 'ready'}
        >
          {!stalled && (
            <button type="button" className="reject" disabled={busy} onClick={() => decide(false)}>
              Decline
            </button>
          )}
          <button type="button" className="save-goal" disabled={busy} onClick={() => decide(true)}>
            {stalled ? 'Retry' : 'Build'}
          </button>
        </LiveItem>
      )}
      {uncovered.map((item) => (
        <LiveItem key={item.job} label={item.label} state="review">
          <button
            type="button"
            className="reject"
            disabled={busy}
            onClick={() => act(() => discard(item.job))}
          >
            Discard
          </button>
          {item.path && (
            <button type="button" disabled={busy || drawing} onClick={() => revise(item)}>
              Revise
            </button>
          )}
          <button
            type="button"
            className="save-goal"
            disabled={busy}
            onClick={() => act(() => accept(item))}
          >
            Approve
          </button>
        </LiveItem>
      ))}
    </div>
  );
  function card() {
    const age = (at) => at && <time>{elapsed(at, Date.now())}</time>;
    return (
      <section className="project-card" aria-label="Project">
        {localWorld && (
          <div className="project-heading">
            <h3 dir="auto" title={WORLD_NAME}>
              {WORLD_NAME}
            </h3>
            <a
              href="/world"
              download
              aria-label="Download original place"
              title="Download original place"
            >
              <Icon name="download" />
              Download
            </a>
          </div>
        )}
        {!latest && work.undo && (
          <div className="version-zero" data-change>
            <Icon name="edit" />
            <b>Latest change</b>
            <RateBuild
              compact
              item={{ job: work.undo, label: 'Latest change', rating: work.undoRating }}
              refresh={refresh}
            />
            <button type="button" disabled={busy} onClick={() => act(revert)}>
              Undo
            </button>
          </div>
        )}
        {work.units.length > 0 && (
          <ol className="versions" aria-label="Versions" reversed>
            {work.units.toReversed().map((unit, index) => {
              const state = mounted.get(unit.id) || 'adding';
              return (
                <li key={unit.id} hidden={folded && index > 0}>
                  <small>v{versions.indexOf(unit.job) + 1}</small>
                  <b dir="auto" title={unit.label}>
                    {unit.label}
                  </b>
                  {(state !== 'live' || unit.job === versions.at(-1)) && (
                    <span data-state={state}>{itemStates[state]}</span>
                  )}
                  {index > 0 && age(unit.at)}
                  {latestByJob.get(unit.job) === unit && (
                    <RateBuild compact item={unit} refresh={refresh} />
                  )}
                  {state === 'failed' && (
                    <button type="button" onClick={() => units.retry(unit.id)}>
                      Retry
                    </button>
                  )}
                  {unit.path && (
                    <button type="button" disabled={busy || drawing} onClick={() => revise(unit)}>
                      Revise
                    </button>
                  )}
                  {work.undo === unit.job && unit.id === latest && (
                    <button type="button" disabled={busy} onClick={() => act(revert)}>
                      Undo
                    </button>
                  )}
                  {index === 0 && (
                    <button
                      type="button"
                      className="version-fold"
                      aria-label="Older versions"
                      aria-expanded={!folded}
                      onClick={() => setFolded(!folded)}
                    >
                      <Icon name="chevron" />
                    </button>
                  )}
                </li>
              );
            })}
          </ol>
        )}
        {(!localWorld || work.units.length > 0) && (
          <div className="version-zero" hidden={folded && work.units.length > 0}>
            <small>v0</small>
            <b>Starting place</b>
          </div>
        )}
      </section>
    );
  }
}

function useLiveWork() {
  const [issue, setIssue] = useState('');
  const [work, setWork] = useState(null);
  const [activity, setActivity] = useState(null);
  const [decided, setDecided] = useState({});
  const [jobs, setJobs] = useState();
  const [roster, setRoster] = useState();
  const [asked, setAsked] = useState(null);
  const [planned, setPlanned] = useState(false);
  const requests = useRef(new Map());
  const started = useRef(new Map());
  const watched = useRef(false);
  const newest = useRef(null);
  const previousBlocks = useRef();
  const latest = useRef(0);
  const polls = useRef(0);
  async function follow() {
    const turn = ++polls.current;
    const found = await workflow({ action: 'status' }, AbortSignal.timeout(10000)).catch(
      () => null,
    );
    if (found && turn === polls.current) setJobs(found);
  }
  // The newest roster wins, so an old answer never undoes what the stream said.
  const hear = (told) =>
    setRoster((known) => (told && !(known?.version >= told.version) ? told : known));
  async function refresh() {
    const asked = ++latest.current;
    const current = await live().catch(() => null);
    if (current && asked === latest.current) {
      previousBlocks.current ??= new Set(current.stuck?.map(({ job }) => job));
      newest.current = current;
      setWork(current);
      hear(current.hud?.roster);
    }
    return current;
  }
  const decide = (job, state) => setDecided((previous) => ({ ...previous, [job]: state }));
  async function accept(item) {
    const { stage } = await approve(item);
    decide(item.job, stage === 'detail' ? 'Building' : 'Accepted');
  }
  async function discard(job) {
    if (!(await workflow({ action: 'cancel', job }))) throw Error('Workflow unavailable');
    decide(job, 'Removed');
  }
  async function kick(job) {
    await discard(job);
    await follow();
  }
  const [chat, setChat] = useState(null);
  function talk(robot, mode = 'ask') {
    setChat(robot ? { robot, mode } : null);
  }
  async function edit({ job, task }, goal) {
    if (!(await workflow({ action: 'correct', job, task: task.id, goal })))
      throw Error('Workflow unavailable');
    await follow();
  }
  async function revert() {
    const { undo: job, revision } = newest.current;
    await undo(revision);
    decide(job, 'Removed');
  }
  useEffect(() => {
    if (!CONTROL_CONNECTED) return;
    refresh();
  }, []);
  const connected = !!work;
  useEffect(() => {
    if (!CONTROL_CONNECTED || !connected) return;
    return hud({
      state(told) {
        setActivity(told);
        refresh();
        follow();
      },
      roster: hear,
    });
  }, [connected]);
  const robots = work?.hud?.robots;
  const reviews = work?.reviews;
  const drafts = work?.drafts;
  const team = useMemo(() => {
    const recent = jobs?.filter(
      ({ id, state }) => state !== 'blocked' || !previousBlocks.current?.has(id),
    );
    const found = crew(recent, activity, roster?.agents, robots && reviews);
    const known = started.current;
    const labels = requests.current;
    for (const { id } of jobs ?? [])
      if (!labels.has(id)) labels.set(id, watched.current ? asked : null);
    const active = new Set(found.filter(working).map(({ role }) => role));
    for (const role of known.keys()) if (!active.has(role)) known.delete(role);
    for (const role of active)
      if (!known.has(role)) known.set(role, watched.current ? Date.now() : null);
    const reported = ({ role, job, step, work: name }) => {
      const review = reviews?.find((item) => item.job === job);
      const robot = robots?.find((item) => item.role === role);
      const tasks = jobs?.find(({ id }) => id === job)?.tasks ?? [];
      const own = tasks.filter((item) => item.role === role);
      const task = own.find(({ state }) => state === 'running') ?? own[0];
      const agent = roster?.agents.find((item) => item.role === role);
      const goal = name ?? task?.goal ?? agent?.task;
      return {
        turn: agent?.turn ?? job,
        request: (job ? (labels.get(job) ?? review?.label) : asked) ?? undefined,
        title: (step === 'review' && review?.title) || (name ?? task?.name),
        goal: goal?.split('\n')[0],
        task,
        done: finished({ tasks }),
        total: tasks.length,
        ...buildArea(
          building({ step }) && agent?.area,
          review ?? drafts?.find((item) => job && item.job === job),
        ),
        ...(step === 'review' && review?.title && { work: review.title }),
        ...(step === 'work' && {
          progress: robot?.progress,
        }),
      };
    };
    return found.map((robot) => ({
      ...robot,
      since: known.get(robot.role),
      ...reported(robot),
    }));
  }, [jobs, activity, robots, roster, reviews, drafts, asked]);
  const stopped = work?.stuck;
  const stuck = useMemo(() => {
    const roles = new Map(
      jobs?.flatMap((job) => job.tasks.map(({ id, role }) => [job.id + ' ' + id, role])),
    );
    return (stopped ?? []).map((item) => ({
      ...item,
      request: requests.current.get(item.job) ?? item.label,
      role: roles.get(item.job + ' ' + item.task) ?? carrier,
    }));
  }, [jobs, stopped]);
  // A layout and the detailed work behind it are two reviews of one job.
  function stateOf(job) {
    const { id, state } = job;
    const known = decided[id] ?? state;
    const review = reviews?.find((item) => item.job === id);
    if (known === 'Ready' && review?.stage === 'layout')
      return {
        ...job,
        state: 'Layout',
        title: review.title,
        remaining: review.remaining,
        placeholders: review.placeholders,
      };
    if (known !== 'Building') return { ...job, state: known };
    const ready = review && !review.stage;
    const stuck = stopped?.some((item) => item.job === id);
    return { ...job, state: ready ? 'Ready' : stuck ? 'Stopped' : known };
  }
  useEffect(() => {
    if (jobs) watched.current = true;
  }, [jobs]);
  useEffect(() => {
    document.dispatchEvent(new CustomEvent('banana-crew', { detail: team }));
  }, [team]);
  useEffect(() => {
    if (work) document.dispatchEvent(new CustomEvent('banana-work', { detail: work }));
  }, [work]);
  const named = [...(roster?.agents ?? []), ...(robots ?? []), interviewer];
  return {
    work,
    jobs,
    activity,
    roster,
    nameOf: (role) => shortName(named, role),
    issue,
    setIssue,
    crew: team,
    stuck,
    planned,
    resume(job) {
      previousBlocks.current.delete(job);
    },
    begin(message) {
      if (newest.current?.hud?.omnibox.pendingClarification?.loading) latest.current++;
      setAsked(message);
      setPlanned(false);
    },
    // A plan with nothing built yet waits for the creator.
    settle(plan) {
      setAsked(null);
      setPlanned(plan);
    },
    refresh,
    current: () => newest.current,
    stateOf,
    decide,
    accept,
    edit,
    chat,
    talk,
    kick,
    discard,
    revert,
  };
}

function Workflow({ project, units, revise, retry, review, drawing, localWorld }) {
  return (
    <section className="workflow" aria-label="Workflow">
      {project.work && (
        <LiveWork
          {...project}
          units={units}
          revise={revise}
          drawing={drawing}
          localWorld={localWorld}
        />
      )}
      <Workers
        talk={project.talk}
        chat={project.chat}
        game={project.work?.game}
        released={project.jobs}
        activity={project.activity}
        robots={project.work?.hud?.robots}
        nameOf={project.nameOf}
        crew={project.crew}
        stuck={project.stuck}
        issue={project.issue}
        review={review}
        retry={retry}
        discard={project.kick}
      />
    </section>
  );
}

function Avatar({ player, children }) {
  const [missing, setMissing] = useState(false);
  return (
    <span className="avatar" aria-hidden="true">
      {!player ? (
        children
      ) : missing ? (
        player.name[0].toUpperCase()
      ) : (
        <img src={'/avatar/' + player.id + '.png'} alt="" onError={() => setMissing(true)} />
      )}
    </span>
  );
}

function useRobloxAccount() {
  const [account, setAccount] = useState({});
  useEffect(() => {
    let open = true;
    fetch('/auth/roblox')
      .then((answer) => (answer.ok ? answer.json() : {}))
      .then((found) => open && setAccount(found))
      .catch(() => {});
    return () => {
      open = false;
    };
  }, []);
  async function signOut() {
    setAccount((now) => ({ ...now, busy: true, problem: undefined }));
    try {
      const answer = await fetch('/auth/roblox', { method: 'DELETE' });
      if (!answer.ok) throw Error();
      location.assign('/?play');
    } catch {
      setAccount((now) => ({
        ...now,
        busy: false,
        problem: 'Sign-out failed',
      }));
    }
  }
  return { ...account, signOut };
}

function Profile({ player }) {
  if (!player)
    return (
      <span className="local-profile">
        <Avatar>
          <Icon name="person" />
        </Avatar>
        <b>Creator</b>
      </span>
    );
  return (
    <div className="profile" title={'@' + player.name}>
      <Avatar player={player} />
      <b>{player.name}</b>
    </div>
  );
}

const starters = [
  [
    'layers',
    'Sky island obby',
    'Players leap between floating islands to reach the flag before the path falls away.',
  ],
  [
    'tree',
    'Garden tycoon',
    'Players sell flowers and spend the coins on new seeds for their garden.',
  ],
  [
    'gameplay',
    'Co-op escape',
    'Two players take turns holding doors open to escape a sinking ship.',
  ],
];

const additions = [
  ['gameplay', 'Double jump', 'Let players jump a second time in the air.'],
  ['layers', 'Coin counter', 'Show each player’s coins at the top of the screen.'],
  ['spark', 'Checkpoint sparkle', 'Add a burst of sparkles when a player reaches a checkpoint.'],
];

function ProjectRail({
  player,
  brief,
  freeze,
  localWorld,
  workflow,
  design,
  busy,
  queued,
  account,
}) {
  const [frozen, setFrozen] = useState(false);
  const download = brief && 'data:text/plain;charset=utf-8,' + encodeURIComponent(brief);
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
  return (
    <>
      <aside aria-label="Banana workspace">
        <header>
          <img src="./banana.png" alt="" draggable={false} />
          <strong>Banana</strong>
        </header>
        <div className="rail-scroll">
          {workflow}
          <section className="project">
            {brief && (
              <button
                type="button"
                className="rail-link design-link"
                aria-label="Design"
                aria-haspopup="dialog"
                disabled={busy}
                onClick={design}
              >
                <Icon name="edit" />
                <span>Design</span>
              </button>
            )}
            <button type="button" className="rail-link tickets" aria-label="To-do">
              <Icon name="tickets" />
              <span>To-do</span>
              {queued > 0 && <b className="queue-count">{queued}</b>}
            </button>
            <button
              type="button"
              className="rail-link"
              data-do="models"
              aria-label="Import 3D"
              aria-controls="models"
              aria-expanded="false"
            >
              <Icon name="models" />
              <span>Import 3D</span>
            </button>
          </section>
        </div>
        <footer>
          {account.problem && <p role="alert">{account.problem}</p>}
          <div className="profile-row">
            <Profile player={player || account.player} />
            <button
              type="button"
              className="pause"
              aria-label="Pause game"
              title="Pause game"
              aria-pressed={frozen}
              onClick={() => document.querySelector('#planner .freeze').click()}
            >
              <Icon name={frozen ? 'play' : 'pause'} />
            </button>
            {account.player && (
              <button
                type="button"
                className="sign-out"
                aria-label="Sign out"
                title="Sign out"
                disabled={account.busy}
                onClick={account.signOut}
              >
                <Icon name="leave" />
              </button>
            )}
            <button className="sound" type="button" aria-label="Sound" />
            <button
              type="button"
              className="hide-editor"
              aria-label="Full screen"
              aria-keyshortcuts="F8"
              title="Full screen"
            >
              <Icon name="expand" />
            </button>
          </div>
        </footer>
      </aside>
      <button type="button" className="show-editor" aria-keyshortcuts="F8">
        <Icon name="shrink" /> Show editor
      </button>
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
                Game notes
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
      <div className="sites" hidden>
        <Icon name="pin" />
        <span role="status" />
        <button type="button" data-do="clear" aria-label="Clear points" title="Clear points">
          <Icon name="close" />
        </button>
      </div>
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

const visualGroups = {
  Animations: { wave: 'Wave', run: 'Run', jump: 'Jump', dance: 'Dance' },
  Effects: {
    sparks: 'Sparks',
    portal: 'Portal',
    rain: 'Rain',
    fireflies: 'Fireflies',
  },
};
const visualNames = Object.assign({}, ...Object.values(visualGroups));

function useMedia() {
  const [files, setFiles] = useState(new Set());
  useEffect(() => {
    const controller = new AbortController();
    fetch('/visuals', { signal: controller.signal })
      .then((response) => (response.ok ? response.json() : []))
      .then((names) => setFiles(new Set(names)))
      .catch(() => {});
    return () => controller.abort();
  }, []);
  return files;
}

function Preview({ kind, files, still = false }) {
  const clip = 'visuals/' + kind + '.webm';
  const poster = 'visuals/' + kind + '.webp';
  const video = useRef(null);
  const [failed, setFailed] = useState(false);
  const [missing, setMissing] = useState(false);
  const image = files.has(poster) && !missing ? poster : 'visuals.svg#' + kind;
  const play = !still && files.has(clip) && !failed;
  useEffect(() => {
    if (!play) return;
    const el = video.current;
    const reduced = matchMedia('(prefers-reduced-motion: reduce)');
    function sync() {
      if (reduced.matches || document.hidden) el.pause();
      else
        el.play().catch((error) => {
          if (error.name !== 'AbortError') setFailed(true);
        });
    }
    sync();
    reduced.addEventListener('change', sync);
    document.addEventListener('visibilitychange', sync);
    return () => {
      reduced.removeEventListener('change', sync);
      document.removeEventListener('visibilitychange', sync);
      el.pause();
    };
  }, [play]);
  if (!play) return <img src={image} alt="" draggable={false} onError={() => setMissing(true)} />;
  return (
    <video
      ref={video}
      src={clip}
      poster={image}
      muted
      playsInline
      loop
      preload="auto"
      onError={() => setFailed(true)}
    />
  );
}

function Visuals({ answer, dismiss, files }) {
  const [query, setQuery] = useState('');
  const [group, setGroup] = useState('Animations');
  const search = useRef(null);
  useLayoutEffect(() => {
    search.current.focus({ preventScroll: true });
  }, []);
  const word = query.trim().toLowerCase();
  const matches = Object.keys(word ? visualNames : visualGroups[group]).filter((kind) =>
    (' ' + visualNames[kind].toLowerCase()).includes(' ' + word),
  );
  function add(kind) {
    const text = answer.current;
    const prefix =
      text.selectionStart && !/\s/.test(text.value[text.selectionStart - 1]) ? ' ' : '';
    const suffix = text.value.slice(text.selectionEnd);
    const label = prefix + visualNames[kind].toLowerCase() + (/^\w/.test(suffix) ? ' ' : '');
    if (
      text.value.length - (text.selectionEnd - text.selectionStart) + label.length <=
      text.maxLength
    ) {
      text.setRangeText(label, text.selectionStart, text.selectionEnd, 'end');
      text.dispatchEvent(new Event('input', { bubbles: true }));
      dismiss(null);
    }
    text.focus();
  }
  return (
    <section className="visual-options chat-popover" aria-label="Visuals">
      <div>
        <button type="button" data-do="models" onClick={() => dismiss(null)}>
          <Icon name="models" />
          Import 3D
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
            dismiss(null);
            answer.current.focus();
          }}
        />
      </div>
      <div className="visual-tabs">
        {Object.keys(visualGroups).map((name) => (
          <button
            type="button"
            className="visual-category"
            key={name}
            aria-pressed={!word && name === group}
            onClick={() => {
              setQuery('');
              setGroup(name);
            }}
          >
            {name}
          </button>
        ))}
      </div>
      {matches.map((kind) => (
        <button type="button" key={kind} className="scene-pick" onClick={() => add(kind)}>
          <Preview kind={kind} files={files} />
          {visualNames[kind]}
        </button>
      ))}
      {!matches.length && <span role="status">No matches</span>}
    </section>
  );
}

function Portrait() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <path fill="#a9a9aa" d="M2 24v-5q0-2 2-2l5-1h6l5 1q2 0 2 2v5" />
      <path fill="#69696b" d="M6 19v5H4v-6zm12 0v5h2v-6z" />
      <rect x="5.5" y="3" width="13" height="14" rx="3" fill="#dededf" />
      <rect x="5.5" y="3" width="13" height="11.8" rx="3" fill="white" />
      <path
        d="M9.5 7v1.4m5-1.4v1.4M9.5 11q2.5 2.6 5 0"
        stroke="#151618"
        strokeWidth="1.45"
        fill="none"
        strokeLinecap="round"
      />
    </svg>
  );
}

function CameraBadge() {
  return (
    <button
      type="button"
      className="chat-avatar"
      title="Free camera"
      aria-label="Free camera"
      aria-pressed={false}
    >
      <Portrait />
    </button>
  );
}

function elapsed(sentAt, now) {
  const minutes = Math.floor((now - sentAt) / 60000);
  if (minutes < 1) return 'just now';
  if (minutes < 60) return minutes + ' min ago';
  if (minutes < 1440) return Math.floor(minutes / 60) + ' hr ago';
  const days = Math.floor(minutes / 1440);
  return days + (days === 1 ? ' day ago' : ' days ago');
}

function Copy({ text }) {
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    if (!copied) return;
    const timer = setTimeout(() => setCopied(false), 1500);
    return () => clearTimeout(timer);
  }, [copied]);
  return (
    <button
      type="button"
      className="chat-copy"
      aria-label={copied ? 'Copied' : 'Copy'}
      onClick={() =>
        navigator.clipboard.writeText(text).then(
          () => setCopied(true),
          () => {},
        )
      }
    >
      <Icon name={copied ? 'check' : 'copy'} />
    </button>
  );
}

function CreatorMessage({ turn, player, now }) {
  const { message, sentAt, target, images = [] } = turn;
  const date = new Date(sentAt);
  return (
    <article className="creator-message" aria-label={player?.name || 'Creator'}>
      <Avatar player={player}>
        <Portrait />
      </Avatar>
      <div>
        <p dir="auto">{message}</p>
        {images.length > 0 && (
          <span className="chat-images">
            {images.map(({ id, url, name }) => (
              <img key={id} src={url} alt={name} />
            ))}
          </span>
        )}
        {target && (
          <span className="chat-target" title={target}>
            <Icon name="point" />
            <span>
              At <bdi>{target}</bdi>
            </span>
          </span>
        )}
      </div>
      <span className="chat-when">
        <Copy text={message} />
        <time dateTime={date.toISOString()} title={date.toLocaleString()}>
          {elapsed(sentAt, now)}
        </time>
      </span>
    </article>
  );
}

const jobStates = { Ready: 'Ready to review' };
const preparing = {
  interviewer: 'Defining the game brief',
  designer: 'Designing the world and rules',
  planner: 'Planning build tasks',
  map: 'Laying out the map',
};
function doing(robot) {
  if (robot.step === 'playtesting') return 'Playtesting';
  if (!robot.progress || robot.progress.step === 'thinking')
    return preparing[robot.role] ?? caption(robot);
  return caption(robot);
}

function Handoff({ item, name }) {
  const { role, tasks, detail } = item;
  const [open, setOpen] = useState(false);
  const long = detail?.length > 135;
  const part =
    long && !open
      ? detail
          .slice(0, 132)
          .toWellFormed()
          .replace(/\s+\S*$/, '') + '…'
      : detail;
  return (
    <div className="build-message" data-state="Ready">
      <span className="chat-author">
        <Robot role={role} />
      </span>
      <p>
        <strong>{name}</strong>
        <br />
        {role === 'planner' ? (
          `Planned ${tasks} ${tasks === 1 ? 'task' : 'tasks'}${item.mapFirst ? ', starting with the map' : ''}`
        ) : (
          <bdi>{part}</bdi>
        )}
        {long && (
          <button
            type="button"
            className="handoff-toggle"
            aria-expanded={open}
            onClick={() => setOpen(!open)}
          >
            {open ? 'Less' : 'More'}
          </button>
        )}
      </p>
      <Icon name="check" />
    </div>
  );
}

function Activity({ job, asker, nameOf, workers = [] }) {
  if (job?.state === 'Stopped') return null;
  const working = !job || job.state === 'Building';
  const busy = working && workers.length > 0;
  const lead = busy ? workers[0].role : job ? job.role : asker;
  const helper = busy && workers[1];
  const thinker = !job && nameOf(asker);
  return (
    <div className={job ? 'build-message' : 'pending-message'} data-state={job?.state}>
      <span className="chat-author">
        <Robot role={lead} />
        {helper ? <Robot role={helper.role} /> : job?.kind && <Icon name={job.kind} />}
      </span>
      <p role="status">
        {busy ? (
          workers.map((robot, index) => (
            <Fragment key={robot.role}>
              {index > 0 && <br />}
              <strong>{robot.name}</strong>
              <br />
              {doing(robot)}
            </Fragment>
          ))
        ) : job?.state === 'Layout' ? (
          <>
            <strong>Map layout ready</strong>
            {job.title && (
              <bdi>
                <br />
                {job.title}
              </bdi>
            )}
            {job.placeholders > 0 && (
              <span>
                {' '}
                ({job.placeholders} {job.placeholders === 1 ? 'placeholder' : 'placeholders'})
              </span>
            )}
            {job.remaining > 0 && (
              <span>
                <br />
                {job.remaining} {job.remaining === 1 ? 'task' : 'tasks'} after approval
              </span>
            )}
          </>
        ) : job ? (
          <>
            {jobStates[job.state] ?? job.state} <strong>{job.title}</strong>
          </>
        ) : thinker ? (
          thinker + ' is thinking'
        ) : (
          'Thinking'
        )}
      </p>
      {working ? (
        <span className="chat-dots" aria-hidden="true">
          <i />
          <i />
          <i />
        </span>
      ) : (
        <Icon name={job.state === 'Removed' ? 'close' : 'check'} />
      )}
    </div>
  );
}

function Shelf({ models, loading, take }) {
  const [taken, setTaken] = useState(null);
  const [page, setPage] = useState(0);
  const size = 6;
  const pages = Math.ceil(models.length / size);
  const start = page * size;
  async function choose(model) {
    setTaken(model.id);
    await take(model);
    setTaken(null);
  }
  return (
    <fieldset className="shelf" aria-label="Models">
      {(loading || pages > 1) && (
        <div className="shelf-pages">
          <button
            type="button"
            aria-label="Previous models"
            disabled={!!taken || page === 0}
            onClick={() => setPage(page - 1)}
          >
            <Icon name="right" />
          </button>
          <span aria-live="polite">
            {page + 1} / {pages}
          </span>
          <button
            type="button"
            aria-label="Next models"
            disabled={!!taken || page + 1 === pages}
            onClick={() => setPage(page + 1)}
          >
            <Icon name="right" />
          </button>
        </div>
      )}
      {models.slice(start, start + size).map((model) => (
        <button
          type="button"
          key={model.id}
          title={model.name}
          aria-label={model.name}
          aria-pressed={taken === model.id}
          disabled={!!taken}
          onClick={() => choose(model)}
        >
          <img src={model.picture} width="420" height="420" alt="" />
        </button>
      ))}
    </fieldset>
  );
}

function Outcome({ state, role, icon, children, retry }) {
  return (
    <div className="build-message" data-state={state}>
      <span className="chat-author">
        <Robot role={role} />
      </span>
      <p role="status">{children}</p>
      {retry ? (
        <button type="button" onClick={retry}>
          Retry
        </button>
      ) : (
        <Icon name={icon} />
      )}
    </div>
  );
}

const photoSteps = { arrowleft: -1, a: -1, arrowright: 1, d: 1 };

function Star({ filled }) {
  return (
    <svg
      aria-hidden="true"
      viewBox="0 0 24 24"
      width="18"
      height="18"
      stroke="currentColor"
      strokeWidth="1.7"
      strokeLinejoin="round"
      fill={filled ? 'currentColor' : 'none'}
    >
      <path d="M12 2.4 15 8.5l6.8 1-4.9 4.8 1.2 6.8-6.1-3.2-6.1 3.2 1.2-6.8-4.9-4.8 6.8-1Z" />
    </svg>
  );
}

function Stars({ label, value, change }) {
  const group = useId();
  const [hover, point] = useState(0);
  return (
    <div
      className="score-stars"
      role="radiogroup"
      aria-label={label}
      onPointerLeave={() => point(0)}
    >
      {[1, 2, 3, 4, 5].map((n) => (
        <label key={n} onPointerEnter={(e) => e.pointerType === 'mouse' && point(n)}>
          <input
            type="radio"
            name={group}
            aria-label={n + ' out of 5'}
            checked={n === value}
            onChange={() => change(n)}
          />
          <Star filled={n <= (hover || value || 0)} />
        </label>
      ))}
    </div>
  );
}

function RatingForm({ item, close, saved }) {
  const dialog = useRef(null);
  const heading = useId();
  const { job, rating, label, title, stage } = item;
  const [score, rate] = useState(rating.value?.score);
  const [votes, setVotes] = useState(rating.value?.robots ?? {});
  const [comment, setComment] = useState(rating.value?.comment ?? '');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  useEffect(() => {
    dialog.current.showModal();
  }, []);
  useEffect(() => {
    function dismiss(event) {
      if (event.key !== 'Escape' || event.isComposing) return;
      event.stopImmediatePropagation();
      event.preventDefault();
      if (!busy) dialog.current.close();
    }
    window.addEventListener('keydown', dismiss, true);
    return () => window.removeEventListener('keydown', dismiss, true);
  }, [busy]);
  async function save() {
    if (!score || busy) return;
    setBusy(true);
    setError('');
    try {
      const value = await rateBuild({
        job,
        version: rating.version,
        score,
        robots: votes,
        comment: comment.trim(),
      });
      dialog.current?.close();
      saved(value);
    } catch (cause) {
      setBusy(false);
      setError(
        cause.message === 'Out of date' ? 'This build has changed.' : 'Could not save your rating.',
      );
    }
  }
  return createPortal(
    <dialog
      className="rating-sheet"
      ref={dialog}
      aria-labelledby={heading}
      onClose={close}
      onCancel={(e) => busy && e.preventDefault()}
    >
      <div>
        <div className="score-title">
          <span dir="auto">{title || label}</span>
          <button
            type="button"
            aria-label="Close rating"
            disabled={busy}
            onClick={() => dialog.current.close()}
          >
            <svg
              aria-hidden="true"
              width="18"
              height="18"
              viewBox="0 0 24 24"
              stroke="currentColor"
              strokeWidth="2"
              strokeLinecap="round"
            >
              <path d="m6 6 12 12M6 18 18 6" />
            </svg>
          </button>
        </div>
        <fieldset disabled={busy}>
          <h2 id={heading}>Did this {stage === 'layout' ? 'layout' : 'build'} match your idea?</h2>
          <Stars label="Overall rating" value={score} change={rate} />
          <div className="score-range">
            <span>Missed it</span>
            <span>Exactly right</span>
          </div>
          {rating.robots.length > 0 && (
            <details open={Object.keys(rating.value?.robots ?? {}).length > 0}>
              <summary>Rate robots</summary>
              {rating.robots.map((role) => (
                <div className="score-robot" key={role}>
                  <Robot role={role} />
                  <span>{roles[role]}</span>
                  <Stars
                    label={roles[role]}
                    value={votes[role]}
                    change={(n) => setVotes({ ...votes, [role]: n })}
                  />
                  <button
                    type="button"
                    aria-label={'Clear ' + roles[role] + ' rating'}
                    disabled={!votes[role]}
                    onClick={() => setVotes({ ...votes, [role]: undefined })}
                  >
                    ×
                  </button>
                </div>
              ))}
            </details>
          )}
          <textarea
            rows={3}
            maxLength={500}
            dir="auto"
            aria-label="Comment"
            placeholder="Add a comment"
            value={comment}
            onChange={(event) => setComment(event.target.value)}
          />
          {error && <span role="alert">{error}</span>}
          <button className="score-save" type="button" onClick={save} disabled={!score}>
            {busy ? 'Saving…' : rating.value ? 'Update rating' : 'Save rating'}
          </button>
        </fieldset>
      </div>
    </dialog>,
    document.getElementById('planner'),
  );
}

function RateBuild({ item, refresh, compact = false }) {
  const [open, setOpen] = useState(false);
  const [saved, setSaved] = useState();
  const { rating } = item;
  if (!rating) return null;
  const value = saved?.forRating === rating ? saved.value : rating.value;
  const label = value ? 'Edit rating' : item.stage === 'layout' ? 'Rate layout' : 'Rate build';
  return (
    <>
      <button
        type="button"
        className="rate-build"
        title={label}
        aria-label={
          label +
          ' for ' +
          (item.title || item.label) +
          (value ? ', ' + value.score + ' out of 5' : '')
        }
        aria-haspopup="dialog"
        onClick={() => setOpen(true)}
      >
        <Star filled={!!value} />
        {value ? value.score + '/5' : !compact && label}
      </button>
      {open && (
        <RatingForm
          key={rating.version}
          item={{ ...item, rating: { ...rating, value } }}
          close={() => setOpen(false)}
          saved={(result) => {
            setSaved({ forRating: rating, value: result });
            refresh();
          }}
        />
      )}
    </>
  );
}

function Review({ item, busy, accept, edit, test, reject, refresh }) {
  const [shown, setShown] = useState(null);
  const viewer = useRef(null);
  const { steps = [], photos = [], elapsedMs, costMicroUsd } = item;
  const photo = photos[shown];
  const viewing = !!photo;
  const count = photos.length;
  const facts = [
    Number.isFinite(elapsedMs) && duration(elapsedMs),
    Number.isFinite(costMicroUsd) && '$' + (costMicroUsd / 1e6).toFixed(2),
  ].filter(Boolean);
  useEffect(() => {
    if (viewing) viewer.current.showModal();
  }, [viewing]);
  useEffect(() => {
    if (!viewing) return;
    function steer(event) {
      if (event.ctrlKey || event.altKey || event.metaKey) return;
      if (event.key === 'Escape') viewer.current.close();
      else {
        const step = photoSteps[event.key.toLowerCase()];
        if (!step || event.target.closest?.('input,textarea,select,[contenteditable]')) return;
        setShown((index) => (index + step + count) % count);
      }
      event.preventDefault();
      event.stopImmediatePropagation();
    }
    window.addEventListener('keydown', steer, true);
    return () => window.removeEventListener('keydown', steer, true);
  }, [viewing, count]);
  return (
    <div className="review-card">
      {steps.length > 0 && (
        <ol>
          {steps.map((step) => (
            <li key={step} dir="auto">
              {step}
            </li>
          ))}
        </ol>
      )}
      {photos.length > 0 && (
        <div className="review-photos">
          {photos.map((shot, i) => (
            <button
              type="button"
              key={shot.url}
              aria-label={'Photo ' + (i + 1)}
              onClick={() => setShown(i)}
            >
              <img src={shot.url} width={shot.width} height={shot.height} alt="" />
            </button>
          ))}
        </div>
      )}
      {facts.length > 0 && <p>{facts.join(', ')}</p>}
      <div className="idea-choices">
        <button type="button" className="save-goal" disabled={busy} onClick={accept}>
          {item.stage === 'layout' ? 'Build details' : 'Accept'}
        </button>
        {edit && (
          <button type="button" disabled={busy} onClick={edit}>
            Edit
          </button>
        )}
        <button type="button" className="reject" disabled={busy} onClick={reject}>
          Reject
        </button>
      </div>
      <div className="review-extras">
        <RateBuild key={item.rating?.version} item={item} refresh={refresh} />
        {test && (
          <button type="button" className="review-test" disabled={busy} onClick={test}>
            <Icon name="play" />
            Test it
          </button>
        )}
      </div>
      {photo && (
        <dialog
          ref={viewer}
          className="review-photo"
          aria-label={'Photo ' + (shown + 1)}
          onClose={() => setShown(null)}
        >
          <Action
            name="close"
            className="review-photo-close"
            label="Close preview"
            onClick={() => viewer.current.close()}
          />
          <button
            type="button"
            tabIndex={-1}
            aria-label={'Close photo ' + (shown + 1)}
            onClick={() => viewer.current.close()}
          >
            <img src={photo.url} width={photo.width} height={photo.height} alt="" />
          </button>
        </dialog>
      )}
    </div>
  );
}

const foldMs = 600;

const sizes = {
  card: { width: 248, height: 112 },
  count: { width: 144, height: 32 },
  asks: { width: 112, height: 32 },
  queue: { width: 112, height: 32 },
  check: { width: 128, height: 32 },
};
const sizeOf = ({ dataset, offsetWidth, offsetHeight }) =>
  offsetWidth
    ? { width: offsetWidth, height: offsetHeight }
    : (sizes[dataset.shape] ?? sizes[dataset.state] ?? { width: 144, height: 40 });

const headroom = 18;

function toolbar() {
  const bar = document.querySelector('.game-actions')?.getBoundingClientRect();
  if (!bar?.width) return;
  return {
    x: bar.left + bar.width / 2,
    y: bar.bottom + headroom,
    width: bar.width + 16,
    height: bar.height + 16,
  };
}

function apart(role, spots, nodes) {
  const tools = toolbar();
  const placed = tools ? [tools] : [];
  const floor = innerHeight - 190;
  const first = (other) => nodes.get(other).dataset.shape !== 'card';
  for (const other of [...nodes.keys()].sort().sort((a, b) => first(a) - first(b))) {
    const spot = spots.get(other);
    if (!spot) continue;
    const { width, height } = sizeOf(nodes.get(other));
    const x = Math.max(spot.left + width / 2, Math.min(spot.x, spot.right - width / 2));
    const touching = (y) =>
      placed.find(
        (near) =>
          Math.abs(near.x - x) < (near.width + width) / 2 &&
          near.y - near.height < y &&
          y - height < near.y,
      );
    let y = Math.min(spot.y, floor);
    let down = false;
    for (;;) {
      if (y - height < headroom) {
        y = headroom + height;
        down = true;
      }
      const hit = touching(y);
      if (!hit) break;
      down ||= hit === tools;
      y = down ? hit.y + height : hit.y - hit.height;
    }
    if (y > floor) {
      let up = Math.min(spot.y, floor);
      for (let hit = touching(up); hit; hit = touching(up)) up = hit.y - hit.height;
      if (up - height >= headroom) y = up;
    }
    if (other === role) return { ...spot, y, half: width / 2 };
    placed.push({ x, y, width, height });
  }
}

function useStanding({ work, crew: team }) {
  const spots = useRef(new Map());
  const nodes = useRef(new Map());
  const cards = useRef([]);
  const pinned = useRef(null);
  const [open, setOpen] = useState(null);
  const [leaving, setLeaving] = useState(false);
  const held = Map.groupBy(work?.hud ? work.reviews : [], ({ job }) => holder(team, job));
  const found = [...held].map(([role, items]) => ({
    role,
    item: items.find(({ job }) => job === open) ?? items.at(-1),
    count: items.length,
  }));
  const signs = work?.hud
    ? team.filter(
        (robot) =>
          present(robot) &&
          robot.step !== 'review' &&
          !found.some(({ role }) => role === robot.role),
      )
    : [];
  const busy = signs.filter(building);
  // A review opens by its job and a working robot by its role.
  cards.current = [
    ...found.map(({ role, item }) => ({ role, key: item.job })),
    ...busy.map(({ role }) => ({ role, key: role })),
  ];
  const visible = cards.current.map(({ key }) => key);
  const lit = cards.current.find(({ key }) => key === open)?.role;

  function put(role) {
    const node = nodes.current.get(role);
    const found = spots.current.get(role);
    if (!node) return;
    const spot = found && apart(role, spots.current, nodes.current);
    node.dataset.found = !!spot;
    for (const side of ['x', 'y', 'left', 'right', 'half'])
      if (spot) node.style.setProperty('--' + side, spot[side] + 'px');
      else node.style.removeProperty('--' + side);
  }
  function place(role, node) {
    if (node) nodes.current.set(role, node);
    else nodes.current.delete(role);
    put(role);
  }
  function show(key, pin = true) {
    pinned.current = pin ? key : null;
    setLeaving(false);
    setOpen(key);
  }

  useEffect(() => {
    let settling;
    function settle() {
      settling ??= requestAnimationFrame(() => {
        settling = undefined;
        for (const role of nodes.current.keys()) put(role);
      });
    }
    function locate({ detail: { role, spot } }) {
      if (spot) spots.current.set(role, spot);
      else spots.current.delete(role);
      put(role);
      settle();
    }
    const dragged = new MutationObserver(settle);
    const bar = document.querySelector('.game-actions');
    if (bar) dragged.observe(bar, { attributeFilter: ['style'] });
    document.addEventListener('banana-spot', locate);
    addEventListener('resize', settle);
    return () => {
      cancelAnimationFrame(settling);
      dragged.disconnect();
      document.removeEventListener('banana-spot', locate);
      removeEventListener('resize', settle);
    };
  }, []);
  useLayoutEffect(() => {
    for (const role of nodes.current.keys()) put(role);
  }, [open, busy.length]);
  useEffect(() => {
    document.dispatchEvent(new CustomEvent('banana-lit', { detail: lit }));
  }, [lit]);
  useEffect(() => {
    setOpen((key) => (visible.includes(key) ? key : null));
  }, [visible.join()]);
  useEffect(() => {
    if (!visible.length) return;
    let timer;
    function under({ target, clientX, clientY }) {
      const card = target.closest?.('.standing, .robot-card, button.robot-sign');
      if (card) return card.dataset.job ?? card.dataset.role;
      if (target.closest?.('#planner')) return;
      return cards.current.find(({ role }) => {
        const spot = spots.current.get(role);
        if (!spot) return false;
        const down = clientY - spot.y;
        return down >= 0 && down <= spot.height && Math.abs(clientX - spot.x) < spot.height * 0.35;
      })?.key;
    }
    function hover(event) {
      const press = event.type === 'pointerdown';
      if (press && event.button !== 0) return;
      if (!press && (event.buttons || (open && pinned.current === open))) return;
      const key = under(event);
      if (key || press) {
        clearTimeout(timer);
        timer = undefined;
        show(key ?? null, press);
      } else if (open && !timer) {
        if (document.querySelector(':is(.standing, .robot-card) :focus-visible')) return;
        setLeaving(true);
        timer = setTimeout(() => {
          timer = undefined;
          show(null);
        }, foldMs);
      }
    }
    addEventListener('pointermove', hover, true);
    addEventListener('pointerdown', hover, true);
    return () => {
      clearTimeout(timer);
      removeEventListener('pointermove', hover, true);
      removeEventListener('pointerdown', hover, true);
    };
  }, [visible.join(), open]);

  return {
    cards: found,
    signs,
    busy: busy.length,
    open,
    leaving,
    place,
    show,
  };
}

function Standing({ world, project, composer, player }) {
  const [busy, setBusy] = useState(false);
  async function decide(run) {
    setBusy(true);
    await composer.current.settle(run);
    setBusy(false);
  }
  function turn(event, job) {
    const card = event.currentTarget.closest('.standing');
    flushSync(() => world.show(job));
    if (event.detail === 0) card.querySelector('.standing-turn').focus();
  }
  function unfold(event, role) {
    flushSync(() => world.show(role));
    if (event.detail === 0) document.querySelector('.robot-ask')?.focus();
  }
  function fold(event, role) {
    if (event.key !== 'Escape') return;
    event.stopPropagation();
    flushSync(() => world.show(null));
    document.querySelector(`.robot-sign[data-role="${role}"]`)?.focus();
  }
  const signs = world.signs.map((robot) => {
    const { role, job } = robot;
    const name = project.nameOf(role) ?? role;
    const place = {
      ref: (node) => world.place(role, node),
      'data-role': role,
      'data-state': stepState(robot),
    };
    const map = building(robot) ? preview(project.work, job) : null;
    if (role === world.open)
      return (
        <section
          key={role + ' card'}
          {...place}
          className="robot-card"
          data-shape="card"
          data-leaving={world.leaving}
          aria-label={name}
          onKeyDown={(event) => fold(event, role)}
        >
          <RobotCard
            robot={robot}
            name={name}
            map={map}
            ask={() => {
              world.show(null);
              project.talk(robot);
            }}
            kick={() => project.kick(job)}
            close={() => world.show(null)}
          />
        </section>
      );
    if (building(robot))
      return (
        <button
          key={role}
          {...place}
          type="button"
          className={map ? 'robot-sign robot-preview' : 'robot-sign'}
          data-shape={map ? 'preview' : undefined}
          aria-label={'Show ' + name}
          onClick={(event) => unfold(event, role)}
        >
          {map ? <MapPreview robot={robot} photos={map.photos} /> : <Pill robot={robot} />}
        </button>
      );
    return (
      <span key={role} {...place} className="robot-sign" aria-hidden="true">
        <Pill robot={robot} />
      </span>
    );
  });
  const count = world.busy > 0 && (
    <span
      key="creator"
      ref={(node) => world.place('creator', node)}
      className="crew-count"
      data-shape="count"
    >
      {player && (
        <b>
          <Icon name="bloom" />
          {player.name}
        </b>
      )}
      <span>
        {world.busy} {world.busy === 1 ? 'robot' : 'robots'} building
      </span>
    </span>
  );
  const cards = world.cards.map(({ item, role, count }) => {
    const title = item.title ?? item.label;
    const open = world.open === item.job;
    const photo = item.photos?.at(-1);
    return (
      <section
        key={role}
        ref={(node) => world.place(role, node)}
        className="standing"
        aria-label={title}
        data-job={item.job}
        data-open={open}
        data-leaving={open && world.leaving}
        onKeyDown={(event) => {
          if (event.key !== 'Escape' || !open || event.target.closest('dialog')) return;
          event.stopPropagation();
          turn({ currentTarget: event.currentTarget, detail: 0 }, null);
        }}
      >
        {open ? (
          <div className="standing-card">
            <header>
              <b dir="auto">{title}</b>
              <button
                type="button"
                className="standing-turn"
                aria-label="Close"
                onClick={(event) => turn(event, null)}
              >
                <Icon name="fold" />
              </button>
            </header>
            <Review
              refresh={project.refresh}
              key={item.job}
              item={item}
              busy={busy}
              accept={() => decide(() => project.accept(item))}
              edit={(item.path || item.editable) && (() => composer.current.revise(item))}
              test={
                item.testable &&
                (() =>
                  document.dispatchEvent(
                    new CustomEvent('banana-test', { detail: { job: item.job } }),
                  ))
              }
              reject={() => decide(() => project.discard(item.job))}
            />
          </div>
        ) : (
          <button
            type="button"
            className="standing-turn standing-pill"
            aria-label={'Review ' + title}
            onClick={(event) => turn(event, item.job)}
          >
            {photo && <PreviewPicture photo={photo} />}
            <span className="review-mark">
              <Robot role={role} />
              <Icon name="check" />
              {count > 1 && <span>{count}</span>}
            </span>
          </button>
        )}
      </section>
    );
  });
  return [...signs, count, ...cards];
}

function QuestionAuthor({ role, nameOf, portrait = false }) {
  const name = askerName(role, nameOf);
  if (!name) return null;
  return (
    <span className="question-author">
      {portrait && <Robot role={role} />}
      <span>
        <strong>{name}</strong> is asking:
      </span>
    </span>
  );
}

function QuestionText({ text }) {
  if (text.length <= 120) return text;
  const sentences = new Intl.Segmenter(undefined, { granularity: 'sentence' });
  return Array.from(sentences.segment(text), ({ segment, index }) => (
    <span className="question-sentence" key={index}>
      {segment}
    </span>
  ));
}

function Reply({ turn, answers, player, now, nameOf, pending }) {
  const { reply, description } = turn.response;
  const steps = turn.question ? questions(reply) : [{ text: reply }];
  const given = turn.answers ?? answers[turn.question] ?? [];
  const asked = turn.whole ? steps : steps.slice(0, given.length + 1);
  return asked.map(({ text }, index) => (
    <Fragment key={index + text}>
      <article
        className="reply-message"
        data-asking={(pending && index === given.length) || undefined}
        aria-label={nameOf(turn.asker) ?? 'Banana'}
      >
        <span className="chat-author">
          <Robot role={turn.asker} />
        </span>
        <div>
          {pending && index === given.length && (
            <QuestionAuthor role={turn.asker} nameOf={nameOf} />
          )}
          <p dir="auto">{turn.question ? <QuestionText text={text} /> : text}</p>
          {description && <p dir="auto">{description}</p>}
        </div>
      </article>
      {index < steps.length - 1 && given[index] && (
        <CreatorMessage turn={given[index]} player={player} now={now} />
      )}
    </Fragment>
  ));
}

function Conversation({
  resend,
  pendingId,
  turns,
  current,
  outgoing,
  player,
  expanded,
  toggle,
  stateOf,
  answers,
  workers,
  nameOf,
}) {
  const messages = useRef(null);
  const reduced = useReducedMotion();
  const transition = { duration: reduced ? 0 : 0.2, ease: [0.22, 1, 0.36, 1] };
  const [now, setNow] = useState(Date.now);
  const [edges, setEdges] = useState({ start: true, end: true });
  const latest = useRef(true);
  const lastSize = useRef({});
  const lastSent = outgoing?.sentAt ?? turns.at(-1)?.sentAt;
  function measure() {
    const el = messages.current;
    if (!el) return;
    if (!el.clientHeight) return;
    const size = lastSize.current;
    if (latest.current && (size.content !== el.scrollHeight || size.viewport !== el.clientHeight))
      el.scrollTop = el.scrollHeight;
    lastSize.current = { content: el.scrollHeight, viewport: el.clientHeight };
    latest.current = el.scrollHeight - el.scrollTop - el.clientHeight < 2;
    const start = el.scrollTop < 1,
      end = latest.current;
    setEdges((old) => (old.start === start && old.end === end ? old : { start, end }));
  }
  useEffect(() => {
    if (!expanded) return;
    setNow(Date.now());
    const timer = setInterval(() => setNow(Date.now()), 15000);
    return () => clearInterval(timer);
  }, [expanded]);
  useLayoutEffect(() => {
    if (!expanded || !lastSent) return;
    const el = messages.current;
    latest.current = true;
    el.scrollTop = el.scrollHeight;
    measure();
    const observer = new ResizeObserver(() => {
      if (latest.current) el.scrollTop = el.scrollHeight;
      measure();
    });
    observer.observe(el);
    observer.observe(el.firstElementChild);
    return () => observer.disconnect();
  }, [expanded, lastSent]);
  if (!turns.length && !outgoing) return null;
  return (
    <div className="chat-stack">
      <button
        className="lift"
        type="button"
        aria-label="Conversation"
        aria-controls="conversation"
        aria-expanded={expanded}
        onClick={toggle}
      >
        <motion.span
          initial={false}
          animate={{ rotate: expanded ? 90 : -90 }}
          transition={transition}
        >
          <Icon name="right" />
        </motion.span>
      </button>
      {expanded && !(edges.start && edges.end) && (
        <div className="history-nav">
          <button
            type="button"
            aria-label="First message"
            disabled={edges.start}
            onClick={() => {
              latest.current = false;
              messages.current.scrollTop = 0;
              measure();
            }}
          >
            <Icon name="up" />
          </button>
          <button
            type="button"
            aria-label="Latest message"
            disabled={edges.end}
            onClick={() => {
              messages.current.scrollTop = messages.current.scrollHeight;
              measure();
            }}
          >
            <Icon name="up" />
          </button>
        </div>
      )}
      <motion.section
        initial={{ height: 0, opacity: 0 }}
        animate={{ height: expanded ? 'auto' : 0, opacity: expanded ? 1 : 0 }}
        transition={transition}
        onAnimationComplete={() => {
          if (expanded && messages.current) {
            messages.current.scrollTop = messages.current.scrollHeight;
            measure();
          }
        }}
        id="conversation"
        ref={messages}
        aria-label="Conversation"
        tabIndex={edges.start && edges.end ? undefined : 0}
        className="chat-history"
        inert={!expanded}
        data-start={edges.start}
        data-end={edges.end}
        onScroll={measure}
      >
        <div className="chat-messages">
          {turns.map((turn) => (
            <motion.div
              key={turn.id ?? turn.sentAt}
              className="chat-turn"
              initial={reduced ? false : { opacity: 0 }}
              animate={{ opacity: 1 }}
              transition={transition}
            >
              <CreatorMessage turn={turn} player={player} now={now} />
              {turn.handoffs?.map((item) => (
                <Handoff key={item.role} item={item} name={nameOf(item.role) ?? item.role} />
              ))}
              {turn.jobs?.map((job) => (
                <Activity
                  key={job.slot}
                  job={stateOf(job)}
                  workers={workers.filter((robot) => robot.job === job.id)}
                />
              ))}
              {turn.pending && (
                <Activity
                  asker={turn.asker}
                  nameOf={nameOf}
                  workers={workers.filter((robot) => !robot.turn || robot.turn === turn.attempt)}
                />
              )}
              {turn.queued?.map(({ role, label, goal }) => (
                <Outcome key={role + goal} state="Queued" role={role} icon="tickets">
                  Queued <strong>{label}</strong>
                </Outcome>
              ))}
              {turn.failure && (
                <Outcome state="Failed" icon="alert" retry={turn.request && (() => resend(turn))}>
                  {turn.failure}
                </Outcome>
              )}
              {turn.note && (
                <Outcome state="Settled" icon="check">
                  {turn.note}
                </Outcome>
              )}
              {turn.response?.reply && turn.response !== current && (
                <Reply
                  pending={!!pendingId && pendingId === turn.question}
                  turn={turn}
                  answers={answers}
                  player={player}
                  now={now}
                  nameOf={nameOf}
                />
              )}
            </motion.div>
          ))}
          {outgoing && (
            <div key={outgoing.sentAt} className="chat-turn">
              <CreatorMessage turn={outgoing} player={player} now={now} />
              <Activity asker={outgoing.asker} nameOf={nameOf} />
            </div>
          )}
        </div>
      </motion.section>
    </div>
  );
}

function Design({ card, close, change, undo, chat }) {
  const dialog = useRef(null);
  const field = useRef(null);
  const [row, select] = useState(null);
  const [value, setValue] = useState('');
  const settled = card.move === 'sketch';
  const plan = useMemo(() => sections(card.brief), [card]);
  const dirty = !!row && value.trim() !== row.text;
  const result = dirty ? revise(card.brief, row.id, value) : null;
  const effect = result?.brief ? sections(result.brief).progression : plan.progression;
  useLayoutEffect(() => {
    dialog.current.showModal();
  }, []);
  useLayoutEffect(() => {
    if (row) field.current.select();
  }, [row]);
  function done(next) {
    dialog.current.close();
    close();
    next?.();
  }
  function task() {
    const node = dialog.current;
    done(() =>
      node.dispatchEvent(
        new CustomEvent('banana-task-draft', {
          bubbles: true,
          detail: row.text,
        }),
      ),
    );
  }
  return (
    <dialog
      id="design-board"
      ref={dialog}
      aria-labelledby="design-title"
      onCancel={(event) => {
        event.preventDefault();
        if (row) select(null);
        else done();
      }}
    >
      <div className="design-titlebar">
        <h2 id="design-title">Design</h2>
        {!row && settled && undo && (
          <button type="button" className="idea-undo" onClick={undo}>
            Undo
          </button>
        )}
        <button type="button" className="design-close" onClick={() => done()}>
          Close
        </button>
      </div>
      {!settled ? (
        <p className="design-summary" dir="auto">
          {card.brief}
        </p>
      ) : (
        <div className="decisions">
          {plan.rows.map((item) =>
            row === item ? (
              <div className="design-editor" key={item.id}>
                <strong>{row.label}</strong>
                <div>
                  <textarea
                    aria-label={row.label}
                    ref={field}
                    dir="auto"
                    rows={2}
                    maxLength={2000}
                    value={value}
                    onChange={(e) => setValue(e.target.value)}
                  />
                  {result?.brief && (
                    <p className="design-preview">
                      <del dir="auto">{row.text}</del>
                      <ins dir="auto">{result.text}</ins>
                    </p>
                  )}
                  {result?.error && value.trim() && <p role="alert">{result.error}</p>}
                  {effect !== plan.progression && (
                    <p className="design-effect" aria-live="polite">
                      <strong>Progression</strong>{' '}
                      {plan.progression && <del>{plan.progression}</del>}{' '}
                      <ins>{effect || 'Unknown'}</ins>
                    </p>
                  )}
                  <div className="design-edit-actions">
                    {!dirty && (
                      <button type="button" className="design-task" onClick={task}>
                        New task
                      </button>
                    )}
                    <button type="button" onClick={() => select(null)}>
                      Cancel
                    </button>
                    <button
                      type="button"
                      className="design-save"
                      disabled={!result?.brief}
                      onClick={() => {
                        select(null);
                        change(result.brief);
                      }}
                    >
                      Save
                    </button>
                  </div>
                </div>
              </div>
            ) : (
              <button
                key={item.id}
                type="button"
                disabled={!!row}
                onClick={() => {
                  select(item);
                  setValue(item.text);
                }}
              >
                <strong>{item.label}</strong>
                <span dir="auto">{item.text}</span>
              </button>
            ),
          )}
          {plan.progression && effect === plan.progression && (
            <div>
              <strong>Progression</strong>
              <span>
                {plan.progression}{' '}
                {/ventas?$/.test(plan.progression) ? 'para la primera compra' : 'to first purchase'}
              </span>
            </div>
          )}
        </div>
      )}
      {!row && (
        <div className="design-actions">
          {chat && (
            <button type="button" onClick={() => done(chat)}>
              Ask Interviewer
            </button>
          )}
        </div>
      )}
    </dialog>
  );
}

const pollMs = 2000;
const stops = /^(?:stop|cancel|par[aá]|detente|cancelar)[.!]?$/i;
function useOmnibox({ project, log, patch, restore, setIssue, showBrief, aimed, setAimed }) {
  const [chip, setChip] = useState(null);
  const [specialist, setSpecialist] = useState(null);
  const [picked, showPicked] = useState([]);
  const held = useRef(picked);
  function setPicked(objects) {
    held.current = objects;
    showPicked(objects);
  }
  const [asking, setAsking] = useState(0);
  const [answers, setAnswers] = useState({});
  const latestTurn = useRef(null);
  const retrying = useRef(new Set());
  const followUp = useRef(null);
  const { work } = project;
  const hud = work?.hud;
  const working = asking > 0 || moving(project.roster);
  const shelf = hud?.omnibox.pendingClarification;
  const loading = shelf?.loading === true && !!shelf.models?.length;
  const interval = working ? pollMs : loading ? 600 : 0;

  useEffect(() => {
    if (!hud || !interval) return;
    let open = true;
    let timer;
    async function poll() {
      if (!document.hidden) await project.refresh();
      if (open) timer = setTimeout(poll, interval);
    }
    timer = setTimeout(poll, interval);
    return () => {
      open = false;
      clearTimeout(timer);
    };
  }, [!!hud, interval]);

  function clear() {
    setChip(null);
    setSpecialist(null);
    setPicked([]);
    aimAtObjects(false);
  }

  function settle(kind, before, after) {
    if (kind === 'undone' && before.undo) project.decide(before.undo, 'Removed');
    if (kind !== 'reject' || !after) return;
    for (const { job } of before.reviews)
      if (!after.reviews.some((item) => item.job === job)) project.decide(job, 'Removed');
  }

  async function retry(job, target) {
    setIssue('');
    const turn = crypto.randomUUID();
    log({
      id: turn,
      attempt: job,
      message: 'Try again',
      sentAt: Date.now(),
      target,
      pending: true,
    });
    setAsking((count) => count + 1);
    let result;
    try {
      project.resume(job);
      result = await continueBuild(job);
    } catch (error) {
      if (error.message === 'signed out') signIn('');
      result = { failure: error.message };
    }
    await project.refresh();
    setAsking((count) => count - 1);
    report(turn, 'Try again', result, true);
    if (result.failure) setIssue(result.failure);
  }

  function report(
    turn,
    title,
    { asker, build, failure, note, question, queued, reply },
    whole,
    request,
  ) {
    patch(turn, {
      whole,
      request,
      failure,
      pending: false,
      question,
      asker,
      queued,
      note,
      ...(reply && { response: { reply } }),
      ...(build && {
        jobs: [{ slot: 1, id: build.job, role: build.role, title, state: 'Ready' }],
      }),
    });
  }

  async function resend({ id, request, message, images }) {
    if (retrying.current.has(id)) return;
    retrying.current.add(id);
    try {
      await send({ ...request, shown: message, images, typed: true, retryTurn: id });
    } finally {
      retrying.current.delete(id);
    }
  }

  async function send({
    id = crypto.randomUUID(),
    retryTurn,
    previous,
    specialist = to.role ?? null,
    message,
    shown = message,
    targets = [],
    using = null,
    images,
    model,
    typed,
    aside,
  }) {
    const turn = retryTurn ?? crypto.randomUUID();
    const before = project.current();
    const waiting = targets[0]?.job;
    const correction = [targets[0]?.said, message].filter(Boolean).join('\n');
    const at = targets.map(({ label }) => label).join(', ');
    const asker = aside ? undefined : pending?.askedBy;
    const replyTo = retryTurn
      ? previous.replyTo
      : typed &&
          !model &&
          !stops.test(message) &&
          !shelf?.models &&
          shelf?.question &&
          (pending || targets === followUp.current?.targets)
        ? shelf.id
        : undefined;
    const request =
      typed && !stops.test(message) && !/^(undo|reject|deshacer)$/i.test(message)
        ? { message, targets, using, specialist, previous: { id, replyTo } }
        : undefined;
    latestTurn.current = turn;
    if (retryTurn) patch(turn, { pending: true, failure: undefined });
    else {
      log({
        id: turn,
        attempt: id,
        request,
        message: shown,
        sentAt: Date.now(),
        target: at === message ? undefined : at,
        images,
        asker,
        pending: true,
      });
      if (aside) setSpecialist(null);
      else clear();
    }
    setIssue('');
    setAsking((count) => count + 1);
    project.begin(shown);
    let result;
    try {
      if (retryTurn) {
        const current = await project.refresh();
        result = received(current, previous.id);
        if (!result && (!current?.hud || moving(current.hud.roster))) {
          request.previous = previous;
          result = { failure: current?.hud ? 'Still working' : 'Connection lost' };
        }
        if (!result) patch(turn, { request, attempt: id, handoffs: undefined });
      }
      if (!result) {
        result = waiting
          ? await correct({ id, job: waiting, message: correction })
          : await prompt({
              id,
              message,
              chip: using,
              targets: targets.flatMap(({ path }) => path ?? []),
              spot: targets.find(({ spot }) => spot)?.spot,
              images: images?.map(({ url }) => url),
              model,
              offer: model ? pending.id : undefined,
              replyTo,
              specialist: stops.test(message) ? undefined : (specialist ?? undefined),
            });
      }
      const after = result.failure ? undefined : await project.refresh();
      settle(result.kind, before, after);
      // A chosen model is in the world already, unless its card still waits.
      const { job } = (model && result.build) || {};
      if (job && !after?.reviews.some((item) => item.job === job)) project.decide(job, 'Accepted');
      if (result.kind === 'point') aimAtObjects(true);
    } catch (error) {
      if (error.message === 'signed out') {
        flushSync(() => patch(turn, { request: undefined }));
        restore(shown, true);
        return;
      }
      const gone = targets.length > 0 && error.message === 'Out of date';
      const changed = targets.length > 1 ? 'One of these objects changed' : 'This object changed';
      const current = await project.refresh();
      const reason = error instanceof TypeError ? 'Connection lost' : error.message;
      result = received(current, id) ?? { failure: gone ? changed : reason, gone };
    }
    setAsking((count) => count - 1);
    if (latestTurn.current === turn) project.settle(!!result.brief);
    const { failure, gone, brief } = result;
    report(turn, shown, result, !!waiting, failure && !gone ? request : undefined);
    if (brief) showBrief(brief);
    if (latestTurn.current !== turn) return;
    const pointed = aimed?.path && targets[0] === aimed;
    if (result.kind === 'clarify' && targets[0]?.path && !waiting)
      followUp.current = {
        id: result.question,
        revision: before?.revision,
        targets: targets.map(({ path, label }) => ({ path, label })),
      };
    else if (!failure || gone) followUp.current = null;
    if (pointed && !aside && (gone || (!failure && !aimed.draft)))
      setAimed((current) => (current === aimed ? null : current));
    if (waiting && result.kind === 'clarify' && !held.current.length)
      setPicked([{ ...targets[0], said: correction }]);
    if (!failure) return true;
    setIssue(failure);
    if (aside) {
      setSpecialist(to.role);
      return false;
    }
    if ((!request || gone) && !retryTurn && typed && restore(shown, false, images)) {
      setSpecialist(to.role);
      // Without its screen, a revision is an ordinary request again.
      setChip(gone && using === 'game-ui' ? null : using);
      if (!gone && !pointed) setPicked(targets);
    }
  }

  const free = !chip && !picked.length;
  const pending = free ? shelf : undefined;
  const steps = pending?.question ? questions(pending.question) : [];
  const given = answers[pending?.id] ?? [];
  const step = steps[given.length];
  const question = pending &&
    (pending.candidates || step) && {
      ...pending,
      ...(step && {
        question: step.text,
        options: pending.options.length ? pending.options : step.options,
        at: given.length + 1,
        steps: steps.length,
      }),
      candidates: pending.candidates?.map(({ path }) => ({
        path,
        label: targetName(path),
      })),
    };
  const prior =
    shelf && followUp.current?.id === shelf.id && followUp.current.revision === work.revision
      ? followUp.current.targets
      : [];
  const continuing = prior.length && !picked.length && chip !== 'game-ui' && !aimed?.path;
  const asked = question ?? (continuing ? shelf : undefined);
  const to = recipient({
    specialists: hud?.omnibox.specialists,
    chosen: specialist,
    replying: !!asked,
    asker: askerName(asked?.askedBy, project.nameOf),
    editing: chip === 'game-ui' || picked[0]?.job ? picked[0]?.label : undefined,
  });
  function answer(path) {
    const label = targetName(path);
    return send({ id: question.id, message: label, targets: [{ path, label }] });
  }
  const take = ({ id, name }) => send({ message: name, model: id });
  async function respond(message, images) {
    const usePoint = !picked.length && chip !== 'game-ui' && !stops.test(message);
    const targets = usePoint ? (aimed?.path ? [aimed] : prior) : picked;
    if (!question?.steps || question.steps === 1 || stops.test(message))
      return send({ message, targets, using: chip, images, typed: true });
    const all = [...given, { message, sentAt: Date.now() }];
    const keep = (list) => setAnswers((previous) => ({ ...previous, [question.id]: list }));
    keep(all);
    if (step !== steps.at(-1)) return;
    const said = steps.map(({ text }, index) => text + '\n' + all[index].message).join('\n\n');
    if (!(await send({ message: said, shown: message, targets, images, typed: true }))) keep(given);
  }
  function back() {
    setAnswers((previous) => ({ ...previous, [question.id]: given.slice(0, -1) }));
    return given.at(-1).message;
  }
  function forget(id) {
    if (followUp.current?.id === id) followUp.current = null;
    setAnswers(({ [id]: _, ...remaining }) => remaining);
  }
  const most = hud?.omnibox.targets ?? 0;
  function pick(path, mark, several) {
    if (question?.candidates) {
      if (question.candidates.some((item) => item.path === path)) return answer(path);
      return setIssue('Not one of these');
    }
    const object = { path, label: targetName(path), mark };
    if (!several) return setPicked([object]);
    const others = held.current.filter((item) => item.path !== path);
    if (others.length < held.current.length) return setPicked(others);
    if (others.length === most) return setIssue(`${most} objects at most`);
    setPicked([...others, object]);
  }
  function point() {
    aimAtObjects(hud?.omnibox.spots && !question?.candidates ? 'ground' : true);
  }
  function gather() {
    if (chip === 'game-ui') clear();
    setPicked(held.current.filter(({ path }) => path));
    aimAtObjects('many');
  }
  async function stop() {
    try {
      await prompt({ id: crypto.randomUUID(), message: 'stop' });
    } catch (error) {
      setIssue(error.message);
    }
    await project.refresh();
  }

  return {
    hud,
    chip,
    setChip,
    picked,
    setPicked,
    working,
    question,
    asked,
    recipient: to,
    direct: setSpecialist,
    planned: free && to.kind === 'auto' && !working && project.planned,
    clear,
    answer,
    take,
    pick,
    point,
    send,
    gather: most < 2 || question?.candidates ? undefined : gather,
    stop,
    retry,
    answers,
    resend,
    submit: respond,
    back,
    forget,
  };
}

function AddMenu({ point, gather, suggest, attach }) {
  const menu = useRef(null);
  useLayoutEffect(() => {
    menu.current.querySelector('button:enabled')?.focus({ preventScroll: true });
  }, []);
  const rows = [
    ['point', 'Point and Prompt', 'Click a spot and prompt there', point],
    ['layers', 'Many', 'One note on several spots', gather],
    ['bulb', 'Suggestions', 'Ideas for what to add next', suggest],
    ['image', 'Attach images', 'Or paste them into your message', attach],
  ];
  return (
    <section ref={menu} className="add-menu chat-popover" aria-label="Add">
      {rows.map(([icon, label, detail, run]) => (
        <button type="button" key={label} disabled={!run} onClick={run}>
          <Icon name={icon} />
          <strong>{label}</strong>
          <span>{detail}</span>
        </button>
      ))}
    </section>
  );
}

function SpecialistMenu({ specialists, at, choose }) {
  return (
    <section className="add-menu specialists chat-popover" aria-label="Specialists">
      {specialists.map(({ role, label }, index) => (
        <button
          type="button"
          key={role}
          aria-current={index === at || undefined}
          onClick={() => choose(role)}
        >
          <Robot role={role} />
          <strong>{shortLabel(label)}</strong>
        </button>
      ))}
    </section>
  );
}

function Composer({
  owner,
  ref,
  beforeOpen,
  card,
  setCard,
  expanded,
  setExpanded,
  player,
  busy,
  setBusy,
  project,
  drawing,
  setDrawing,
}) {
  const files = useMedia();
  const input = useRef(null),
    answer = useRef(null),
    panel = useRef(null);
  const [popup, setPopup] = useState(null);
  const [search, setSearch] = useState({ query: '', at: 0 });
  const [historyOpen, setHistoryOpen] = useState(false);
  const [compact, setCompact] = useState(() => matchMedia('(max-width: 920px)').matches);
  useEffect(() => {
    const query = matchMedia('(max-width: 920px)');
    const resize = () => setCompact(query.matches);
    query.addEventListener('change', resize);
    return () => query.removeEventListener('change', resize);
  }, []);
  const [design, setDesign] = useState(false);
  const [turns, setTurns] = useState([]);
  const handoffs = project.roster?.handoffs;
  useLayoutEffect(() => {
    if (!handoffs?.length) return;
    const byTurn = Map.groupBy(handoffs, (item) => item.turn);
    setTurns((previous) =>
      previous.map((turn) => {
        const items = byTurn.get(turn.attempt);
        return items ? { ...turn, handoffs: items } : turn;
      }),
    );
  }, [handoffs]);
  const retryKey = owner && 'banana.requests.v1.' + RETRY_WORLD + '.' + owner;
  const [loaded, setLoaded] = useState(null);
  useLayoutEffect(() => {
    if (!retryKey) return;
    const recovered = savedRequests(retryKey);
    if (recovered.length) {
      setTurns((previous) => [...recovered, ...previous]);
      setHistoryOpen(true);
    }
    setLoaded(retryKey);
  }, [retryKey]);
  useEffect(() => {
    if (loaded && loaded === retryKey) saveRequests(loaded, turns);
  }, [loaded, retryKey, turns]);
  const [outgoing, setOutgoing] = useState(null);
  const showingActivity = outgoing && historyOpen;
  const [hasInput, setHasInput] = useState(false);
  const [live, setLive] = useState(null);
  const sendFailure = card ? 'Couldn’t send your answer.' : 'Couldn’t send your idea.';
  const resumeFailure = 'This interview is unavailable.';
  const { issue, setIssue } = project;
  const [screen, setScreen] = useState(null);
  const [aiming, setAiming] = useState(false);
  const [images, setImages] = useState([]);
  const chooser = useRef(null);
  const omni = !!project.work?.hud && !busy && card?.move !== 'ask';
  const [aimed, setAimed] = useState(null);
  const omnibox = useOmnibox({
    aimed,
    setAimed,
    project,
    log: logTurn,
    patch: patchTurn,
    restore(message, leaving, sent = []) {
      if (leaving) return signIn(message);
      if (answer.current.value.trim()) return false;
      answer.current.value = message;
      setImages((added) => [...sent, ...added].slice(0, imageLimit));
      syncSend();
      return true;
    },
    setIssue,
    showBrief(brief) {
      const next = asSketch(brief.slice(0, 2000));
      history.current.push(card);
      setCard(next);
      remember(next);
    },
  });
  const { question, asked } = omni && !screen ? omnibox : {};
  const correcting = omni && !!omnibox.picked[0]?.job;
  const imageLimit = (omni && !screen && !correcting && omnibox.hud.omnibox.images) || 0;
  const attached = imageLimit ? images : [];
  const held = omnibox.picked.flatMap(({ mark }) => mark ?? []);
  const marked = [...held, ...(aimed?.path ? [aimed.mark] : [])];
  useEffect(() => markObjects(marked), [marked.join()]);
  useEffect(() => {
    if (!omni) setAimed(null);
  }, [omni]);
  const pending = useRef(null),
    history = useRef([]);
  const active = omni || expanded || !card;
  const asking = card?.move === 'ask' && !busy;
  const settled = card?.move === 'sketch';
  const placeholder = screen
    ? 'What should change?'
    : omni
      ? question
        ? 'Your answer'
        : omnibox.picked.length
          ? 'What should change?'
          : omnibox.hud.omnibox.placeholder
      : asking
        ? 'Your answer'
        : card
          ? 'Ask the Interviewer'
          : 'Game idea';
  const tag = activeTag();
  const to = screen ? recipient({ editing: screen.label }) : omni ? omnibox.recipient : null;
  const specialists =
    (omni && ['auto', 'specialist'].includes(to.kind) && omnibox.hud.omnibox.specialists) || [];
  const matches = popup === 'specialists' ? matching(specialists, search.query) : [];
  const several = omni && !screen && (aiming === 'many' || omnibox.picked.length > 1);
  const objects = several ? omnibox.picked : [];
  const model = omni && omnibox.hud.model;
  const adding = popup === 'menu' || popup === 'ideas';
  const canSuggest = (omni || !card) && !screen && !hasInput;
  const ideas = omni && (card || project.work.units.length) ? additions : starters;
  const told =
    question?.question &&
    historyOpen &&
    turns.some((turn) => turn.question === question.id && turn.response?.reply);
  const feedback = question && !told && (question.question ?? 'Which one?');
  const stepped = question?.steps > 1;
  const planned = omni && !screen && !question && !hasInput && omnibox.planned;
  const inlineQuestion =
    told &&
    !stepped &&
    !question.models &&
    !question.candidates?.length &&
    !question.options?.length;
  const choices = planned || (!!question && !inlineQuestion);
  const title = screen
    ? screen.question
    : omni
      ? feedback || ''
      : busy
        ? 'Thinking…'
        : card
          ? card.reply
          : 'What are we making?';
  const description = asking && card.description;
  const stopping = omni && omnibox.working && !hasInput;
  const details = active && asking && (description || card.example);
  function findSpecialist() {
    const { value, selectionStart } = answer.current;
    const query = mention(value, selectionStart)?.query;
    const found = query !== undefined && matching(specialists, query).length > 0;
    if (found) setSearch({ query, at: 0 });
    if (found || popup === 'specialists') setPopup(found ? 'specialists' : null);
  }
  function direct(role) {
    const field = answer.current;
    const typed = mention(field.value, field.selectionStart);
    if (typed) {
      field.value = typed.rest;
      field.setSelectionRange(typed.start, typed.start);
      syncSend();
    }
    omnibox.direct(role);
    setIssue('');
    setPopup(null);
    focusAnswer();
  }
  function clearRecipient() {
    if (to.kind === 'question') return closeQuestion();
    if (screen) return target(null);
    setIssue('');
    if (to.kind === 'specialist') omnibox.direct(null);
    else {
      omnibox.setPicked([]);
      omnibox.setChip(null);
    }
    focusAnswer();
  }
  function syncSend() {
    const field = active ? answer.current : input.current;
    setHasInput(Boolean(field?.value.trim()));
  }
  useLayoutEffect(() => {
    const draft = takeDraft();
    if (draft) (active ? answer : input).current.value = draft;
  }, []);
  useLayoutEffect(syncSend, [active, busy, card]);
  useEffect(() => {
    if (!popup) return;
    function close(event) {
      if (event.type === 'keydown') {
        if (event.key !== 'Escape') return;
        (active ? answer : input).current.focus({ preventScroll: true });
      } else if (event.target.closest('.chat-popover,.visuals,.idea-picker,.recipient,.point-card'))
        return;
      setPopup(null);
    }
    document.addEventListener('pointerdown', close);
    window.addEventListener('keydown', close);
    return () => {
      document.removeEventListener('pointerdown', close);
      window.removeEventListener('keydown', close);
    };
  }, [popup, active]);
  function openHistory() {
    setPopup(null);
    setHistoryOpen(true);
  }
  function logTurn(turn) {
    setTurns((previous) => [...previous.slice(-39), turn]);
  }
  function patchTurn(id, change) {
    setTurns((previous) =>
      previous.map((turn) => (turn.id === id ? { ...turn, ...change } : turn)),
    );
  }
  const phase = busy
    ? 'thinking'
    : omni && question
      ? 'question'
      : omni && omnibox.working
        ? 'thinking'
        : !card
          ? 'idea'
          : card.move === 'sketch'
            ? 'brief'
            : 'question';

  useLayoutEffect(() => {
    if (active && !design && !omni) {
      answer.current.focus({ preventScroll: true });
      for (const text of panel.current.children) text.scrollTop = 0;
    }
  }, [active, card, busy, design]);

  useLayoutEffect(() => {
    if (!omni) return;
    beforeOpen();
    const { value } = input.current;
    if (value && !answer.current.value) answer.current.value = value;
    input.current.value = '';
    if (document.activeElement === input.current) answer.current.focus({ preventScroll: true });
    syncSend();
  }, [omni]);

  function focusAnswer() {
    requestAnimationFrame(() => answer.current.focus({ preventScroll: true }));
  }
  function clearTarget() {
    omnibox.clear();
    setScreen(null);
    setIssue('');
    setPopup(null);
  }
  async function closeQuestion() {
    const { id, candidates } = asked;
    const draft = answer.current.value;
    if (!(await settle(() => dismissQuestion(id)))) return;
    const turn = turns.findLast((item) => item.question === id);
    if (turn) patchTurn(turn.id, { answers: omnibox.answers[id] ?? [] });
    omnibox.forget(id);
    const next = project.current()?.hud?.omnibox.pendingClarification;
    if (candidates && !next?.candidates) aimAtObjects(false);
    if (answer.current.value === draft) {
      answer.current.value = '';
      syncSend();
    }
    setImages((current) => current.filter((image) => !attached.includes(image)));
  }
  async function settle(run) {
    setIssue('');
    let success = false;
    try {
      await run();
      success = true;
    } catch (error) {
      if (error.message === 'signed out') return signIn(answer.current.value);
      setIssue(error.message);
    }
    await project.refresh();
    focusAnswer();
    return success;
  }
  async function attach(files) {
    setPopup(null);
    setIssue('');
    focusAnswer();
    const found = await Promise.allSettled(
      files.slice(0, imageLimit).map(async (file) => ({
        id: crypto.randomUUID(),
        name: file.name,
        url: await readImage(file),
      })),
    );
    const read = found.flatMap(({ value }) => value ?? []);
    setImages((added) => [...added, ...read].slice(0, imageLimit));
    if (images.length + files.length > imageLimit) setIssue('Up to ' + imageLimit + ' images');
    else if (read.length < files.length) setIssue('Couldn’t open this image');
  }
  function onPaste(event) {
    const files = imageLimit ? pastedImages(event.clipboardData) : [];
    if (!files.length) return;
    event.preventDefault();
    attach(files);
  }
  function reply(send) {
    openHistory();
    const sent = send();
    focusAnswer();
    return sent;
  }

  function leave(nextFocus = input) {
    if (omni) return clearTarget();
    pending.current?.abort();
    pending.current = null;
    setBusy(false);
    setOutgoing(null);
    setPopup(null);
    setExpanded(false);
    setIssue('');
    setScreen(null);
    if (card || !busy) {
      answer.current.value = '';
      setHasInput(false);
    } else if (outgoing) {
      answer.current.value = outgoing.draft;
    }
    requestAnimationFrame(() => nextFocus.current?.focus({ preventScroll: true }));
  }

  function show(next, local = false) {
    setPopup(null);
    if (!local) {
      setExpanded(true);
      answer.current.value = '';
    }
    setCard(next);
    const stored = remember(next);
    setIssue(stored ? '' : 'Storage unavailable. Changes last until reload.');
    return stored;
  }

  function update(next, local) {
    history.current.push(card);
    if (history.current.length > 20) history.current.shift();
    return show(next, local);
  }

  function activeTag() {
    if (!omni || screen || omnibox.recipient.kind === 'revision') return null;
    const [picked, ...others] = omnibox.picked;
    if (picked && !others.length && aiming !== 'many') {
      return {
        icon: 'pin',
        label: picked.label,
        title: picked.path,
        clear() {
          setIssue('');
          omnibox.setPicked([]);
          focusAnswer();
        },
      };
    }
    if (!aiming && aimed?.path && omnibox.recipient.kind === 'specialist')
      return {
        icon: 'pin',
        label: aimed.label,
        title: aimed.path,
        clear() {
          setAimed(null);
          focusAnswer();
        },
      };
    if (!aiming) return null;
    const clear = () => aimAtObjects(false);
    return aiming === 'many'
      ? { icon: 'layers', label: 'Many', clear }
      : { icon: 'pin', label: 'Point', clear };
  }
  function target(next) {
    omnibox.clear();
    setPopup(null);
    setIssue('');
    setScreen(next);
    setExpanded(true);
    requestAnimationFrame(() => answer.current.focus({ preventScroll: true }));
  }
  async function drawScreen(message) {
    const id = crypto.randomUUID();
    const title = screen.label;
    const job = { slot: 1, kind: 'layers', title, state: 'Building' };
    logTurn({ id, message, sentAt: Date.now(), jobs: [job] });
    answer.current.value = '';
    syncSend();
    setIssue('');
    setDrawing(true);
    openHistory();
    let failure, clarification;
    try {
      const result = await draw(id, message, { job: screen.job, path: screen.path });
      if (result.kind === 'clarify') clarification = result.questions.join('\n');
      else if (result.kind !== 'preview') failure = failures[result.kind](result);
    } catch (error) {
      if (error.message === 'signed out') return signIn(message);
      failure = error.message;
    }
    const incomplete = failure || clarification;
    patchTurn(id, { jobs: incomplete ? [] : [{ ...job, state: 'Ready' }] });
    if (incomplete) {
      if (!answer.current.value.trim()) answer.current.value = message;
      setScreen((current) =>
        current === screen ? { ...screen, question: clarification } : current,
      );
      if (failure) setIssue(failure);
    } else setScreen(null);
    syncSend();
    setDrawing(false);
    await project.refresh();
  }

  function openLocalIdea() {
    input.current.value = answer.current.value;
    leave();
    if (card?.brief) setDesign(true);
  }

  async function send(data) {
    const current = new AbortController();
    pending.current = current;
    const sentAt = Date.now();
    const original = answer.current.value;
    setBusy(true);
    setPopup(null);
    setIssue('');
    try {
      const signal = AbortSignal.any([current.signal, AbortSignal.timeout(35000)]);
      if (data.action === 'reply' && !card && !live) {
        const availability = await request({ action: 'open' }, signal);
        if (pending.current !== current) return;
        if (availability.live === false) {
          setLive(false);
          if (data.message.length > 2000) return setIssue('Ideas are limited to 2,000 characters.');
          logTurn({ message: data.message, sentAt });
          openHistory();
          if (update(asSketch(data.message))) leave();
          return;
        }
        if (availability.live !== true) throw Error('Invalid interview status');
        setLive(true);
      }
      if (data.action === 'reply') {
        setOutgoing({
          message: data.message,
          sentAt,
          draft: original,
          asker: interviewer.role,
        });
        answer.current.value = '';
        openHistory();
      }
      const response = await request(data, signal);
      if (pending.current !== current) return;
      if (data.action === 'resume') {
        const { message, sentAt, response: reply } = response;
        if (
          typeof message !== 'string' ||
          !message.trim() ||
          message.length > 6000 ||
          !Number.isSafeInteger(sentAt) ||
          sentAt <= 0 ||
          !Number.isFinite(new Date(sentAt).getTime()) ||
          !validCard(reply) ||
          reply.move === 'stop'
        )
          throw Error('Invalid interview');
        logTurn({ message, sentAt, response: reply, asker: interviewer.role });
        setLive(true);
        show(reply);
        openHistory();
      } else if (data.action === 'open') {
        setLive(response?.live === true);
        if (!response?.live) openLocalIdea();
      } else {
        if (!validCard(response)) throw Error('Invalid reply');
        if (response.move === 'stop') return leave();
        logTurn({ message: data.message, sentAt, response, asker: interviewer.role });
        update(response);
      }
    } catch (error) {
      if (pending.current !== current) return;
      answer.current.value = original;
      if (error.message === 'signed out' && data.action !== 'resume') return signIn(original);
      if (data.action === 'resume') {
        setIssue(resumeFailure);
      } else if (data.action === 'open') {
        openLocalIdea();
      } else if (error.message === 'busy') setIssue('Another interview turn is running.');
      else if (error.message === 'limit') setIssue('This session reached its interview limit.');
      else setIssue(sendFailure);
    } finally {
      if (pending.current === current) {
        pending.current = null;
        setOutgoing(null);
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
    if (pending.current || design || (drawing && (screen || !omni))) return;
    const message = answer.current.value.trim();
    if (!message) return answer.current.focus();
    if (screen) return drawScreen(message);
    if (omni) {
      answer.current.value = '';
      syncSend();
      openHistory();
      if (!attached.length || question?.at < question?.steps) return omnibox.submit(message);
      setImages([]);
      return omnibox.submit(message, attached);
    }
    if (stops.test(message)) return leave();
    if (/^(?:skip|pasar|saltar)[.!]?$/i.test(message)) return skip();
    const previous = card && {
      brief: card.brief,
      move: card.move,
      reply: card.reply,
    };
    send({ action: 'reply', previous, message });
  }
  useImperativeHandle(ref, () => ({
    active,
    starting: !card,
    targeting: omni,
    idle: omni && !omnibox.chip && !omnibox.picked.length && !screen && !feedback,
    selecting(on) {
      setAiming(on);
      if (on) setPopup(null);
    },
    point() {
      if (screen) return;
      setIssue('');
      omnibox.point();
    },
    gather() {
      if (screen) return;
      setIssue('');
      omnibox.gather?.();
    },
    pick(path, mark) {
      setIssue('');
      if (omni && !screen && aiming !== 'many' && !question?.candidates && !omnibox.chip)
        return setAimed({ path, label: targetName(path), mark });
      const answered = omnibox.pick(path, mark, aiming === 'many');
      if (answered) openHistory();
      focusAnswer();
    },
    place(spot, mark, label) {
      setIssue('');
      setAimed({ spot, label, mark });
    },
    report: setIssue,
    draft(text) {
      if (!active) setExpanded(true);
      if (text) answer.current.value = text;
      syncSend();
      focusAnswer();
    },
    resume(token) {
      setExpanded(true);
      send({ action: 'resume', token });
    },
    revise(item) {
      const toggle = document.querySelector('#planner [data-do=toggle]');
      if (compact && toggle.ariaExpanded === 'true') toggle.click();
      if (omni && item.editable && !item.path) {
        clearTarget();
        omnibox.setPicked([{ job: item.job, label: item.title ?? item.label }]);
        return focusAnswer();
      }
      if (!omni || item.approval) return target(item);
      clearTarget();
      omnibox.setChip('game-ui');
      omnibox.setPicked([{ path: item.path, label: item.label }]);
      focusAnswer();
    },
    submit,
    directed: omni && !screen && omnibox.recipient.kind === 'specialist',
    undirect: () => omnibox.direct(null),
    retry: omnibox.retry,
    leave,
    settle,
    design() {
      if (!pending.current && card?.brief) {
        setPopup(null);
        setDesign(true);
      }
    },
    open,
  }));
  async function sendAimed(message) {
    const target = aimed;
    setAimed(null);
    openHistory();
    focusAnswer();
    const sent = await omnibox.send({ message, targets: [target], aside: true });
    if (sent === false) setAimed((next) => next ?? { ...target, draft: message });
  }
  function insertStarter(idea) {
    const field = answer.current;
    if (!field.value.trim() && !busy && (omni || !card)) {
      field.value = idea;
      if (issue === sendFailure) setIssue('');
      syncSend();
    }
    setPopup(null);
    field.focus({ preventScroll: true });
  }
  function undo() {
    if (!history.current.length) return;
    const previous = history.current.pop();
    if (previous?.move !== 'sketch') {
      setDesign(false);
      setExpanded(true);
    }
    show(previous, design);
  }
  function focusChat() {
    document.querySelector('#planner .interviewer').click();
  }
  function onKeyDown(event) {
    if (matches.length && !event.nativeEvent.isComposing) {
      const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
      const choosing = event.key === 'Tab' || (event.key === 'Enter' && !event.shiftKey);
      if (step || choosing) {
        event.preventDefault();
        if (choosing) direct(matches[search.at].role);
        else setSearch({ ...search, at: (search.at + step + matches.length) % matches.length });
        return;
      }
    }
    if (event.key === 'Enter' && !event.shiftKey && !event.nativeEvent.isComposing) {
      event.preventDefault();
      event.currentTarget.form.requestSubmit();
    }
  }

  return (
    <>
      <form
        data-slot="prompt-composer-surface"
        data-interview={phase}
        aria-label="Game interview"
        className={active ? 'interviewing' : ''}
      >
        <CameraBadge />
        <Conversation
          resend={omnibox.resend}
          pendingId={omnibox.hud?.omnibox?.pendingClarification?.id}
          turns={turns}
          player={player}
          outgoing={outgoing}
          current={active && !busy ? card : null}
          expanded={historyOpen}
          toggle={() => setHistoryOpen((open) => !open)}
          stateOf={project.stateOf}
          answers={omnibox.answers}
          workers={project.crew.filter(building).map((robot) => ({
            ...robot,
            name: project.nameOf(robot.role) ?? robot.role,
          }))}
          nameOf={project.nameOf}
        />
        <output aria-live="polite" />
        <section
          className="idea-card"
          aria-label="Game idea"
          hidden={
            !active ||
            !!showingActivity ||
            (screen ? !screen.question : omni ? !feedback && !choices : (!card || settled) && !busy)
          }
        >
          <div ref={panel} className="idea-copy" aria-live="polite">
            {feedback && question.askedBy && (
              <QuestionAuthor role={question.askedBy} nameOf={project.nameOf} portrait />
            )}
            {feedback && title.length > 120 ? (
              <section
                className="idea-heading question-body"
                dir="auto"
                aria-label="Question"
                key={title}
              >
                <QuestionText text={title} />
              </section>
            ) : (
              <h2 className="idea-heading" hidden={!title}>
                <button
                  type="button"
                  aria-keyshortcuts="ArrowUp ArrowDown ArrowLeft ArrowRight Home"
                >
                  {title}
                </button>
              </h2>
            )}
            {details && !screen && !omni && (
              <div className="idea-details" key={card.reply}>
                {description && (
                  <details name="interview-detail" className="idea-context">
                    <summary>
                      Context <Icon name="right" />
                    </summary>
                    <p className="idea-description" dir="auto">
                      {description}
                    </p>
                  </details>
                )}
                {card.example && (
                  <details name="interview-detail" className="idea-example">
                    <summary>
                      <Icon name="spark" /> Example <Icon name="right" />
                    </summary>
                    <p dir="auto">{card.example}</p>
                  </details>
                )}
              </div>
            )}
            {question?.models && (
              <Shelf
                key={question.id}
                models={question.models}
                loading={question.loading === true}
                take={(model) => reply(() => omnibox.take(model))}
              />
            )}
            {question && (
              <div className="idea-choices">
                {question.candidates?.map(({ path, label }) => (
                  <button
                    type="button"
                    key={path}
                    className="answer"
                    title={path}
                    onClick={() => reply(() => omnibox.answer(path))}
                  >
                    {label}
                  </button>
                ))}
                {question.options?.map((option) => (
                  <button
                    type="button"
                    key={option}
                    className="answer"
                    onClick={() => reply(() => omnibox.submit(option))}
                  >
                    {option}
                  </button>
                ))}
              </div>
            )}
            {planned && (
              <div className="idea-choices">
                <button
                  type="button"
                  className="answer"
                  onClick={() => reply(() => omnibox.submit('Build it'))}
                >
                  Build it
                </button>
              </div>
            )}
          </div>
          <div className="idea-actions">
            {!omni && !settled && !busy && !screen && history.current.length > 0 && (
              <Action className="idea-undo" name="undo" label="Undo" onClick={undo} />
            )}
            {stepped && (
              <>
                {question.at > 1 && (
                  <Action
                    name="undo"
                    label="Back"
                    onClick={() => {
                      const said = omnibox.back();
                      if (!answer.current.value.trim()) answer.current.value = said;
                      syncSend();
                      focusAnswer();
                    }}
                  />
                )}
                <span className="step">
                  {question.at}/{question.steps}
                </span>
              </>
            )}
            {omni && !inlineQuestion && (
              <Action
                name="close"
                className="idea-close"
                label={question ? 'Close question' : 'Close'}
                onClick={question ? closeQuestion : clearTarget}
              />
            )}
            {!omni && (card || busy) && !screen && !showingActivity && (
              <Action
                name="close"
                className="idea-close"
                label={busy ? 'Cancel' : 'Close'}
                onClick={() => leave()}
              />
            )}
          </div>
        </section>
        <div className="composer-controls">
          <div className="prompt">
            <button type="button" className="emblem" aria-label="Move command bar">
              <Icon name="grip" />
            </button>
            <input
              ref={input}
              onInput={syncSend}
              hidden={active}
              aria-label="Ask the Interviewer"
              placeholder="Ask the Interviewer"
              maxLength={6000}
              autoComplete="off"
            />
            <textarea
              ref={answer}
              onInput={() => {
                if (adding) setPopup(null);
                if (omni || screen || issue === sendFailure || issue === resumeFailure)
                  setIssue('');
                syncSend();
                findSpecialist();
              }}
              hidden={!active}
              rows={1}
              maxLength={omni || screen ? 2000 : 6000}
              readOnly={busy}
              placeholder={
                busy
                  ? showingActivity
                    ? placeholder
                    : ''
                  : omni || card || screen
                    ? placeholder
                    : title
              }
              aria-label={placeholder}
              onKeyDown={onKeyDown}
              onPaste={onPaste}
            />
            {inlineQuestion && !stopping && !showingActivity && (
              <Action
                name="close"
                className="idea-close"
                label="Close question"
                onClick={closeQuestion}
              />
            )}
            <button
              type="submit"
              className="go"
              hidden={!!showingActivity || stopping}
              disabled={!hasInput || busy || (drawing && (!!screen || !omni))}
              aria-label={!active || omni ? 'Send' : card ? 'Send answer' : 'Send idea'}
            >
              <Icon name="send" />
            </button>
            {stopping && (
              <Action name="stop" className="idea-close" label="Stop" onClick={omnibox.stop} />
            )}
            {showingActivity && (
              <Action name="close" className="idea-close" label="Cancel" onClick={() => leave()} />
            )}
          </div>
          {objects.length > 0 && (
            <ul className="prompt-objects" aria-label="Objects">
              {objects.map(({ path, label }) => (
                <li key={path}>
                  <button
                    type="button"
                    aria-label={'Remove ' + label}
                    title={path}
                    onClick={() => {
                      omnibox.setPicked(objects.filter((item) => item.path !== path));
                      focusAnswer();
                    }}
                  >
                    <span>{label}</span>
                    <Icon name="close" />
                  </button>
                </li>
              ))}
            </ul>
          )}
          {attached.length > 0 && (
            <ul className="prompt-images" aria-label="Images">
              {attached.map(({ id, name, url }) => (
                <li key={id}>
                  <img src={url} alt={name} />
                  <Action
                    name="close"
                    label={'Remove ' + name}
                    onClick={() => {
                      setImages((added) => added.filter((image) => image.id !== id));
                      focusAnswer();
                    }}
                  />
                </li>
              ))}
            </ul>
          )}
          <input
            ref={chooser}
            type="file"
            accept={imageTypes}
            multiple
            hidden
            onChange={(event) => {
              const files = [...event.target.files];
              event.target.value = '';
              if (files.length) attach(files);
            }}
          />
          <div className="chat-drag" hidden={!active}>
            <button
              type="button"
              className="idea-picker"
              aria-label="Add"
              aria-expanded={adding}
              disabled={busy}
              onClick={() => {
                setPopup(adding ? null : 'menu');
                if (adding) answer.current.focus({ preventScroll: true });
              }}
            >
              <Icon name={adding ? 'close' : 'plus'} />
            </button>
            <button
              type="button"
              className="visuals"
              disabled={busy}
              aria-pressed={omni ? omnibox.chip === 'visuals' : undefined}
              aria-expanded={popup === 'visuals'}
              onClick={() => {
                if (!omni) return setPopup(popup === 'visuals' ? null : 'visuals');
                const on = omnibox.chip === 'visuals';
                setScreen(null);
                omnibox.setChip(on ? null : 'visuals');
                setPopup(on ? null : 'visuals');
              }}
            >
              <span aria-hidden="true">
                {['wave', 'sparks', 'portal'].map((kind) => (
                  <Preview key={kind} kind={kind} files={files} still />
                ))}
              </span>
              Visuals
            </button>
            {to?.kind === 'auto' &&
              (specialists.length > 0 ? (
                <button
                  type="button"
                  className="recipient"
                  aria-label="Send to: Auto"
                  aria-expanded={popup === 'specialists'}
                  onClick={() => {
                    setSearch({ query: '', at: 0 });
                    setPopup(popup === 'specialists' ? null : 'specialists');
                    focusAnswer();
                  }}
                >
                  Auto
                </button>
              ) : (
                <span className="recipient">Auto</span>
              ))}
            {to && to.kind !== 'auto' && (
              <button
                type="button"
                className="recipient directed"
                aria-label={'Clear ' + to.label}
                title={to.label}
                disabled={drawing && !!screen}
                onClick={clearRecipient}
              >
                <span>{to.label}</span>
                <Icon name="close" />
              </button>
            )}
            {tag && (
              <button
                type="button"
                className="chat-tag"
                aria-label={'Clear ' + tag.label}
                title={tag.title}
                onClick={tag.clear}
              >
                <Icon name={tag.icon} />
                <span>{tag.label}</span>
                <Icon name="close" />
              </button>
            )}
            {matches.length > 0 && (
              <SpecialistMenu specialists={matches} at={search.at} choose={direct} />
            )}
            {popup === 'menu' && (
              <AddMenu
                point={
                  omni && !screen
                    ? () => {
                        setPopup(null);
                        setIssue('');
                        omnibox.point();
                      }
                    : undefined
                }
                gather={
                  omni && !screen && omnibox.gather
                    ? () => {
                        setPopup(null);
                        setIssue('');
                        omnibox.gather();
                      }
                    : undefined
                }
                suggest={
                  canSuggest
                    ? () => {
                        setPopup('ideas');
                        answer.current.focus({ preventScroll: true });
                      }
                    : undefined
                }
                attach={imageLimit ? () => chooser.current.click() : undefined}
              />
            )}
            {popup === 'ideas' && (
              <section className="starters chat-popover" aria-label="Suggestions">
                {ideas.map(([icon, label, idea]) => (
                  <button type="button" key={label} onClick={() => insertStarter(idea)}>
                    <Icon name={icon} />
                    {label}
                  </button>
                ))}
              </section>
            )}
            {model && (
              <span className="chat-model" title={model.id}>
                <b>{model.label}</b>
                {model.effort && <span>{model.effort}</span>}
              </span>
            )}
            <button type="button" className="chat-grip" aria-label="Move interview">
              <Icon name="grip" />
            </button>
            {popup === 'visuals' && <Visuals files={files} answer={answer} dismiss={setPopup} />}
          </div>
          <div className="tools">
            <Placement />
            <Action className="immerse" name="expand" label="Immersive mode (F8)" />
          </div>
        </div>
      </form>
      {aimed && (
        <PointCard
          target={aimed}
          send={sendAimed}
          setDraft={(draft) => setAimed({ ...aimed, draft })}
          close={() => setAimed(null)}
        />
      )}
      {design && card?.brief && (
        <Design
          card={card}
          close={() => setDesign(false)}
          change={(text) => update(asSketch(text), true)}
          undo={history.current.at(-1) ? undo : null}
          chat={live === false && !omni ? null : focusChat}
        />
      )}
    </>
  );
}

function Workspace({ player, composer, beforeOpen, freeze, localWorld, units }) {
  const [identity, setIdentity] = useState(null);
  useImperativeHandle(player, () => setIdentity, []);
  const [card, setCard] = useState(saved);
  const [expanded, setExpanded] = useState(false);
  const [busy, setBusy] = useState(false);
  const [drawing, setDrawing] = useState(false);
  const account = useRobloxAccount();
  const project = useLiveWork();
  const world = useStanding(project);
  const drafts = useRef(new Map());
  const todo = project.work?.hud?.todo;
  useEffect(() => {
    if (!todo) return;
    document
      .getElementById('planner')
      .dispatchEvent(new CustomEvent('banana-todo', { detail: todo }));
  }, [todo]);
  return (
    <>
      {project.chat && (
        <RobotChat
          key={project.chat.robot.job + '/' + project.chat.robot.task.id}
          selection={project.chat}
          drafts={drafts.current}
          project={project}
          close={() => {
            const role = project.chat.robot.role;
            flushSync(() => project.talk(null));
            const row = document.querySelector(`.team li[data-role="${role}"] > button`);
            const sign = document.querySelector(`.robot-sign[data-role="${role}"]`);
            (row?.checkVisibility() ? row : sign)?.focus();
          }}
        />
      )}
      <Standing
        world={world}
        project={project}
        composer={composer}
        player={identity || account.player}
      />
      <ProjectRail
        account={account}
        player={identity}
        brief={card?.brief}
        freeze={freeze}
        localWorld={localWorld}
        workflow={
          <Workflow
            project={project}
            units={units}
            drawing={drawing || busy}
            localWorld={localWorld}
            revise={(item) => composer.current.revise(item)}
            retry={(job, name) => composer.current.retry(job, name)}
            review={(job) => {
              project.talk(null);
              world.show(job);
            }}
          />
        }
        busy={busy}
        queued={todo?.length}
        design={() => composer.current.design()}
      />
      <Composer
        owner={account.player?.id ?? (account.available === false ? 'local' : null)}
        ref={composer}
        busy={busy}
        setBusy={setBusy}
        player={identity}
        beforeOpen={beforeOpen}
        card={card}
        setCard={setCard}
        expanded={expanded}
        setExpanded={setExpanded}
        project={project}
        drawing={drawing}
        setDrawing={setDrawing}
      />
    </>
  );
}

function mount(units, root, beforeOpen, freeze, localWorld) {
  const resume = location.hash.match(/^#interview=([a-f0-9]{32})$/);
  if (resume) history.replaceState(history.state, '', location.pathname + location.search);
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
        units={units}
      />,
    ),
  );
  if (resume) ref.current.resume(resume[1]);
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
    get targeting() {
      return ref.current.targeting;
    },
    get idle() {
      return ref.current.idle;
    },
    get directed() {
      return ref.current.directed;
    },
    undirect: () => ref.current.undirect(),
    selecting: (on) => ref.current.selecting(on),
    point: () => ref.current.point(),
    gather: () => ref.current.gather(),
    pick: (path, mark) => ref.current.pick(path, mark),
    place: (spot, mark, label) => ref.current.place(spot, mark, label),
    report: (message) => ref.current.report(message),
    draft: (text) => ref.current.draft(text),
  };
}

export function attach(api) {
  const units = mountUnits(api);
  const editor = start(api, (...args) => mount(units, ...args));
  return {
    ...editor,
    read(lines, host) {
      units.read([...lines, ...host]);
      return editor.read(lines, host);
    },
  };
}
