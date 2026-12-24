import { useLayoutEffect, useRef, useState } from 'react';
import { Robot } from './face.jsx';
import { Icon } from './icon.jsx';
import { stepLabel, stepState } from './runtime/crew.js';

const doing = {
  thinking: "I'm planning my next step",
  writing: "I'm building it",
  checking: "I'm checking my work",
};

export function caption(robot) {
  if (stepState(robot) === 'work') {
    const step = robot.progress?.step;
    if (!step) return 'Getting started';
    if (step === 'writing') return 'Generating';
  }
  return stepLabel(robot);
}

export function sentence(robot) {
  if (robot.step !== 'work') return stepLabel(robot);
  if (stepState(robot) === 'repair') return "I'm fixing a problem";
  return doing[robot.progress?.step] ?? 'Getting started';
}

export function preview(work, job) {
  if (!job) return null;
  const draft = work?.drafts?.find((item) => item.job === job);
  if (!draft) return null;
  const review = work.reviews.find((item) => item.job === job);
  const photos = (draft.photos ?? review?.photos ?? []).slice(0, 4);
  return { photos };
}

export function Progress({ done, total }) {
  if (!(total > 1)) return <progress className="robot-bar" aria-label="Working" />;
  return <progress className="robot-bar" aria-label="Finished tasks" value={done} max={total} />;
}

export function Pill({ robot }) {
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

export function MapPreview({ robot, photos }) {
  return (
    <>
      <span className="preview-say">
        <small>Map preview</small>
        <b>{sentence(robot)}</b>
      </span>
      {photos.length > 0 && (
        <span className="preview-picture">
          <img src={photos.at(-1).url} width="152" height="85" alt="" />
        </span>
      )}
    </>
  );
}

function Steer({ role, name, many, ask, kick, feedback }) {
  const [draft, setDraft] = useState('');
  const [asking, setAsking] = useState(false);
  const [busy, setBusy] = useState(false);
  const [sure, setSure] = useState(false);
  const [error, setError] = useState('');
  const field = useRef(null);
  useLayoutEffect(() => {
    if (asking) field.current?.focus({ preventScroll: true });
  }, [asking]);
  async function act(run) {
    setBusy(true);
    setError('');
    try {
      await run();
      setDraft('');
      setAsking(false);
    } catch {
      setError('Not sent');
    }
    setBusy(false);
  }
  return (
    <>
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
            {asking ? (
              <input
                ref={field}
                aria-label={'Ask ' + name}
                maxLength={500}
                value={draft}
                disabled={busy}
                onChange={(event) => setDraft(event.target.value)}
                onKeyDown={(event) => {
                  const message = draft.trim();
                  if (event.key !== 'Enter' || event.nativeEvent.isComposing || !message) return;
                  event.preventDefault();
                  act(() => ask(message));
                }}
              />
            ) : (
              <button type="button" className="robot-ask" onClick={() => setAsking(true)}>
                Ask Robot...
              </button>
            )}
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
      <button
        type="button"
        className="robot-feedback"
        onClick={() => {
          setSure(false);
          setAsking(true);
          field.current?.focus({ preventScroll: true });
        }}
      >
        {feedback ? (
          <img src={feedback.url} width="42" height="24" alt="" />
        ) : (
          <span>
            <Icon name="gameplay" />
          </span>
        )}
        <b>Give feedback as you wait</b>
        <Icon name="right" />
      </button>
    </>
  );
}

export function RobotCard({ robot, name, map, ask, kick, close }) {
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
            {map && (
              <>
                Map preview
                <i aria-hidden="true" />
              </>
            )}
            {title}
          </b>
          <button type="button" className="robot-fold" aria-label="Close" onClick={close}>
            <Icon name="fold" />
          </button>
        </header>
        <p>{sentence(robot)}</p>
        {(total > 1 || progress?.step || robot.step === 'playtesting') && (
          <Progress done={done} total={total} />
        )}
        {job && robot.task && (
          <Steer
            key={job + robot.task.id}
            role={role}
            name={name}
            many={total > 1}
            ask={(message) => ask(message)}
            kick={kick}
            feedback={photos.at(-1)}
          />
        )}
      </div>
    </>
  );
}
