import {
  createRef,
  useEffect,
  useImperativeHandle,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from 'react';
import { flushSync } from 'react-dom';
import { createRoot } from 'react-dom/client';
import { paths, recipes, attach as start } from '../planner.js';
import { revise, sections } from './runtime/sections.js';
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
      new CustomEvent('banana-teleport', { detail: task.location, bubbles: true }),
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
            <b>{roles[task.role]}</b>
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
      {anchor && (
        <div className="worker-hover" style={anchor}>
          <fieldset aria-label={roles[task.role]}>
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

function Robot({ role = 'interviewer' }) {
  return (
    <span aria-hidden="true" className="robot" data-role={role}>
      <img src="./robots.png" alt="" draggable={false} />
    </span>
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

const introKey = 'banana.first-game.v1';

function FirstGame({ stage, brief, composer }) {
  const [hidden, setHidden] = useState(() => {
    try {
      return !!sessionStorage.getItem(introKey);
    } catch {
      return false;
    }
  });
  function dismiss() {
    setHidden(true);
    try {
      sessionStorage.setItem(introKey, 'closed');
    } catch {
      return;
    }
  }
  useEffect(() => {
    if (stage === 'build' && !hidden) dismiss();
  }, [stage, hidden]);

  if (hidden || stage === 'build') return null;
  const opening = stage === 'idea';
  const review = stage === 'brief';
  return (
    <section className="first-game" data-stage={stage} aria-label="First game">
      {opening && <img src="./first-game.png" alt="" draggable={false} />}
      <Action name="close" label="Dismiss tutorial" className="intro-dismiss" onClick={dismiss} />
      <div className="intro-body" key={stage}>
        <h2>
          {!opening && <Icon name={review ? 'check' : 'spark'} />}
          {opening ? 'Your first game' : review ? 'Your game' : 'Your game so far'}
        </h2>
        {!opening && brief && (
          <p dir="auto" key={brief}>
            {brief}
          </p>
        )}
        <button type="button" data-do="interview" onClick={() => composer.current?.offerIdeas()}>
          {opening ? 'Start in chat' : review ? 'Review in chat' : 'Continue in chat'}
          {!opening && <Icon name="right" />}
        </button>
        {opening && <Icon name="send" />}
      </div>
    </section>
  );
}

// The build controller owns live rows, job details, sound and placement.
function ProjectRail({ player, brief, children, freeze, localWorld }) {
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
          <img src="./banana.svg" alt="" draggable={false} />
          <strong>Banana</strong>
        </header>
        <div className="rail-scroll">
          {children}
          <section className="workflow" aria-label="Workflow">
            <Workers />
          </section>
          <section className="project">
            <button type="button" className="rail-link tickets">
              <Icon name="tickets" />
              To-do
            </button>
            <button
              type="button"
              className="rail-link"
              data-do="models"
              aria-controls="models"
              aria-expanded="false"
            >
              <Icon name="models" />
              Import 3D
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
            <Profile player={player} />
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
  Effects: { sparks: 'Sparks', portal: 'Portal', rain: 'Rain', fireflies: 'Fireflies' },
  Props: Object.fromEntries(Object.entries(recipes).map(([key, [name]]) => [key, name])),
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
  if (!play) return files.has(poster) ? <img src={poster} alt="" draggable={false} /> : null;
  return (
    <video
      ref={video}
      src={clip}
      poster={files.has(poster) ? poster : undefined}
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
      <path fill="#006aff" d="M2 24v-5q0-2 2-2l5-1h6l5 1q2 0 2 2v5" />
      <path fill="#0040c8" d="M6 19v5H4v-6zm12 0v5h2v-6z" />
      <rect x="5.5" y="3" width="13" height="14" rx="3" fill="#dde4ee" />
      <rect x="5.5" y="3" width="13" height="11.8" rx="3" fill="white" />
      <path
        d="M9.5 7v1.4m5-1.4v1.4M9.5 11q2.5 2.6 5 0"
        stroke="#121821"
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
  if (minutes < 1) return 'Just now';
  if (minutes < 60) return minutes + ' min ago';
  if (minutes < 1440) return Math.floor(minutes / 60) + ' hr ago';
  const days = Math.floor(minutes / 1440);
  return days + (days === 1 ? ' day ago' : ' days ago');
}

function CreatorMessage({ turn, player, now }) {
  const { message, sentAt, jobs } = turn;
  const target = jobs && [...new Set(jobs.map((job) => job.target).filter(Boolean))].join(', ');
  const date = new Date(sentAt);
  return (
    <article className="creator-message" aria-label={player?.name || 'Creator'}>
      <Avatar player={player}>
        <Portrait />
      </Avatar>
      <div>
        <p dir="auto">{message}</p>
        {target && (
          <span className="chat-target" title={target}>
            <Icon name="pin" />
            <span>
              At <bdi>{target}</bdi>
            </span>
          </span>
        )}
      </div>
      <time dateTime={date.toISOString()} title={date.toLocaleString()}>
        {elapsed(sentAt, now)}
      </time>
    </article>
  );
}

function Activity({ job }) {
  const working = !job || job.state === 'Building';
  return (
    <div className={job ? 'build-message' : 'pending-message'} data-state={job?.state}>
      <span className="chat-author">
        <Robot role={job ? 'models' : 'interviewer'} />
        {job && <Icon name={job.kind} />}
      </span>
      <p role="status">
        {job ? (
          <>
            {job.state === 'Ready' ? 'Ready to review' : job.state} <strong>{job.title}</strong>
          </>
        ) : (
          <>Game Interviewer is thinking</>
        )}
      </p>
      {working ? (
        <span className="chat-dots" aria-hidden="true" />
      ) : (
        <Icon
          name={job.state === 'Paused' ? 'pause' : job.state === 'Removed' ? 'close' : 'check'}
        />
      )}
    </div>
  );
}

function Conversation({ turns, current, outgoing, player, expanded, flip }) {
  const messages = useRef(null);
  const [now, setNow] = useState(Date.now);
  const [edges, setEdges] = useState({ start: true, end: true });
  const latest = useRef(true);
  const lastSent = outgoing?.sentAt ?? turns.at(-1)?.sentAt;
  function measure() {
    const el = messages.current;
    if (!el) return;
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
        aria-controls={expanded ? 'conversation' : undefined}
        aria-expanded={expanded}
        onClick={() => flip('history')}
      >
        <Icon name="right" />
      </button>
      {expanded && (
        <>
          {!(edges.start && edges.end) && (
            <div className="history-nav">
              <button
                type="button"
                aria-label="First message"
                disabled={edges.start}
                onClick={() => {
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
          <section
            id="conversation"
            ref={messages}
            aria-label="Conversation"
            tabIndex={edges.start && edges.end ? undefined : 0}
            className="chat-history chat-popover"
            data-start={edges.start}
            data-end={edges.end}
            onScroll={measure}
          >
            <div className="chat-messages">
              {turns.map((turn) => (
                <div key={turn.sentAt} className="chat-turn">
                  <CreatorMessage turn={turn} player={player} now={now} />
                  {turn.jobs?.map((job) => (
                    <Activity key={job.slot} job={job} />
                  ))}
                  {turn.response && turn.response !== current && (
                    <article className="reply-message" aria-label="Game Interviewer">
                      <span className="chat-author">
                        <Robot />
                      </span>
                      <div>
                        <p dir="auto">{turn.response.reply || turn.response.brief}</p>
                        {turn.response.description && <p dir="auto">{turn.response.description}</p>}
                      </div>
                    </article>
                  )}
                </div>
              ))}
              {outgoing && (
                <div className="chat-turn">
                  <CreatorMessage turn={outgoing} player={player} now={now} />
                  <Activity />
                </div>
              )}
            </div>
          </section>
        </>
      )}
    </div>
  );
}

function Decisions({ plan, select }) {
  return (
    <div className="decisions">
      {plan.rows.map((row) => (
        <button type="button" key={row.id} onClick={() => select(row)}>
          <strong>{row.label}</strong>
          <span dir="auto">{row.text}</span>
        </button>
      ))}
      {plan.progression && (
        <div>
          <strong>Progression</strong>
          <span>
            {plan.progression}{' '}
            {/ventas?$/.test(plan.progression) ? 'para la primera compra' : 'to first purchase'}
          </span>
        </div>
      )}
    </div>
  );
}

function Change({ label, before, after }) {
  return (
    <div>
      <strong>{label}</strong>
      <span>
        {before && <del dir="auto">{before}</del>}
        <ins dir="auto">{after || 'Unknown'}</ins>
      </span>
    </div>
  );
}

function Composer({ ref, beforeOpen, card, setCard, expanded, setExpanded, player }) {
  const files = useMedia();
  const input = useRef(null),
    answer = useRef(null),
    panel = useRef(null);
  const [reviewing, setReviewing] = useState(false);
  const [panelMode, setPopup] = useState(null);
  const [compact, setCompact] = useState(() => matchMedia('(max-width: 920px)').matches);
  useEffect(() => {
    const query = matchMedia('(max-width: 920px)');
    const resize = () => setCompact(query.matches);
    query.addEventListener('change', resize);
    return () => query.removeEventListener('change', resize);
  }, []);
  const popup = panelMode === 'activity' ? (compact ? null : 'history') : panelMode;
  const [resumed, setResumed] = useState(null);
  const [turns, setTurns] = useState([]);
  const [outgoing, setOutgoing] = useState(null);
  const showingActivity = outgoing && popup === 'history';
  const [hasInput, setHasInput] = useState(false);
  const [live, setLive] = useState(false),
    [editing, setEditing] = useState(false);
  const plan = useMemo(() => {
    if (card?.move !== 'sketch') return null;
    const result = sections(card.brief);
    return result.rows.length > 1 ? result : null;
  }, [card]);
  const [selection, setSelection] = useState(null);
  const proposal = selection?.proposal;
  const discard = useRef(null);
  const sendFailure = card ? 'Couldn’t send your answer.' : 'Couldn’t send your idea.';
  const resumeFailure = 'This interview is unavailable.';
  const [issue, setIssue] = useState(''),
    [busy, setBusy] = useState(false);
  const pending = useRef(null),
    history = useRef([]),
    draft = useRef('');
  const active = expanded || !card;
  const hidePrompt = active && !busy && (!!proposal || (!!plan && !live && !editing && !selection));
  const asking = card?.move === 'ask' && !editing && !busy;
  const status = busy ? 'Thinking…' : editing ? 'Edit idea' : 'Your game';
  const placeholder = selection
    ? 'Change ' + selection.label
    : editing
      ? 'Your idea'
      : asking
        ? 'Your answer'
        : card
          ? 'Change the idea'
          : 'Your game idea';
  const title = proposal
    ? 'Review changes'
    : selection
      ? selection.label
      : busy || editing
        ? status
        : card
          ? card.reply || status
          : 'What’s your game idea?';
  const description = asking && card.description;
  const details = active && asking && (description || card.example);
  function syncSend() {
    const field = active ? answer.current : input.current;
    setHasInput(Boolean(field?.value.trim()));
  }
  useLayoutEffect(syncSend, [active, busy, editing, card, selection]);
  useEffect(() => {
    if (!popup) return;
    function close(event) {
      if (event.type === 'keydown') {
        if (event.key !== 'Escape') return;
        (active ? answer : input).current.focus({ preventScroll: true });
      } else if (
        event.target.closest('.chat-popover,.visuals,.chat-stack,.chat-plus,.idea-picker') ||
        (popup === 'history' && event.target.closest('#planner .prompt, #planner .builds'))
      )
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
  function flip(panel) {
    setPopup(popup === panel ? null : panel);
  }
  function logTurn(turn) {
    setTurns((previous) => [...previous.slice(-39), turn]);
  }
  function build(id, command, job) {
    if (command) {
      logTurn({ ...command, id, jobs: [job] });
      if (!active) setPopup('activity');
      return;
    }
    setTurns((previous) =>
      previous.map((turn) => {
        if (turn.id !== id) return turn;
        const jobs = [...turn.jobs];
        jobs[job.slot - 1] = job;
        return { ...turn, jobs };
      }),
    );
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
      const target = proposal
        ? discard.current
        : hidePrompt
          ? panel.current.querySelector('.decisions button')
          : answer.current;
      target?.focus({ preventScroll: true });
      for (const text of panel.current.children) text.scrollTop = 0;
    }
  }, [active, card, editing, issue, busy, selection, hidePrompt, proposal]);

  function leave(nextFocus = input) {
    pending.current?.abort();
    pending.current = null;
    setBusy(false);
    setOutgoing(null);
    setPopup(null);
    setExpanded(false);
    setEditing(false);
    setSelection(null);
    setIssue('');
    if (card || !busy) {
      answer.current.value = '';
      setHasInput(false);
    } else if (outgoing) {
      answer.current.value = outgoing.draft;
    }
    draft.current = '';
    requestAnimationFrame(() => nextFocus.current?.focus({ preventScroll: true }));
  }

  function show(next) {
    setPopup(null);
    setExpanded(true);
    setCard(next);
    setEditing(false);
    setSelection(null);
    answer.current.value = '';
    const stored = remember(next);
    setIssue(stored ? '' : 'Storage unavailable. Changes last until reload.');
    return stored;
  }

  function update(next) {
    history.current.push(card);
    if (history.current.length > 20) history.current.shift();
    return show(next);
  }

  function saveLocalIdea(message, sentAt) {
    if (message.length > 2000) return setIssue('Your idea is limited to 2,000 characters.');
    logTurn({ message, sentAt });
    if (update(asSketch(message)) && !live && sections(message).rows.length < 2) leave();
  }

  function openLocalIdea() {
    if (plan && !answer.current.value.trim()) return;
    setEditing(true);
    answer.current.value ||= card?.brief || '';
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
        if (availability.live === false) return saveLocalIdea(data.message, sentAt);
        if (availability.live !== true) throw Error('Invalid interview status');
        setLive(true);
      }
      if (data.action === 'reply') {
        setOutgoing({ message: data.message, sentAt, draft: original });
        answer.current.value = '';
        setPopup('history');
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
        logTurn({ message, sentAt, response: reply });
        setLive(true);
        setResumed(reply);
        show(reply);
        setPopup('history');
      } else if (data.action === 'open') {
        setLive(response?.live === true);
        if (!response?.live) openLocalIdea();
      } else {
        if (!validCard(response)) throw Error('Invalid reply');
        if (response.move === 'stop') return leave();
        logTurn({ message: data.message, sentAt, response });
        update(response);
      }
    } catch (error) {
      if (pending.current !== current) return;
      answer.current.value = original;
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
        if (data.action !== 'resume') setPopup(null);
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
  function select(row) {
    draft.current = answer.current.value;
    answer.current.value = '';
    setIssue('');
    setSelection(row);
  }
  function finishChange(apply) {
    if (apply) {
      logTurn({ message: selection.label + ' - ' + proposal.text, sentAt: Date.now() });
      update(asSketch(proposal.brief));
    } else {
      setIssue('');
      setSelection(null);
    }
    answer.current.value = draft.current;
    draft.current = '';
  }
  function submit() {
    if (pending.current || proposal || hidePrompt) return;
    const message = answer.current.value.trim();
    if (!message) return answer.current.focus();
    if (!editing && /^(?:stop|cancel|par[aá]|detente|cancelar)[.!]?$/i.test(message))
      return selection ? finishChange(false) : leave();
    if (selection) {
      const result = revise(card.brief, selection.id, message);
      if (result.error) return setIssue(result.error);
      setIssue('');
      setSelection({
        ...selection,
        proposal: { ...result, progression: sections(result.brief).progression },
      });
      return;
    }
    if (editing) return saveLocalIdea(message, Date.now());
    if (/^(?:skip|pasar|saltar)[.!]?$/i.test(message)) return skip();
    const previous = card && { brief: card.brief, move: card.move, reply: card.reply };
    send({ action: 'reply', previous, message });
  }
  useImperativeHandle(ref, () => ({
    active,
    starting: !card,
    resume(token) {
      setExpanded(true);
      send({ action: 'resume', token });
    },
    review(plan) {
      if (plan && (!plan.job || compact)) setPopup(null);
      setReviewing(Boolean(plan && !plan.job));
    },
    build,
    submit,
    leave: () => (selection ? finishChange(false) : leave()),
    open,
    offerIdeas() {
      if (!card && !busy && !answer.current.value.trim()) setPopup('ideas');
    },
  }));
  function insertStarter(idea) {
    const field = answer.current;
    if (!field.value.trim() && !busy && !card) {
      field.value = idea;
      if (issue === sendFailure) setIssue('');
      syncSend();
    }
    setPopup(null);
    field.focus({ preventScroll: true });
  }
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
      <CameraBadge />
      <Conversation
        turns={turns}
        player={player}
        outgoing={outgoing}
        current={active && !editing && !busy ? card : null}
        expanded={popup === 'history'}
        flip={flip}
      />
      <output aria-live="polite" />
      <section className="idea-card" aria-label="Game idea" hidden={!active || !!showingActivity}>
        <div ref={panel} className="idea-copy" aria-live="polite">
          <h2 className="idea-heading" hidden={!card && !!issue}>
            <button type="button" aria-keyshortcuts="ArrowUp ArrowDown ArrowLeft ArrowRight Home">
              {title}
            </button>
          </h2>
          {details && (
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
          {proposal ? (
            <>
              <div className="decisions">
                <Change label={selection.label} before={selection.text} after={proposal.text} />
                {proposal.progression !== plan.progression && (
                  <Change
                    label="Progression"
                    before={plan.progression}
                    after={proposal.progression}
                  />
                )}
              </div>
              <div className="decision-actions">
                <button type="button" ref={discard} onClick={() => finishChange(false)}>
                  Discard
                </button>
                <button type="button" onClick={() => finishChange(true)}>
                  Apply changes
                </button>
              </div>
            </>
          ) : selection ? (
            <p className="idea-brief" dir="auto">
              {selection.text}
            </p>
          ) : plan && !editing && !busy ? (
            <Decisions plan={plan} select={select} />
          ) : (
            (!details || card === resumed) &&
            !editing &&
            !busy &&
            card?.brief && (
              <p className="idea-brief" dir="auto">
                {card.brief}
              </p>
            )
          )}
          {active && phase === 'brief' && !selection && !editing && !hasInput && (
            <button type="button" className="build-tools" onClick={() => leave(input)}>
              Open build tools <Icon name="right" />
            </button>
          )}
          {issue && (
            <p role="alert">
              <Icon name="alert" />
              {issue}
            </p>
          )}
        </div>
        <div className="idea-actions">
          {!selection && !busy && !editing && history.current.length > 0 && (
            <Action className="idea-undo" name="undo" label="Undo" onClick={undo} />
          )}
          {selection && !proposal && (
            <button type="button" onClick={() => finishChange(false)}>
              Cancel
            </button>
          )}
          {!selection &&
            card?.brief &&
            !busy &&
            (live || plan) &&
            (editing ? (
              <button type="button" className="idea-edit" onClick={edit}>
                Cancel
              </button>
            ) : (
              <Action className="idea-edit" name="edit" label="Edit idea" onClick={edit} />
            ))}
          {!selection && (card || busy) && !showingActivity && (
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
        <div className="prompt" hidden={hidePrompt}>
          <button type="button" className="emblem" aria-label="Move command bar">
            <Icon name="grip" />
          </button>
          <input
            ref={input}
            onInput={syncSend}
            hidden={active}
            aria-label="Build command"
            placeholder="Build command"
            maxLength={6000}
            autoComplete="off"
          />
          <textarea
            ref={answer}
            onInput={() => {
              if (popup === 'ideas') setPopup(null);
              if (selection || issue === sendFailure || issue === resumeFailure) setIssue('');
              syncSend();
            }}
            hidden={!active}
            rows={1}
            maxLength={editing || selection ? 2000 : 6000}
            readOnly={busy}
            placeholder={busy ? (showingActivity ? placeholder : '') : !card ? title : placeholder}
            aria-label={placeholder}
            onKeyDown={onKeyDown}
          />
          <button
            type="submit"
            className="go"
            hidden={!!showingActivity}
            disabled={!hasInput || busy || reviewing}
            aria-label={
              !active
                ? 'Review build plan'
                : selection
                  ? 'Review changes'
                  : editing
                    ? 'Save changes'
                    : asking
                      ? 'Send answer'
                      : 'Send idea'
            }
          >
            <Icon name={editing ? 'check' : 'send'} />
          </button>
          {showingActivity && (
            <Action name="close" className="idea-close" label="Cancel" onClick={() => leave()} />
          )}
        </div>
        <div className="chat-drag" hidden={!active || !!card || busy}>
          <button
            type="button"
            className="chat-plus"
            aria-label="Add"
            aria-expanded={popup === 'add'}
            onClick={() => flip('add')}
          >
            <Icon name={popup === 'add' ? 'close' : 'plus'} />
          </button>
          {popup === 'add' && (
            <section className="add-menu chat-popover" aria-label="Add">
              <button type="button" data-do="models" onClick={() => setPopup(null)}>
                <Icon name="models" />
                Import 3D
              </button>
              <button
                type="button"
                onClick={() => {
                  setPopup(null);
                  document.querySelector('#planner .tickets').click();
                }}
              >
                <Icon name="tickets" />
                To-do
              </button>
            </section>
          )}
          <button
            type="button"
            className="visuals"
            aria-expanded={popup === 'visuals'}
            onClick={() => flip('visuals')}
          >
            {files.has('visuals/wave.webp') && (
              <span aria-hidden="true">
                {['tree', 'portal', 'wave'].map((kind) => (
                  <Preview key={kind} kind={kind} files={files} still />
                ))}
              </span>
            )}
            Visuals
          </button>
          {!hasInput && (
            <button
              type="button"
              className="idea-picker"
              aria-expanded={popup === 'ideas'}
              onClick={() => {
                flip('ideas');
                answer.current.focus({ preventScroll: true });
              }}
            >
              <Icon name={popup === 'ideas' ? 'close' : 'spark'} /> Ideas
            </button>
          )}
          {popup === 'ideas' && (
            <section className="starters chat-popover" aria-label="Starter ideas">
              {starters.map(([icon, label, idea]) => (
                <button type="button" key={label} onClick={() => insertStarter(idea)}>
                  <Icon name={icon} />
                  {label}
                </button>
              ))}
            </section>
          )}
          <button type="button" className="chat-grip" aria-label="Move interview">
            <Icon name="grip" />
          </button>
          {popup === 'visuals' && <Visuals files={files} answer={answer} dismiss={setPopup} />}
        </div>
        <div className="sites" hidden>
          <span role="status" />
          <button type="button" data-do="clear">
            Clear
          </button>
        </div>
        <div className="tools">
          <Placement />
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
  const [identity, setIdentity] = useState(null);
  useImperativeHandle(player, () => setIdentity, []);
  const [card, setCard] = useState(saved);
  const [expanded, setExpanded] = useState(false);
  const stage = !card ? 'idea' : card.move !== 'sketch' ? 'define' : expanded ? 'brief' : 'build';
  return (
    <>
      <ProjectRail player={identity} brief={card?.brief} freeze={freeze} localWorld={localWorld}>
        <FirstGame stage={stage} brief={card?.brief} composer={composer} />
      </ProjectRail>
      <Composer
        ref={composer}
        player={identity}
        beforeOpen={beforeOpen}
        card={card}
        setCard={setCard}
        expanded={expanded}
        setExpanded={setExpanded}
      />
    </>
  );
}

function mount(root, beforeOpen, freeze, localWorld) {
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
      />,
    ),
  );
  if (resume) ref.current.resume(resume[1]);
  return {
    showPlayer: (identity) => player.current(identity),
    review: (plan) => ref.current.review(plan),
    build: (...args) => ref.current.build(...args),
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
