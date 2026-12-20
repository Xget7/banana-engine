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
        <b>Creator</b>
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
function ProjectRail({ player, brief, freeze, localWorld }) {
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
            <Profile ref={player} />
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
          {brief && (
            <button type="button" className="brief-link" data-do="interview">
              <Icon name="idea" />
              Game brief
            </button>
          )}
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

const visualGroups = {
  Animations: { wave: 'Wave', run: 'Run', jump: 'Jump', dance: 'Dance' },
  Effects: { sparks: 'Sparks', portal: 'Portal', rain: 'Rain', fireflies: 'Fireflies' },
  Props: Object.fromEntries(Object.entries(recipes).map(([key, [name]]) => [key, name])),
};
const visualNames = Object.assign({}, ...Object.values(visualGroups));

function Motion({ kind }) {
  const side = kind === 'run';
  return (
    <svg aria-hidden="true" viewBox="0 0 100 72" className={'motion-' + kind}>
      <path fill="#07132e" d="M0 0h100v72H0z" />
      <path fill="#0034c2" d="M0 49h100v23H0z" />
      <path
        stroke="#006aff"
        fill="none"
        d="M0 54h100M0 64h100M32 49 3 72m41-23-9 23m21-23 9 23m3-23 29 23"
      />
      <ellipse fill="#000c" cx="50" cy="62" rx="19" ry="3" />
      <g className="performer">
        <g className="limb arm-a">
          <rect x="34" y="28" width="7" height="19" rx="2" fill="#009dff" />
          <rect x="34" y="41" width="7" height="7" rx="2" fill="white" />
        </g>
        <g className="limb leg-a">
          <rect x="42" y="43" width="7" height="18" rx="2" fill="#009dff" />
          <rect x="41" y="57" width="9" height="5" rx="1.5" fill="white" />
        </g>
        <g className="limb leg-b">
          <rect x="51" y="43" width="7" height="18" rx="2" fill="#006aff" />
          <rect x="51" y="57" width="9" height="5" rx="1.5" fill="white" />
        </g>
        <rect x="42" y="27" width="16" height="18" rx="3" fill="white" />
        <path fill="#0055ff" d="M51 29h-5l-2 8h5l-1 6 8-10h-6z" />
        <rect x="41" y="11" width="18" height="15" rx="5" fill="#fff" />
        <g transform={side ? 'translate(4 0)' : undefined}>
          <rect x="43" y="15" width="14" height="8" rx="3" fill="#000d26" />
          <path stroke="cyan" strokeWidth="2" d="M47 17v4m6-4v4" />
        </g>
        <g className="limb arm-b">
          <rect x="59" y="28" width="7" height="19" rx="2" fill="#006aff" />
          <rect x="59" y="41" width="7" height="7" rx="2" fill="white" />
        </g>
      </g>
    </svg>
  );
}

function Effect({ kind }) {
  return (
    <svg viewBox="0 0 100 72" aria-hidden="true" className={'effect-' + kind}>
      <path fill="#02091b" d="M0 0h100v72H0z" />
      {kind === 'portal' ? (
        <>
          <ellipse cx="50" cy="65" rx="29" ry="3" fill="#8400ff" opacity=".6" />
          <circle cx="50" cy="35" r="21" fill="#260077" stroke="#7900ff" strokeWidth="8" />
          <g className="vortex" fill="none">
            <circle
              cx="50"
              cy="35"
              r="26"
              stroke="#e000ff"
              strokeWidth="3"
              strokeDasharray="35 9 5 5"
            />
            <circle cx="50" cy="35" r="21" stroke="white" strokeWidth="2" strokeDasharray="52 12" />
            <path stroke="#008cff" strokeWidth="5" d="M50 35c-5-13 18-7 10 4s-29 4-26-9" />
          </g>
        </>
      ) : (
        Array.from({ length: 16 }, (_, i) => {
          const x = 6 + ((i * 37) % 88);
          const y = 8 + ((i * 13) % 56);
          const delay = { animationDelay: -(i * 0.23) + 's' };
          if (kind === 'sparks')
            return (
              <g key={i} transform={'rotate(' + i * 22.5 + ' 50 36)'}>
                <path
                  className="spark"
                  style={delay}
                  d={i % 2 ? 'M50 17v10' : 'M50 6v12'}
                  stroke={i % 2 ? '#ff5400' : '#ffda00'}
                  strokeWidth="3"
                  strokeLinecap="round"
                />
              </g>
            );
          if (kind === 'rain')
            return (
              <path
                key={i}
                className="raindrop"
                style={delay}
                d={'M' + x + ' ' + y + 'l-3 10'}
                stroke={i % 2 ? '#00dfff' : '#006aff'}
                strokeWidth="2"
              />
            );
          return (
            <g key={i} className="firefly" style={delay}>
              <circle cx={x} cy={y} r="6" fill="#0f03" />
              <circle cx={x} cy={y} r="2" fill="#c8ff00" />
            </g>
          );
        })
      )}
    </svg>
  );
}

function Miniature({ kind }) {
  if (Object.hasOwn(visualGroups.Animations, kind)) return <Motion kind={kind} />;
  if (Object.hasOwn(visualGroups.Effects, kind)) return <Effect kind={kind} />;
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
          <Miniature kind={kind} />
          {visualNames[kind]}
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
  const [popup, setPopup] = useState(null);
  const [turns, setTurns] = useState([]);
  const [hasInput, setHasInput] = useState(false);
  const messages = useRef(null);
  const [live, setLive] = useState(false),
    [editing, setEditing] = useState(false);
  const [issue, setIssue] = useState(''),
    [busy, setBusy] = useState(false);
  const pending = useRef(null),
    history = useRef([]),
    draft = useRef('');
  const active = expanded || !card;
  const asking = card?.move === 'ask' && !editing && !busy;
  const status = busy ? 'Thinking…' : editing ? 'Edit brief' : 'Game brief';
  const placeholder = editing
    ? 'Game brief'
    : asking
      ? 'Your answer'
      : card
        ? 'Change the idea'
        : 'Your game idea';
  const title = busy || editing ? status : card ? card.reply || status : 'What’s your game idea?';
  const description = asking && card.description;
  function syncSend() {
    const field = active ? answer.current : input.current;
    setHasInput(Boolean(field?.value.trim()));
  }
  useLayoutEffect(syncSend, [active, busy, editing, card]);
  useLayoutEffect(() => {
    if (messages.current) messages.current.scrollTop = messages.current.scrollHeight;
  }, [turns, popup]);
  useEffect(() => {
    if (!popup) return;
    function close(event) {
      if (event.type === 'keydown') {
        if (event.key !== 'Escape') return;
        (active ? answer : input).current.focus({ preventScroll: true });
      } else if (event.target.closest('.chat-popover,.visuals,.lift,.chat-plus')) return;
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
    setPopup((current) => (current === panel ? null : panel));
  }
  function logTurn(message, response) {
    setTurns((previous) => [
      ...previous.slice(-39),
      { message, reply: response?.reply || response?.brief, description: response?.description },
    ]);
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
    setPopup(null);
    setExpanded(false);
    setEditing(false);
    setIssue('');
    if (card || !busy) {
      answer.current.value = '';
      setHasInput(false);
    }
    draft.current = '';
    requestAnimationFrame(() => toggle.current?.focus({ preventScroll: true }));
  }

  function show(next) {
    setPopup(null);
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
    setPopup(null);
    setIssue('');
    try {
      const signal = AbortSignal.any([current.signal, AbortSignal.timeout(35000)]);
      if (data.action === 'reply' && !card && !live) {
        const availability = await request({ action: 'open' }, signal);
        if (pending.current !== current) return;
        if (availability.live === false) {
          if (data.message.length > 2000)
            return setIssue('The brief is limited to 2,000 characters.');
          logTurn(data.message);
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
        logTurn(data.message, response);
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
      logTurn(message);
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
      <button type="button" className="chat-avatar" aria-label="Free camera" aria-pressed={false}>
        <img src="./free-camera.png" draggable={false} alt="" />
      </button>
      <button
        className="lift"
        type="button"
        aria-label="Conversation"
        disabled={!turns.length}
        aria-expanded={popup === 'history'}
        onClick={() => flip('history')}
      >
        <Icon name="right" />
      </button>
      {popup === 'history' && (
        <section ref={messages} aria-label="Conversation" className="chat-history chat-popover">
          {turns.map(({ message, reply, description }, i) => (
            <div key={i}>
              <p className="creator-message">{message}</p>
              {reply && (
                <div className="reply-message">
                  <Robot />
                  <div>
                    <p>{reply}</p>
                    {description && <p>{description}</p>}
                  </div>
                </div>
              )}
            </div>
          ))}
        </section>
      )}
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
            aria-label="Build command"
            placeholder="Build command"
            maxLength={6000}
            autoComplete="off"
          />
          <textarea
            ref={answer}
            onInput={syncSend}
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
            disabled={!hasInput || busy}
            aria-label={!active ? 'Build' : editing ? 'Save brief' : 'Send idea'}
          >
            <Icon name={editing ? 'check' : 'send'} />
          </button>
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
            <span aria-hidden="true">
              <Miniature kind="tree" />
              <Miniature kind="portal" />
              <Miniature kind="wave" />
            </span>
            Visuals
          </button>
          <button type="button" className="chat-grip" aria-label="Move interview">
            <Icon name="grip" />
          </button>
          {popup === 'visuals' && <Visuals answer={answer} dismiss={setPopup} />}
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
  const [brief, record] = useState(() => saved()?.brief);
  return (
    <>
      <ProjectRail player={player} brief={brief} freeze={freeze} localWorld={localWorld} />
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
