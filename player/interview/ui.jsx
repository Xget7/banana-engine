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
import { aimAtObjects, moving, prompt, targetName } from './runtime/omnibox.js';
import { revise, sections } from './runtime/sections.js';
import { approve, draw, hud, live, mountUnits, roles, undo, workflow } from './runtime/workflow.js';
import { asSketch, remember, request, saved, signIn, takeDraft, validCard } from './runtime.js';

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

const glyphs = {
  designer: 'spark',
  planner: 'tickets',
  ui: 'layers',
  map: 'map',
  sfx: 'sfx',
  animation: 'animation',
  testing: 'play',
};
function Robot({ role = 'interviewer' }) {
  if (glyphs[role])
    return (
      <span aria-hidden="true" className="robot robot-glyph" data-role={role}>
        <Icon name={glyphs[role]} />
      </span>
    );
  return (
    <span aria-hidden="true" className="robot" data-role={role}>
      <img src="./robots.png" alt="" draggable={false} />
    </span>
  );
}

const robotStates = {
  ready: 'Ready',
  working: 'Working',
  waiting: 'Waiting',
  stub: 'Not ready',
};
function Team({ robots, open }) {
  const shown = robots.filter((robot) => robot.role !== 'interviewer' && (open || moving(robot)));
  if (!shown.length) return null;
  return (
    <ul className="team" aria-label="Robots">
      {shown.map(({ role, label, status, activeTaskGoal }) => (
        <li key={role} data-role={role} data-state={status}>
          <Robot role={role} />
          <span>
            <b>{label}</b>
            <span data-state={status}>{robotStates[status]}</span>
            {activeTaskGoal && (
              <span className="team-goal" title={activeTaskGoal} dir="auto">
                {activeTaskGoal}
              </span>
            )}
          </span>
        </li>
      ))}
    </ul>
  );
}

