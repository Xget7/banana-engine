import { freeCamera, isSite } from './camera/runtime.js';
import { feedback, slide } from './feedback.js';
import { queuedTicket } from './ticket-model.js';

function moveComposer(root, canvas, gameKey, onImmersive) {
  const bar = root.querySelector('form');
  const tools = root.querySelector('.game-actions');
  const handle = tools.querySelector('.toolbar-grip');
  let offset;
  function positionTools(x, y) {
    const left = clamp(x, 4, innerWidth - tools.offsetWidth - 4);
    const top = clamp(y, 4, innerHeight - tools.offsetHeight - 4);
    tools.classList.toggle('above', top + tools.offsetHeight + 100 > innerHeight);
    Object.assign(tools.style, { left: left + 'px', right: 'auto', top: top + 'px' });
  }
  handle.onpointerdown = (e) => {
    if (!e.isPrimary || e.button !== 0) return;
    offset = [e.clientX - tools.offsetLeft, e.clientY - tools.offsetTop];
    handle.setPointerCapture(e.pointerId);
    tools.classList.add('moving');
  };
  handle.onlostpointercapture = () => tools.classList.remove('moving');
  handle.onpointermove = (e) => {
    if (handle.hasPointerCapture(e.pointerId))
      positionTools(e.clientX - offset[0], e.clientY - offset[1]);
  };
  const resetTools = () => {
    tools.style.cssText = '';
    tools.classList.remove('above');
  };
  handle.ondblclick = resetTools;
  handle.onkeydown = (e) => {
    const dir = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[
      e.key
    ];
    if (e.key === 'Home') resetTools();
    if (!dir) return;
    e.preventDefault();
    positionTools(tools.offsetLeft + dir[0] * 12, tools.offsetTop + dir[1] * 12);
  };
  window.addEventListener('resize', resetTools);
  const handles = '.emblem, h2.idea-heading, .chat-grip';
  const clamp = (v, lo, hi) => Math.min(Math.max(lo, v), Math.max(lo, hi));
  let xy, drag;
  function historyRoom(top) {
    const toolbar = tools.getBoundingClientRect();
    const right = bar.getBoundingClientRect().right;
    const offset = right > toolbar.left && toolbar.bottom < top - 108 ? toolbar.bottom : 0;
    bar.style.setProperty('--history-room', Math.max(0, top - offset - 46) + 'px');
  }
  function position(x, y) {
    const w = bar.offsetWidth,
      h = bar.offsetHeight;
    if (!w || !h) return;
    const left = clamp(x, 18, innerWidth - w - 12),
      top = clamp(y, 36, innerHeight - h - 12);
    Object.assign(bar.style, { left: left + 'px', top: top + 'px', right: 'auto', bottom: 'auto' });
    const game = canvas.getBoundingClientRect();
    bar.style.setProperty('--hotbar-x', game.left + game.width / 2 - left + 'px');
    bar.style.setProperty('--hotbar-y', game.bottom - top + 'px');
    const above = top - 44;
    const below = innerHeight - top - h - 18;
    bar.classList.toggle('below', below > above);
    bar.style.setProperty('--gallery-room', Math.max(above, below) + 'px');
    historyRoom(top);
    xy = [left, top];
  }
  function reset() {
    xy = null;
    for (const key of ['left', 'top', 'right', 'bottom']) bar.style[key] = '';
    bar.style.removeProperty('--gallery-room');
    bar.style.removeProperty('--hotbar-x');
    bar.style.removeProperty('--hotbar-y');
    bar.classList.remove('below');
    fit();
  }
  function fit() {
    if (xy) position(...xy);
    else historyRoom(bar.getBoundingClientRect().top);
  }
  const observer = new ResizeObserver(fit);
  observer.observe(bar);
  observer.observe(canvas);
  window.addEventListener('resize', fit);
  bar.addEventListener('pointerdown', (e) => {
    if (e.target.matches('.prompt') && e.isPrimary && e.button === 0) {
      e.preventDefault();
      e.target
        .querySelector('textarea:not([hidden]),input:not([hidden])')
        ?.focus({ preventScroll: true });
      return;
    }
    const grip = e.target.closest(handles);
    if (
      !e.isPrimary ||
      e.button !== 0 ||
      (!grip &&
        e.target.closest(
          'button,select,input,textarea,output,.idea-card,.chat-popover,.chat-stack',
        ))
    )
      return;
    const bounds = bar.getBoundingClientRect();
    drag = { id: e.pointerId, dx: e.clientX - bounds.left, dy: e.clientY - bounds.top };
    (grip || bar).setPointerCapture(e.pointerId);
    bar.classList.add('moving');
    e.preventDefault();
  });
  bar.addEventListener('pointermove', (e) => {
    if (e.pointerId === drag?.id) position(e.clientX - drag.dx, e.clientY - drag.dy);
  });
  bar.addEventListener('lostpointercapture', (e) => {
    if (e.pointerId !== drag?.id) return;
    drag = null;
    bar.classList.remove('moving');
  });
  function moveWithKeys(e) {
    if (e.key === 'Home') {
      reset();
      e.preventDefault();
      return;
    }
    const step = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[
      e.key
    ];
    if (!step) return;
    const box = bar.getBoundingClientRect();
    position(box.left + step[0] * 12, box.top + step[1] * 12);
    e.preventDefault();
  }
  for (const grip of bar.querySelectorAll(handles)) {
    grip.ondblclick = reset;
    grip.onkeydown = moveWithKeys;
  }
  const immersive = () => document.body.classList.contains('immersive');
  const restore = root.querySelector('.show-editor');
  let fullscreen = false;
  function toggle(on) {
    document.activeElement?.blur();
    document.body.classList.toggle('immersive', on);
    onImmersive(on);
    if (!on) {
      if (fullscreen && document.fullscreenElement) document.exitFullscreen().catch(() => {});
      fullscreen = false;
      fit();
    }
  }
  function expand() {
    toggle(true);
    if (!document.fullscreenEnabled || document.fullscreenElement) return;
    document.documentElement
      .requestFullscreen()
      .then(() => {
        fullscreen = true;
        if (!immersive()) toggle(false);
      })
      .catch(() => {});
  }
  document.addEventListener('fullscreenchange', () => {
    if (!document.fullscreenElement) fullscreen = false;
  });
  root.querySelector('.hide-editor').onclick = expand;
  bar.querySelector('.immerse').onclick = expand;
  restore.onclick = () => toggle(false);
  canvas.addEventListener('touchstart', (event) => {
    if (immersive() && event.touches.length === 3) toggle(false);
  });
  window.addEventListener(
    'keydown',
    (e) => {
      if (e.target.closest?.('#design-board,.review-photo')) return;
      if (e.code === 'F8' && !e.metaKey && !e.ctrlKey && !e.altKey) {
        e.preventDefault();
        e.stopImmediatePropagation();
        if (!e.repeat) toggle(!immersive());
      } else if (immersive() && !restore.contains(e.target)) {
        e.stopImmediatePropagation();
        gameKey(e);
      }
    },
    true,
  );
}
export const paths = {
  leave: 'M9 4H5v16h4M15 8l4 4-4 4M19 12H9',
  person: 'M16 8a4 4 0 1 1-8 0 4 4 0 0 1 8 0ZM4 21v-2a8 5 0 0 1 16 0v2',
  spark: 'M9 2l2 7 7 2-7 2-2 7-2-7-6-2 6-2zM19 2v6m-3-3h6m-3 11v6m-3-3h6',
  download: 'M12 3v12m-5-5 5 5 5-5M4 15v5h16v-5',
  interviewer:
    'M5 4h14a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2h-8l-5 3v-3H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2ZM8 9h8m-8 4h5',
  workers:
    'M12 3v4m-2-4h4M6 7h12a3 3 0 0 1 3 3v7a3 3 0 0 1-3 3H6a3 3 0 0 1-3-3v-7a3 3 0 0 1 3-3ZM9 12v3m6-3v3M1 12v3m22-3v3',
  models: 'M12 2 3 7v10l9 5 9-5V7zM3 7l9 5 9-5M12 12v10',
  gameplay:
    'M8 6h8c3 0 4 2 5 6l1 5c.5 3-2 4-4 2l-3-3H9l-3 3c-2 2-4.5 1-4-2l1-5c1-4 2-6 5-6Zm-2 5h4m-2-2v4m7-1h.2m2-2h.2',
  vfx: 'm10 3 2 7 7 2-7 2-2 7-2-7-7-2 7-2zM19 2v6m-3-3h6m-3 11v5m-2.5-2.5h5',
  refresh: 'M20 11a8 8 0 1 0-2 6M20 5v6h-6',
  alert: 'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0ZM12 7.5V13m0 3.5h.01',

  idea: 'M12 2 3 7v10l9 5 9-5V7zM3 7l9 5 9-5M12 12v10M7.5 4.5l9 5v4',
  undo: 'M9 5 4 10l5 5M4 10h10a6 6 0 0 1 6 6v2',
  edit: 'm15 5 4 4M4 20l4.5-1L21 6.5 17.5 3 5 15.5z',
  shrink: 'M9 3v6H3m18 0h-6V3m0 18v-6h6M3 15h6v6',
  expand: 'M3 9V3h6m6 0h6v6m0 6v6h-6m-6 0H3v-6',
  up: 'M12 20V4m-7 7 7-7 7 7',
  grip: 'M9 6h.01M9 12h.01M9 18h.01M15 6h.01M15 12h.01M15 18h.01',
  tickets: 'M3 5h18v14H3zM9 5v14m6-14v14',
  close: 'M6 6l12 12M6 18L18 6',
  left: 'M14 6l-6 6 6 6',
  right: 'M10 6l6 6-6 6',
  play: 'M7 5l11 7L7 19Z',
  stop: 'M7 7h10v10H7z',
  pause: 'M9 6v12m6-12v12',
  check: 'M4 12l5 5L20 6',
  chat: 'M4 5h16v11H9l-5 4z',
  copy: 'M9 9h11v11H9zM5 15H4V4h11v1',
  fold: 'M4 20l6-6m0 5v-5H5M20 4l-6 6m0-5v5h5',
  send: 'M5 12h14m-6-6 6 6-6 6',
  plus: 'M12 5v14M5 12h14',
  point:
    'M7 14V3.8a1.8 1.8 0 0 1 3.6 0V9a1.8 1.8 0 0 1 3.6.4 1.8 1.8 0 0 1 3.6.6 1.9 1.9 0 0 1 3.8.8V14c0 4.6-3.6 7.6-8.4 7.6-3.6 0-5.8-1.2-8.2-4.2l-2.5-3a1.7 1.7 0 0 1 2.4-2.3L7 14',
  bulb: 'M9 18h6m-5 3h4M8.5 15a6.5 6.5 0 1 1 7 0c-.6.5-.8 1.2-.8 3H9.3c0-1.8-.2-2.5-.8-3',
  image:
    'M13 4H5a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2h13a2 2 0 0 0 2-2v-8M18 2v6m-3-3h6M3 17l5-5 9 9M14.5 11h.01',
  layers: 'M2 7l10-5 10 5-10 5zM2 12l10 5 10-5M2 17l10 5 10-5',
  tree: 'M12 21v-5m-6 0a4 4 0 0 1 0-8 6 6 0 1 1 12 0 4 4 0 0 1 0 8z',
  sfx: 'M4 9v6h4l5 4V5L8 9zM16.5 9a4 4 0 0 1 0 6M19 6.5a8 8 0 0 1 0 11',
  animation: 'M14 5a2 2 0 1 1-4 0 2 2 0 0 1 4 0ZM5 9l5 1 4-1 4-3M12 10l-1 5-5 5M11 15l4 2 1 5',
  map: 'M3 6l6-3 6 3 6-3v15l-6 3-6-3-6 3zM9 3v15m6-12v15',
  house: 'M4 11 12 4l8 7v9h-16zM9.5 20v-6h5v6',
  path: 'M6 19a2 2 0 1 0 0-4 2 2 0 0 0 0 4Zm12-10a2 2 0 1 0 0-4 2 2 0 0 0 0 4ZM8 17h7a3 3 0 0 0 0-6H9a3 3 0 0 1 0-6h7',
  fence: 'M5 21V7l2-3 2 3v14m6 0V7l2-3 2 3v14M3 10h18M3 16h18',
  hill: 'M2 19 9 7l4 7 3-4 6 9zM9 11l-2 2',
  pond: 'M12 3s6 6.5 6 11a6 6 0 0 1-12 0c0-4.5 6-11 6-11Z',
  lamp: 'M12 21V9m-4 12h8M8 9h8l-1-5H9z',
  bench: 'M4 13h16M5 9h14M6 9v10m12-10v10M4 16h16',
  fire: 'M12 3c1 4 6 6 6 11a6 6 0 0 1-12 0c0-2 1-4 2.5-5 0 2 1 3 2 3 1-3 0-6 1.5-9Z',
  tower: 'M7 21 9 9h6l2 12M7 9h10M8 9V4h8v5M10 15h4',
  bloom: 'M12 4v16M5 8l14 8M19 8 5 16',
  chevron: 'M6 15l6-6 6 6',
  pin: 'M12 22S4 14 4 9a8 8 0 0 1 16 0c0 5-8 13-8 13zm0-10a3 3 0 1 0 0-6 3 3 0 0 0 0 6',
};
const mark = '<img src="./banana.png" alt="" width="22" height="22" draggable="false">';
export function readPlan(line) {
  const prefix = 'server Output CITY_PLAN ';
  if (!line.startsWith(prefix)) return;
  try {
    const item = JSON.parse(line.slice(prefix.length));
    if (item?.ready === true || [0, 1, 2].includes(item?.pins) || typeof item?.error === 'string')
      return item;
  } catch {
    return;
  }
}

