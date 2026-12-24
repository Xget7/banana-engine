import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { Icon } from './icon.jsx';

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
    <div
      ref={row}
      className="point-ideas"
      role="group"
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
    </div>
  );
}

function stand(node, spot) {
  const { offsetWidth: width, offsetHeight: height } = node;
  const left = Math.max(
    spot.left + gap,
    Math.min(spot.x - width / 2, spot.right - width - gap),
  );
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

export function PointCard({ target, send, close }) {
  const card = useRef(null);
  const field = useRef(null);
  const [draft, setDraft] = useState(target.draft ?? '');
  useEffect(() => {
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
    function escape(event) {
      if (event.key !== 'Escape' || event.defaultPrevented) return;
      event.preventDefault();
      close();
    }
    document.addEventListener('banana-aim', locate);
    window.addEventListener('keydown', escape);
    document
      .getElementById('planner')
      .dispatchEvent(new CustomEvent('banana-beacon', { detail: target.mark }));
    frame = requestAnimationFrame(place);
    field.current.focus({ preventScroll: true });
    return () => {
      cancelAnimationFrame(frame);
      document.removeEventListener('banana-aim', locate);
      window.removeEventListener('keydown', escape);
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