function Workers({ activity, robots }) {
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
          Robots{' '}
          <span>
            {robots
              ? robots.filter(({ status }) => status !== 'stub').length
              : 1 + jobs.reduce((sum, job) => sum + job.tasks.length, 0)}
          </span>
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
      {robots && <Team robots={robots} open={open} />}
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

function stage({ build, jobs }) {
  const job = jobs.find(({ state }) => state === 'running' || state === 'ready');
  if (job) {
    const done = job.tasks.filter(({ state }) => state === 'verified').length;
    if (done === job.tasks.length) return 'Checking';
    const retry = job.tasks.some(({ state, attempt }) => state === 'running' && attempt > 1);
    return (retry ? 'Repairing ' : 'Building ') + done + '/' + job.tasks.length;
  }
  if (build === 'active') return 'Planning';
  return jobs.some(({ state }) => state === 'blocked') ? 'Blocked' : '';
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
  clarify: ({ questions }) => questions.join('\n'),
  failed: ({ reason }) => reason,
  cancelled: () => 'Cancelled',
};
function LiveWork({ work, refresh, accept, discard, revert, activity, units, revise, drawing }) {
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
  const status = activity && stage(activity);
  return (
    <div className="live-work">
      {status && <p role="status">{status}</p>}
      {notice && <p role="alert">{notice}</p>}
      {(proposal?.state === 'pending' || stalled) && (
        <LiveItem
          label={(stalled && work.problem) || 'Game build'}
          state={stalled ? 'failed' : 'ready'}
        >
          {!stalled && (
            <button type="button" disabled={busy} onClick={() => decide(false)}>
              Decline
            </button>
          )}
          <button type="button" className="save-goal" disabled={busy} onClick={() => decide(true)}>
            {stalled ? 'Retry' : 'Build'}
          </button>
        </LiveItem>
      )}
      {work.reviews.map((item) => (
        <LiveItem key={item.job} label={item.label} state="review">
          <button type="button" disabled={busy} onClick={() => act(() => discard(item.job))}>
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
      {work.units.toReversed().map((unit) => (
        <LiveItem key={unit.id} label={unit.label} state={mounted.get(unit.id) || 'adding'}>
          {mounted.get(unit.id) === 'failed' && (
            <button type="button" onClick={() => units.retry(unit.id)}>
              Retry
            </button>
          )}
          {unit.path && (
            <button type="button" disabled={busy || drawing} onClick={() => revise(unit)}>
              Revise
            </button>
          )}
          {work.undo === unit.job && (
            <button type="button" disabled={busy} onClick={() => act(revert)}>
              Undo
            </button>
          )}
        </LiveItem>
      ))}
    </div>
  );
}

function useLiveWork() {
  const [work, setWork] = useState(null);
  const [activity, setActivity] = useState(null);
  const [decided, setDecided] = useState({});
  const newest = useRef(null);
  const latest = useRef(0);
  async function refresh() {
    const asked = ++latest.current;
    const current = await live().catch(() => null);
    if (current && asked === latest.current) {
      newest.current = current;
      setWork(current);
    }
    return current;
  }
  const decide = (job, state) => setDecided((previous) => ({ ...previous, [job]: state }));
  async function accept(item) {
    await approve(item);
    decide(item.job, 'Accepted');
  }
  async function discard(job) {
    if (!(await workflow({ action: 'cancel', job }))) throw Error('Workflow unavailable');
    decide(job, 'Removed');
  }
  async function revert() {
    const { undo: job, revision } = newest.current;
    await undo(revision);
    decide(job, 'Removed');
  }
  useEffect(() => {
    if (!CONTROL_CONNECTED) return;
    let close;
    let left = false;
    refresh().then((available) => {
      if (!available || left) return;
      close = hud((state) => {
        setActivity(state);
        refresh();
      });
    });
    return () => {
      left = true;
      close?.();
    };
  }, []);
  return {
    work,
    activity,
    refresh,
    current: () => newest.current,
    decided,
    decide,
    accept,
    discard,
    revert,
  };
}

function Workflow({ project, units, revise, drawing }) {
  return (
    <section className="workflow" aria-label="Workflow">
      <Workers activity={project.activity} robots={project.work?.hud?.robots} />
      {project.work && <LiveWork {...project} units={units} revise={revise} drawing={drawing} />}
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
      setAccount((now) => ({ ...now, busy: false, problem: 'Sign-out failed' }));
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

const introKey = 'banana.first-game.v1';

function FirstGame({ composer }) {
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
  if (hidden) return null;
  return (
    <section className="first-game" data-stage="idea" aria-label="New project">
      <img src="./first-game.png" alt="" draggable={false} />
      <Action name="close" label="Dismiss tutorial" className="intro-dismiss" onClick={dismiss} />
      <div className="intro-body">
        <h2>New project</h2>
        <button type="button" data-do="interview" onClick={() => composer.current?.offerIdeas()}>
          Start in chat
        </button>
        <Icon name="send" />
      </div>
    </section>
  );
}

// The build controller owns live rows, job details, sound and placement.
function ProjectRail({
  player,
  brief,
  children,
  freeze,
  localWorld,
  workflow,
  design,
  busy,
  queued,
}) {
  const account = useRobloxAccount();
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
          {account.problem && <p role="alert">{account.problem}</p>}
          <div className="profile-row">
            <Profile player={player || account.player} />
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
  if (minutes < 1) return 'Just now';
  if (minutes < 60) return minutes + ' min ago';
  if (minutes < 1440) return Math.floor(minutes / 60) + ' hr ago';
  const days = Math.floor(minutes / 1440);
  return days + (days === 1 ? ' day ago' : ' days ago');
}

function CreatorMessage({ turn, player, now }) {
  const { message, sentAt, jobs } = turn;
  const target =
    turn.target || (jobs && [...new Set(jobs.map((job) => job.target).filter(Boolean))].join(', '));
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

function Activity({ job, robots = [] }) {
  const working = !job || job.state === 'Building';
  const names = robots.map(({ label }) => label).join(', ');
  return (
    <div className={job ? 'build-message' : 'pending-message'} data-state={job?.state}>
      <span className="chat-author">
        <Robot role={job ? job.role || 'models' : robots[0]?.role} />
        {job?.kind && <Icon name={job.kind} />}
      </span>
      <p role="status">
        {job ? (
          <>
            {job.state === 'Ready' ? 'Ready to review' : job.state} <strong>{job.title}</strong>
          </>
        ) : (
          <>{names ? names + ' working' : 'Game Interviewer is thinking'}</>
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

function Outcome({ state, role, icon, children }) {
  return (
    <div className="build-message" data-state={state}>
      <span className="chat-author">
        <Robot role={role} />
      </span>
      <p role="status">{children}</p>
      <Icon name={icon} />
    </div>
  );
}

function Conversation({
  turns,
  current,
  outgoing,
  player,
  expanded,
  flip,
  decided,
  question,
  robots,
}) {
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
                <div key={turn.id ?? turn.sentAt} className="chat-turn">
                  <CreatorMessage turn={turn} player={player} now={now} />
                  {turn.jobs?.map((job) => (
                    <Activity
                      key={job.slot}
                      job={{ ...job, state: decided[job.id] ?? job.state }}
                    />
                  ))}
                  {turn.pending && <Activity robots={robots} />}
                  {turn.queued?.map(({ role, label, goal }) => (
                    <Outcome key={role + goal} state="Queued" role={role} icon="tickets">
                      Queued <strong>{label}</strong>
                    </Outcome>
                  ))}
                  {turn.note && (
                    <Outcome
                      state={turn.failed ? 'Failed' : 'Settled'}
                      icon={turn.failed ? 'alert' : 'check'}
                    >
                      {turn.note}
                    </Outcome>
                  )}
                  {turn.response?.reply &&
                    turn.response !== current &&
                    !(question && turn.question === question) && (
                      <article className="reply-message" aria-label="Game Interviewer">
                        <span className="chat-author">
                          <Robot />
                        </span>
                        <div>
                          <p dir="auto">{turn.response.reply}</p>
                          {turn.response.description && (
                            <p dir="auto">{turn.response.description}</p>
                          )}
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

function Design({ card, close, change, undo, chat, build }) {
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
      node.dispatchEvent(new CustomEvent('banana-task-draft', { bubbles: true, detail: row.text })),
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
          {build && (
            <button type="button" className="build-tools" onClick={() => done(build)}>
              Open build tools
            </button>
          )}
        </div>
      )}
    </dialog>
  );
}

const pollMs = 2000;
function useOmnibox({ project, log, patch, restore, setIssue, showBrief }) {
  const [chip, setChip] = useState(null);
  const [picked, setPicked] = useState(null);
  const [asking, setAsking] = useState(0);
  const [queued, setQueued] = useState([]);
  const [latest, setLatest] = useState(null);
  const latestTurn = useRef(null);
  const [seen, setSeen] = useState(undefined);
  const { work, decided } = project;
  const hud = work?.hud;
  const working = asking > 0 || !!hud?.robots.some(moving);

  useEffect(() => {
    if (!hud || !working) return;
    let open = true;
    let timer;
    async function poll() {
      if (!document.hidden) await project.refresh();
      if (open) timer = setTimeout(poll, pollMs);
    }
    timer = setTimeout(poll, pollMs);
    return () => {
      open = false;
      clearTimeout(timer);
    };
  }, [!!hud, working]);

  function clear() {
    setChip(null);
    setPicked(null);
    aimAtObjects(false);
  }

  function dismiss() {
    setQueued([]);
    setLatest(null);
    setSeen(project.current()?.undo);
  }

  function settle(kind, before, after) {
    if (kind === 'undone' && before.undo) project.decide(before.undo, 'Removed');
    if (kind !== 'reject' || !after) return;
    for (const { job } of before.reviews)
      if (!after.reviews.some((item) => item.job === job)) project.decide(job, 'Removed');
  }

  async function send({ id = crypto.randomUUID(), message, target, using = null, typed }) {
    const turn = crypto.randomUUID();
    const before = project.current();
    latestTurn.current = turn;
    log({
      id: turn,
      message,
      sentAt: Date.now(),
      target: target?.label === message ? undefined : target?.label,
      pending: true,
    });
    clear();
    dismiss();
    setIssue('');
    setAsking((count) => count + 1);
    let result;
    try {
      result = await prompt({ id, message, chip: using, target: target?.path });
      settle(result.kind, before, await project.refresh());
      if (result.kind === 'point') aimAtObjects(true);
    } catch (error) {
      if (error.message === 'signed out') {
        restore(message, true);
        return;
      }
      const gone = target && error.message === 'Out of date';
      result = { failure: gone ? 'This object changed' : error.message, gone };
      await project.refresh();
    }
    setAsking((count) => count - 1);
    const { build, failure, gone, brief } = result;
    patch(turn, {
      pending: false,
      question: result.question,
      queued: result.queued,
      note: failure ?? result.note,
      failed: !!failure,
      ...(result.reply && { response: { reply: result.reply } }),
      ...(build && {
        jobs: [{ slot: 1, id: build.job, role: build.role, title: message, state: 'Ready' }],
      }),
    });
    if (brief) showBrief(brief);
    if (latestTurn.current !== turn) return;
    if (build) setLatest(build.job);
    if (result.queued) setQueued(result.queued);
    if (!failure) return;
    setIssue(failure);
    if (typed && restore(message)) {
      setChip(using);
      if (!gone) setPicked(target ?? null);
    }
  }

  const free = !chip && !picked;
  const pending = free ? hud?.omnibox.pendingClarification : undefined;
  const question = pending && {
    ...pending,
    candidates: pending.candidates?.map(({ path }) => ({ path, label: targetName(path) })),
  };
  const reviews = work?.reviews ?? [];
  const review =
    free && !question ? (reviews.find(({ job }) => job === latest) ?? reviews.at(-1)) : undefined;
  const accepted =
    free && !question && !review && work?.undo !== seen && decided[work?.undo] === 'Accepted'
      ? work.undo
      : undefined;

  function answer(path) {
    const label = targetName(path);
    return send({ id: question.id, message: label, target: { path, label } });
  }
  function pick(path) {
    if (!question?.candidates) return setPicked({ path, label: targetName(path) });
    if (question.candidates.some((item) => item.path === path)) return answer(path);
    setIssue('Not one of these');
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
    queued,
    question,
    review,
    accepted,
    clear,
    dismiss,
    answer,
    pick,
    stop,
    submit: (message) => send({ message, target: picked, using: chip, typed: true }),
    choose: (message) => send({ message }),
  };
}

function Composer({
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
  const [review, setReview] = useState(null);
  const [panelMode, setPopup] = useState(null);
  const [compact, setCompact] = useState(() => matchMedia('(max-width: 920px)').matches);
  useEffect(() => {
    const query = matchMedia('(max-width: 920px)');
    const resize = () => setCompact(query.matches);
    query.addEventListener('change', resize);
    return () => query.removeEventListener('change', resize);
  }, []);
  const popup = panelMode === 'activity' ? (compact ? null : 'history') : panelMode;
  const [design, setDesign] = useState(false);
  const [turns, setTurns] = useState([]);
  const [outgoing, setOutgoing] = useState(null);
  const showingActivity = outgoing && popup === 'history';
  const [hasInput, setHasInput] = useState(false);
  const [live, setLive] = useState(null);
  const sendFailure = card ? 'Couldn’t send your answer.' : 'Couldn’t send your idea.';
  const resumeFailure = 'This interview is unavailable.';
  const [issue, setIssue] = useState('');
  const [screen, setScreen] = useState(null);
  const [aiming, setAiming] = useState(false);
  const omni = !!project.work?.hud && !busy && card?.move !== 'ask';
  const [settling, setSettling] = useState(false);
  const omnibox = useOmnibox({
    project,
    log: logTurn,
    patch(id, change) {
      setTurns((previous) =>
        previous.map((turn) => (turn.id === id ? { ...turn, ...change } : turn)),
      );
    },
    restore(message, leaving) {
      if (leaving) return signIn(message);
      if (answer.current.value.trim()) return false;
      answer.current.value = message;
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
  const { question, review: waiting, accepted, queued } = omni && !screen ? omnibox : {};
  const pending = useRef(null),
    history = useRef([]);
  const active = omni || expanded || !card;
  const asking = card?.move === 'ask' && !busy;
  const settled = card?.move === 'sketch';
  const placeholder = screen
    ? screen.path
      ? 'What should change?'
      : 'HUD, shop or menu'
    : omni
      ? question
        ? 'Your answer'
        : omnibox.picked
          ? 'What should change?'
          : omnibox.chip === 'game-ui'
            ? 'HUD, shop or menu'
            : omnibox.hud.omnibox.placeholder
      : asking
        ? 'Your answer'
        : card
          ? 'Ask the Interviewer'
          : 'Game idea';
  const added = accepted && project.work.units.find(({ job }) => job === accepted);
  const feedback =
    (question && (question.question ?? 'Which one?')) ||
    waiting?.label ||
    (accepted && (added?.label ?? 'Added')) ||
    queued?.[0]?.goal;
  const title = omni
    ? feedback || ''
    : busy
      ? 'Thinking…'
      : card
        ? card.reply
        : 'What are we making?';
  const description = asking && card.description;
  const stopping = omni && omnibox.working && !hasInput;
  const details = active && asking && (description || card.example);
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
      } else if (
        event.target.closest('.chat-popover,.visuals,.chat-stack,.idea-picker') ||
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
      : omni && (question || waiting)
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
  }, [active, card, issue, busy, design]);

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
    omnibox.dismiss();
    setScreen(null);
    setIssue('');
    setPopup(null);
  }
  async function settle(run) {
    setSettling(true);
    setIssue('');
    try {
      await run();
    } catch (error) {
      if (error.message === 'signed out') return signIn(answer.current.value);
      setIssue(error.message);
    }
    await project.refresh();
    setSettling(false);
    focusAnswer();
  }
  function reply(send) {
    setPopup('history');
    send();
    focusAnswer();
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
    const title = screen.label || 'Game UI';
    const job = { slot: 1, kind: 'layers', title, state: 'Building' };
    build(id, { message, sentAt: Date.now() }, job);
    answer.current.value = '';
    syncSend();
    setIssue('');
    setDrawing(true);
    setPopup('history');
    let failure;
    try {
      const base = screen.path && { job: screen.job, path: screen.path };
      const result = await draw(id, message, base || undefined);
      if (result.kind !== 'preview') failure = failures[result.kind](result);
    } catch (error) {
      if (error.message === 'signed out') return signIn(message);
      failure = error.message;
    }
    build(id, null, { ...job, state: failure ? 'Removed' : 'Ready' });
    if (failure) {
      if (!answer.current.value.trim()) answer.current.value = message;
      setIssue(failure);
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
          if (update(asSketch(data.message))) leave();
          return;
        }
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
  function submit() {
    if (pending.current || design || (drawing && (screen || !omni))) return;
    const message = answer.current.value.trim();
    if (!message) return answer.current.focus();
    if (screen) return drawScreen(message);
    if (omni) {
      answer.current.value = '';
      syncSend();
      setPopup('history');
      return omnibox.submit(message);
    }
    if (/^(?:stop|cancel|par[aá]|detente|cancelar)[.!]?$/i.test(message)) return leave();
    if (/^(?:skip|pasar|saltar)[.!]?$/i.test(message)) return skip();
    const previous = card && { brief: card.brief, move: card.move, reply: card.reply };
    send({ action: 'reply', previous, message });
  }
  useImperativeHandle(ref, () => ({
    active,
    starting: !card,
    targeting: omni,
    idle: omni && !omnibox.chip && !omnibox.picked && !screen && !issue && !feedback,
    selecting(on) {
      setAiming(on);
      if (on) setPopup(null);
    },
    pick(path) {
      setIssue('');
      const answered = omnibox.pick(path);
      if (answered) setPopup('history');
      focusAnswer();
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
    review(plan) {
      if (plan && (!plan.job || compact)) setPopup(null);
      setReview(plan ? (plan.job ? 'result' : 'plan') : null);
    },
    build,
    revise(item) {
      const toggle = document.querySelector('#planner [data-do=toggle]');
      if (compact && toggle.ariaExpanded === 'true') toggle.click();
      if (!omni || item.approval) return target(item);
      clearTarget();
      omnibox.setChip('game-ui');
      omnibox.setPicked({ path: item.path, label: item.label });
      focusAnswer();
    },
    submit,
    leave,
    design() {
      if (!pending.current && card?.brief) {
        setPopup(null);
        setDesign(true);
      }
    },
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
  function focusBuild() {
    const toggle = document.querySelector('#planner [data-do=toggle]');
    if (compact && toggle.ariaExpanded === 'true') toggle.click();
    leave();
  }
  function onKeyDown(event) {
    if (event.key === 'Enter' && !event.shiftKey && !event.nativeEvent.isComposing) {
      event.preventDefault();
      event.currentTarget.form.requestSubmit();
    }
  }

  return (
    <>
      <form
        data-slot="prompt-composer-surface"
        data-worker-card={review}
        data-interview={phase}
        aria-label={active ? 'Game interview' : 'Build'}
        className={active ? 'interviewing' : ''}
      >
        <CameraBadge />
        <Conversation
          turns={turns}
          player={player}
          outgoing={outgoing}
          current={active && !busy ? card : null}
          expanded={popup === 'history'}
          flip={flip}
          decided={project.decided}
          question={question?.id}
          robots={omnibox.hud?.robots.filter(({ status }) => status === 'working')}
        />
        <output aria-live="polite" />
        <section
          className="idea-card"
          aria-label="Game idea"
          hidden={
            !active ||
            !!showingActivity ||
            (omni ? !feedback && !issue : (!card || settled || screen) && !busy && !issue)
          }
        >
          <div ref={panel} className="idea-copy" aria-live="polite">
            <h2 className="idea-heading" hidden={!title || (!omni && (!card || screen) && !!issue)}>
              <button type="button" aria-keyshortcuts="ArrowUp ArrowDown ArrowLeft ArrowRight Home">
                {title}
              </button>
            </h2>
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
            {issue && (
              <p role="alert">
                <Icon name="alert" />
                {issue}
              </p>
            )}
            {queued?.length > 0 && (
              <ul className="idea-queue" aria-label="Queued">
                {queued.map(({ role, label, goal }) => (
                  <li key={role + goal} title={goal}>
                    <Robot role={role} />
                    Queued {label}
                  </li>
                ))}
              </ul>
            )}
            {question && (
              <div className="idea-choices">
                {question.candidates?.map(({ path, label }) => (
                  <button
                    type="button"
                    key={path}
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
                    onClick={() => reply(() => omnibox.choose(option))}
                  >
                    {option}
                  </button>
                ))}
              </div>
            )}
            {waiting && (
              <div className="idea-choices">
                <button
                  type="button"
                  disabled={settling}
                  onClick={() => settle(() => project.discard(waiting.job))}
                >
                  Discard
                </button>
                <button
                  type="button"
                  className="save-goal"
                  disabled={settling}
                  onClick={() => settle(() => project.accept(waiting))}
                >
                  Approve
                </button>
              </div>
            )}
            {accepted && (
              <div className="idea-choices">
                <button type="button" disabled={settling} onClick={() => settle(project.revert)}>
                  Undo
                </button>
              </div>
            )}
          </div>
          <div className="idea-actions">
            {!omni && !settled && !busy && !screen && history.current.length > 0 && (
              <Action className="idea-undo" name="undo" label="Undo" onClick={undo} />
            )}
            {omni && !question && !waiting && (
              <Action name="close" className="idea-close" label="Close" onClick={clearTarget} />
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
              aria-label="Build command"
              placeholder="Build command"
              maxLength={6000}
              autoComplete="off"
            />
            <textarea
              ref={answer}
              onInput={() => {
                if (popup === 'ideas') setPopup(null);
                if (omni || screen || issue === sendFailure || issue === resumeFailure)
                  setIssue('');
                syncSend();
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
            />
            <button
              type="submit"
              className="go"
              hidden={!!showingActivity || stopping}
              disabled={!hasInput || busy || (drawing && (!!screen || !omni)) || review === 'plan'}
              aria-label={
                !active ? 'Review build plan' : omni ? 'Send' : card ? 'Send answer' : 'Send idea'
              }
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
          <div className="chat-drag" hidden={!active}>
            {!card && !screen && !busy && !hasInput && (
              <button
                type="button"
                className="idea-picker"
                aria-label="Starter ideas"
                aria-expanded={popup === 'ideas'}
                onClick={() => {
                  flip('ideas');
                  answer.current.focus({ preventScroll: true });
                }}
              >
                <Icon name={popup === 'ideas' ? 'close' : 'plus'} />
              </button>
            )}
            <button
              type="button"
              className="visuals"
              disabled={busy}
              aria-pressed={omni ? omnibox.chip === 'visuals' : undefined}
              aria-expanded={popup === 'visuals'}
              onClick={() => {
                if (!omni) return flip('visuals');
                const on = omnibox.chip === 'visuals';
                setScreen(null);
                omnibox.setChip(on ? null : 'visuals');
                setPopup(on ? null : 'visuals');
              }}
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
            {project.work && (
              <button
                type="button"
                className="game-ui"
                disabled={busy || drawing}
                aria-pressed={!!screen || (omni && omnibox.chip === 'game-ui')}
                onClick={() => {
                  if (!omni || screen) return target(screen ? null : {});
                  setPopup(null);
                  omnibox.setChip(omnibox.chip === 'game-ui' ? null : 'game-ui');
                  focusAnswer();
                }}
              >
                <Icon name="layers" />
                <span>{screen?.path ? 'Revise ' + screen.label : 'Game UI'}</span>
                {(screen || (omni && omnibox.chip === 'game-ui')) && <Icon name="close" />}
              </button>
            )}
            {omni && (
              <button
                type="button"
                className="point-target"
                disabled={!!screen}
                aria-pressed={aiming || !!omnibox.picked}
                aria-label={omnibox.picked ? 'Clear ' + omnibox.picked.label : 'Point'}
                title={omnibox.picked?.path ?? 'Point (Q)'}
                onClick={() => {
                  setIssue('');
                  if (omnibox.picked) omnibox.setPicked(null);
                  else aimAtObjects(!aiming);
                }}
              >
                <Icon name="pin" />
                {omnibox.picked && (
                  <>
                    <span>{omnibox.picked.label}</span>
                    <Icon name="close" />
                  </>
                )}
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
      {design && card?.brief && (
        <Design
          card={card}
          close={() => setDesign(false)}
          change={(text) => update(asSketch(text), true)}
          undo={history.current.at(-1) ? undo : null}
          chat={live === false && !omni ? null : focusChat}
          build={!omni && settled && active && !hasInput ? focusBuild : null}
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
  const project = useLiveWork();
  const todo = project.work?.hud?.todo;
  useEffect(() => {
    if (!todo) return;
    document
      .getElementById('planner')
      .dispatchEvent(new CustomEvent('banana-todo', { detail: todo }));
  }, [todo]);
  return (
    <>
      <ProjectRail
        player={identity}
        brief={card?.brief}
        freeze={freeze}
        localWorld={localWorld}
        workflow={
          <Workflow
            project={project}
            units={units}
            drawing={drawing || busy}
            revise={(item) => composer.current.revise(item)}
          />
        }
        busy={busy}
        queued={todo?.length}
        design={() => composer.current.design()}
      >
        {!card && <FirstGame composer={composer} />}
      </ProjectRail>
      <Composer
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
    get targeting() {
      return ref.current.targeting;
    },
    get idle() {
      return ref.current.idle;
    },
    selecting: (on) => ref.current.selecting(on),
    pick: (path) => ref.current.pick(path),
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