export function attach(api, mount) {
  let frozen = false;
  const camera = freeCamera(api);
  return {
    frame: camera.frame,
    key: () => camera.active,
    read: planner(api, camera, (root, beforeOpen) =>
      mount(
        root,
        beforeOpen,
        (value) => {
          frozen = value;
        },
        !api.place,
      ),
    ),
    batch: () =>
      frozen && api.ready()
        ? Number.MAX_SAFE_INTEGER
        : document.getElementById('ticket-board')?.open
          ? 4
          : 1,
  };
}
function planner(
  {
    worker,
    ready,
    fire,
    canvas,
    audio,
    audioOutput,
    user,
    gameKey,
    viewport = () => [canvas.width, canvas.height],
  },
  camera,
  mount,
) {
  const root = document.createElement('div');
  root.id = 'planner';
  const narrow = matchMedia('(max-width: 920px)');
  root.classList.toggle('folded', narrow.matches);
  document.body.append(root);
  const interview = mount(root, () => {
    output.textContent = '';
    if (mode) setMode(0);
  });
  moveComposer(root, canvas, gameKey, (on) => {
    if (!on) return;
    resumePlay();
    if (mode) setMode(0);
    setSelecting(false);
  });
  const find = (s) => root.querySelector(s);
  const input = find('form input'),
    output = find('output');
  const sound = feedback(find('.sound'), audio, audioOutput);
  let steps = new Map();
  document.addEventListener('banana-crew', ({ detail: team }) => {
    const changed = team.filter(({ role, step }) => {
      const previous = steps.get(role);
      return previous && previous !== step;
    });
    steps = new Map(team.map(({ role, step }) => [role, step]));
    if (changed.some(({ step }) => step === 'review')) sound('ready');
    else if (changed.some(({ step }) => step === 'check' || step === 'asks')) sound('tap');
  });
  const form = find('form');
  const cameraButton = find('.chat-avatar');
  const freeze = find('.freeze');
  let resumeOnExit = false;
  function enterCamera(site) {
    const active = camera.active;
    if (!camera.enter(site)) return notify('Waiting for the local game to start.');
    if (!active) {
      resumeOnExit = freeze.getAttribute('aria-pressed') !== 'true';
      if (resumeOnExit) freeze.click();
      cameraButton.setAttribute('aria-pressed', 'true');
    }
    if (mode) setMode(0);
    setSelecting(false);
    if (narrow.matches) opened(false);
    cameraButton.focus({ preventScroll: true });
  }
  function leaveCamera(resume = resumeOnExit) {
    if (!camera.active) return;
    try {
      camera.leave();
    } finally {
      cameraButton.setAttribute('aria-pressed', 'false');
      if (resume) freeze.click();
    }
  }
  function resumePlay() {
    leaveCamera(false);
    if (freeze.getAttribute('aria-pressed') === 'true') freeze.click();
  }
  cameraButton.onclick = () => (camera.active ? leaveCamera() : enterCamera());
  freeze.addEventListener('click', () => {
    if (mode && pins < mode) setMode(0);
    setSelecting(false);
    if (freeze.getAttribute('aria-pressed') === 'true') leaveCamera(false);
  });
  root.addEventListener('banana-teleport', (event) => {
    if (isSite(event.detail)) enterCamera(event.detail);
  });
  const phases = {
    idea: 'Ready',
    thinking: 'Thinking',
    question: 'Waiting for you',
    brief: 'Ready',
    error: 'Error',
  };
  function showInterview() {
    const phase = form.dataset.interview;
    find('.interview-state').textContent = phases[phase];
    find('.interviewer').setAttribute(
      'aria-current',
      String(form.classList.contains('interviewing')),
    );
  }
  new MutationObserver(showInterview).observe(form, {
    attributes: true,
    attributeFilter: ['data-interview', 'class'],
  });
  showInterview();
  const models = document.getElementById('models');
  const modelButton = find('[data-do=models]');
  modelButton.hidden = !models;
  models?.addEventListener('toggle', () => {
    modelButton.setAttribute('aria-expanded', String(models.open));
    if (!models.open && models.contains(document.activeElement))
      find(root.classList.contains('folded') ? '[data-do=toggle]' : '[data-do=models]').focus();
  });
  root.addEventListener(
    'click',
    (e) => {
      if (e.target.closest('button:not(.sound)')) sound('tap', true);
    },
    true,
  );
  let board;
  let queue = [];
  function openQuests(draft) {
    const dialog = document.createElement('dialog');
    dialog.id = 'ticket-board';
    dialog.setAttribute('aria-label', 'To-do');
    function close() {
      if (dialog.classList.contains('leaving')) return;
      dialog.classList.add('leaving');
      sound('back');
      const exit = dialog.getAnimations().find((a) => a.animationName === 'banana-exit');
      if (exit)
        exit.finished.then(
          () => dialog.close(),
          () => dialog.close(),
        );
      else dialog.close();
    }
    dialog.oncancel = (e) => {
      e.preventDefault();
      close();
    };
    board = document.createElement('iframe');
    board.title = 'To-do';
    board.planner = {
      sound,
      draft,
      close,
      tickets: () => queue.map(queuedTicket),
      chat(text) {
        interview.draft(text);
        close();
      },
    };
    board.src = '/tickets';
    dialog.append(board);
    dialog.onclose = () => {
      dialog.remove();
      board = null;
    };
    document.body.append(dialog);
    dialog.showModal();
  }
  find('.tickets').onclick = () => openQuests();
  root.addEventListener('banana-todo', ({ detail }) => {
    queue = detail;
    board?.refresh?.();
  });
  root.addEventListener('banana-task-draft', ({ detail }) => {
    if (!board && typeof detail === 'string' && detail.trim()) openQuests(detail);
  });
  let connected = false,
    timer;
  function notify(message) {
    clearTimeout(timer);
    output.textContent = message;
    timer = setTimeout(() => (output.textContent = ''), 5000);
  }
  function send(op, value = '') {
    if (!ready() || !connected) return notify('Waiting for the local game to start.');
    fire('CityPlanner', op, value);
  }
  const strip = find('.sites');
  let mode = 0,
    pins = 0,
    request = 0,
    picking = false,
    selecting = false,
    many = false,
    ground = false,
    marks = '';
  const asked = new Set();
  let hovered;
  let previewing = false;
  function aim(...args) {
    worker.postMessage({
      server: false,
      script: `game:GetService("ReplicatedStorage").CityPoint:Fire(${args.join(',')})`,
    });
  }
  root.addEventListener('banana-marks', ({ detail }) => {
    if (detail.join() === marks) return;
    marks = detail.join();
    worker.postMessage({
      server: false,
      script: `game:GetService("ReplicatedStorage").CityMarks:Fire(${marks})`,
    });
  });
  root.addEventListener('banana-beacon', ({ detail }) => {
    worker.postMessage({
      server: false,
      script: `game:GetService("ReplicatedStorage").CityBeacon:Fire(${detail ?? ''})`,
    });
  });
  function preview() {
    const active =
      (selecting || mode > pins) &&
      !picking &&
      !root.classList.contains('game-menu') &&
      !document.pointerLockElement &&
      document.hasFocus() &&
      canvas.matches(':hover');
    if (active === previewing) return;
    previewing = active;
    if (active) aim(0, selecting, ground);
    else aim(false);
  }
  for (const event of ['pointerenter', 'pointerleave']) canvas.addEventListener(event, preview);
  document.addEventListener('pointerlockchange', preview);
  window.addEventListener('blur', preview);
  window.addEventListener('focus', preview);
  function showSites() {
    canvas.classList.toggle('pointing', selecting || mode > pins);
    preview();
    const old = find('[data-sites][aria-pressed=true]');
    const close = strip.querySelector('button');
    const focused = document.activeElement;
    for (const b of root.querySelectorAll('[data-sites]')) {
      b.setAttribute('aria-pressed', String(mode === +b.dataset.sites));
    }
    strip.hidden = !mode;
    if (mode && focused?.matches(`[data-sites="${mode}"]`)) close.focus({ preventScroll: true });
    if (!mode && focused === close) old?.focus({ preventScroll: true });
    const status = strip.querySelector('span');
    status.textContent = mode === 2 ? pins + '/2' : pins ? '1 point' : 'Point';
    status.ariaLabel = picking
      ? 'Checking surface'
      : mode === 2
        ? `${pins} of 2 points selected`
        : pins
          ? 'Point selected'
          : 'Choose a point';
  }
  function setSelecting(next) {
    const on = !!next;
    const several = next === 'many';
    if (on === selecting && several === many && ground === (next === 'ground')) return;
    if (on && (!connected || !ready()))
      return interview.report('Waiting for the local game to start.');
    if (on) {
      if (mode) setMode(0);
      resumePlay();
      if (narrow.matches) opened(false);
    }
    selecting = on;
    many = several;
    ground = next === 'ground';
    asked.clear();
    request++;
    picking = false;
    showSites();
    interview.selecting(next);
  }
  root.addEventListener('banana-select', ({ detail }) => setSelecting(detail));
  function setMode(next) {
    if (next && (selecting || interview.starting || interview.targeting)) return;
    if (next && interview.active) interview.leave();
    if (next && (!connected || !ready())) return notify('Waiting for the local game to start.');
    if (next) resumePlay();
    if (pins || picking) send('clearPins');
    request++;
    picking = false;
    pins = 0;
    mode = next;
    root.classList.toggle('placing', !!mode);
    output.textContent = '';
    showSites();
  }
  window.addEventListener(
    'keydown',
    (e) => {
      if (
        root.classList.contains('game-menu') ||
        root.querySelector(':is(#design-board,.review-photo,.rating-sheet)[open]')
      )
        return;
      if (e.ctrlKey || e.altKey || e.metaKey || document.body.classList.contains('immersive'))
        return;
      const field = e.target.closest?.('input,textarea,select,[contenteditable]');
      if (!field && camera.keydown(e)) {
        e.preventDefault();
        e.stopImmediatePropagation();
        return;
      }
      if (e.repeat) return;
      if (e.key === 'Escape' && e.target.closest?.('.point-card, .robot-card, .robot-chat')) return;
      if (e.key === 'Escape' && root.querySelector('.worker-hover, .chat-popover')) return;
      if (e.key === 'Escape' && root.querySelector('.export-menu[open]')) {
        e.preventDefault();
        e.stopImmediatePropagation();
        find('.export-menu').open = false;
        find('.export-menu summary').focus();
        return;
      }
      if (e.key === 'Escape' && models?.open) {
        e.preventDefault();
        e.stopImmediatePropagation();
        models.open = false;
        return;
      }
      if (e.key === 'Escape' && e.target.closest?.('.workers textarea')) return;
      if (e.key === 'Escape' && camera.active) {
        e.preventDefault();
        e.stopImmediatePropagation();
        leaveCamera();
        return;
      }
      if (e.key === 'Escape' && narrow.matches && !root.classList.contains('folded')) {
        e.preventDefault();
        e.stopImmediatePropagation();
        opened(false);
        find('[data-do=toggle]').focus();
        return;
      }
      if (e.key === 'Escape' && selecting) {
        e.preventDefault();
        e.stopImmediatePropagation();
        setSelecting(false);
        return;
      }
      if (e.key === 'Escape' && interview.active && root.contains(e.target)) {
        e.preventDefault();
        e.stopImmediatePropagation();
        if (interview.directed) interview.undirect();
        else if (
          interview.idle ||
          form.querySelector('.chat-history:not([inert])') ||
          (interview.starting && form.dataset.interview === 'idea')
        )
          document.activeElement.blur();
        else interview.leave();
        return;
      }
      if (e.key === 'Escape' && mode) {
        e.preventDefault();
        e.stopImmediatePropagation();
        setMode(0);
        return;
      }
      if (field || camera.active) return;
      const next = { KeyQ: 1, KeyM: 2 }[e.code];
      if (!next) return;
      e.preventDefault();
      e.stopImmediatePropagation();
      if (interview.targeting) {
        if (next === 1) {
          if (selecting) setSelecting(false);
          else interview.point();
        } else if (many) setSelecting(false);
        else interview.gather();
        return;
      }
      setMode(mode === next ? 0 : next);
    },
    true,
  );
  let captured;
  canvas.addEventListener(
    'pointerdown',
    (e) => {
      if (
        !e.isPrimary ||
        e.button !== 0 ||
        !(selecting || mode > pins) ||
        document.pointerLockElement ||
        root.classList.contains('game-menu')
      )
        return;
      e.preventDefault();
      e.stopImmediatePropagation();
      captured = e.pointerId;
      canvas.setPointerCapture(captured);
      if (picking) return;
      if (!many) {
        picking = true;
        output.textContent = '';
        showSites();
      }
      const box = canvas.getBoundingClientRect();
      const [width, height] = viewport();
      const x = ((e.clientX - box.left) * width) / box.width;
      const y = ((e.clientY - box.top) * height) / box.height;
      const id = ++request;
      aim(id, x, y);
      if (many) {
        asked.add(id);
        aim(0, true);
        setTimeout(() => {
          if (asked.delete(id)) interview.report('Try another object.');
        }, 5000);
        return;
      }
      setTimeout(() => {
        if (request === id && picking) {
          request++;
          picking = false;
          showSites();
          if (selecting) interview.report('Try another object.');
          else notify('Try another surface.');
        }
      }, 5000);
    },
    true,
  );
  for (const event of ['pointerup', 'pointercancel'])
    canvas.addEventListener(
      event,
      (e) => {
        if (e.pointerId === captured) {
          captured = null;
          e.stopImmediatePropagation();
        }
      },
      true,
    );
  function opened(expand) {
    if (expand && root.classList.contains('folded')) slide(find('aside'), -24);
    root.classList.toggle('folded', !expand);
    const toggle = find('[data-do=toggle]');
    toggle.innerHTML = expand ? '' : mark;
    toggle.setAttribute('aria-expanded', String(expand));
  }
  narrow.addEventListener('change', () => opened(!narrow.matches));
  root.addEventListener('click', (event) => {
    const button = event.target.closest('button[data-do]');
    if (!button) return;
    act(button.dataset);
  });
  function act({ do: op, sites }) {
    switch (op) {
      case 'clear':
        setMode(0);
        return;
      case 'point':
      case 'many':
        setMode(mode === +sites ? 0 : +sites);
        return;
      case 'interview':
        if (models) models.open = false;
        if (narrow.matches) opened(false);
        if (interview.active) find('form textarea').focus();
        else interview.open();
        return;
      case 'models':
        if (!models) return;
        if (narrow.matches) opened(false);
        models.open = !models.open;
        if (models.open) models.querySelector('summary').focus();
        return;
      case 'toggle':
        if (models) models.open = false;
        opened(root.classList.contains('folded'));
    }
  }
  form.onsubmit = (e) => {
    e.preventDefault();
    if (interview.active) return interview.submit();
    if (!input.value.trim()) return;
    sound('tap', true);
    interview.open();
  };
  root.addEventListener('keydown', (e) => {
    if (e.target.closest?.('#design-board')) return;
    if (e.key === 'Escape') input.blur();
  });
  opened(!root.classList.contains('folded'));
  let identified = false;
  return (lines = []) => {
    for (const line of lines) {
      if (line === 'client Output CITY_MENU open' || line === 'client Output CITY_MENU closed') {
        root.classList.toggle('game-menu', line.endsWith(' open'));
        preview();
        continue;
      }
      if (user && !identified) {
        const player = line.match(/^client Output CITY_PLAYER ([1-9]\d*) (\w{3,20})$/);
        if (
          player &&
          (String(user) === player[1] || String(user).toLowerCase() === player[2].toLowerCase())
        ) {
          identified = true;
          interview.showPlayer({ id: player[1], name: player[2] });
          continue;
        }
      }
      const named = line.match(/^client Output CITY_NAMED (\d+) (.+)$/);
      if (named) {
        hovered = { id: +named[1], name: named[2] };
        continue;
      }
      const seen = line.match(/^client Output CITY_SPOT (\d+) (-?\d+) (-?\d+)$/);
      if (seen) {
        const box = canvas.getBoundingClientRect();
        const scale = box.width / viewport()[0];
        const spot = {
          x: box.left + seen[2] * scale,
          y: box.top + seen[3] * scale,
          left: box.left,
          right: box.right,
        };
        document.dispatchEvent(new CustomEvent('banana-aim', { detail: { id: +seen[1], spot } }));
        continue;
      }
      const object = line.match(/^client Output CITY_OBJECT (\d+) (.+)$/);
      if (object) {
        const id = +object[1];
        if (asked.delete(id)) interview.pick(object[2], id);
        else if (selecting && picking && id === request) {
          setSelecting(false);
          interview.pick(object[2], id);
        }
        continue;
      }
      const hit = line.match(/^client Output CITY_POINT (\d+) (.+)$/);
      if (hit && asked.delete(+hit[1])) {
        interview.report('Banana didn’t build this.');
        continue;
      }
      if (hit && selecting && picking && +hit[1] === request) {
        const spot = hit[2].split(' ').map(Number);
        if (ground && spot.length === 3 && spot.every(Number.isFinite)) {
          setSelecting(false);
          interview.place(spot, +hit[1], hovered?.id === +hit[1] ? hovered.name : 'Ground');
          continue;
        }
        picking = false;
        showSites();
        interview.report(
          !ground
            ? 'Banana didn’t build this.'
            : hit[2] === 'steep'
              ? 'This surface is too steep.'
              : 'No surface in reach.',
        );
        continue;
      }
      if (hit && picking && +hit[1] === request) {
        if (/^-?[\d.]+ -?[\d.]+ -?[\d.]+$/.test(hit[2])) send('pin', hit[2]);
        else {
          picking = false;
          showSites();
          const message =
            hit[2] === 'steep' ? 'This surface is too steep.' : 'No surface in reach.';
          notify(message);
          canvas.addEventListener(
            'pointermove',
            () => {
              if (output.textContent === message) output.textContent = '';
            },
            { once: true },
          );
        }
        continue;
      }
      const j = readPlan(line);
      if (!j) continue;
      if (j.pins !== undefined) {
        if (j.pins === 0 && mode && !pins) continue;
        pins = j.pins;
        picking = false;
        if (!pins) {
          mode = 0;
          root.classList.remove('placing');
        }
        showSites();
        continue;
      }
      if (j.error) {
        picking = false;
        showSites();
        notify(j.error);
        continue;
      }
      connected = true;
    }
  };
}
