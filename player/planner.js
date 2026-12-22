import { freeCamera, isSite } from './camera/runtime.js';
import { feedback, slide } from './feedback.js';
import {
  buildTicket,
  changedBoard,
  connectBoard,
  queuedTicket,
  saveOutcome,
} from './ticket-model.js';

function moveComposer(root, canvas, onImmersive) {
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
  const handles = '.emblem, .idea-heading, .chat-grip';
  const restore = document.createElement('button');
  restore.id = 'return-editor';
  restore.textContent = 'Show editor / Esc';
  restore.type = 'button';
  document.body.append(restore);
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
        e.target.closest('button,select,input,textarea,output,.options,.idea-card,.chat-popover'))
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
  function toggle(on) {
    document.activeElement?.blur();
    document.body.classList.toggle('immersive', on);
    onImmersive(on);
    if (!on) fit();
  }
  bar.querySelector('.immerse').onclick = () => toggle(true);
  restore.onclick = () => toggle(false);
  window.addEventListener(
    'keydown',
    (e) => {
      if (e.repeat || e.metaKey || e.ctrlKey || e.altKey || e.target.closest?.('#design-board'))
        return;
      if (e.code === 'F8' || (immersive() && e.key === 'Escape')) {
        e.preventDefault();
        e.stopImmediatePropagation();
        toggle(!immersive());
      }
    },
    true,
  );
}
// Local scene recipes, in the same order as their server-side construction steps.
export const recipes = {
  lights: [
    'Street lights',
    'Set the base',
    'Raise the post',
    'Fit the crossbar',
    'Switch on the lamps',
  ],
  tree: [
    'Potted tree',
    'Place the planter',
    'Add the trunk',
    'Shape the canopy',
    'Fill in the leaves',
  ],
  bench: [
    'Park bench',
    'Set the legs',
    'Lay the slats',
    'Fit back supports',
    'Finish the backrest',
  ],
  path: [
    'Lighted path',
    'Mark the start',
    'Lay a second tile',
    'Extend the path',
    'Finish the light strips',
  ],
};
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
  send: 'M5 12h14m-6-6 6 6-6 6',
  plus: 'M12 5v14M5 12h14',
  layers: 'M2 7l10-5 10 5-10 5zM2 12l10 5 10-5M2 17l10 5 10-5',
  lights: 'M5 4h14M12 4v16M9 20h6M5 7h3m8 0h3',
  bench: 'M4 14h16M6 14v6m12-6v6M5 5h14v5H5zM8 10v4m8-4v4',
  tree: 'M12 21v-5m-6 0a4 4 0 0 1 0-8 6 6 0 1 1 12 0 4 4 0 0 1 0 8z',
  sfx: 'M4 9v6h4l5 4V5L8 9zM16.5 9a4 4 0 0 1 0 6M19 6.5a8 8 0 0 1 0 11',
  animation: 'M14 5a2 2 0 1 1-4 0 2 2 0 0 1 4 0ZM5 9l5 1 4-1 4-3M12 10l-1 5-5 5M11 15l4 2 1 5',
  map: 'M3 6l6-3 6 3 6-3v15l-6 3-6-3-6 3zM9 3v15m6-12v15',
  path: 'M8 3 3 21M16 3l5 18M12 5v2m0 4v2m0 4v2',
  pin: 'M12 22S4 14 4 9a8 8 0 0 1 16 0c0 5-8 13-8 13zm0-10a3 3 0 1 0 0-6 3 3 0 0 0 0 6',
};
const icon = (id) =>
  `<svg aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="${id === 'pause' ? 3.6 : 1.9}" stroke-linecap="round" stroke-linejoin="round"><path d="${paths[id]}"/></svg>`;
const mark = '<img src="./banana.svg" alt="" width="22" height="22" draggable="false">';
// Parse the whole command. An unsupported instruction should never partially build.
export function plan(text) {
  const parts = text
    .trim()
    .toLowerCase()
    .replace(/[.!…]+$/, '')
    .split(/\s*(?:,|\+|\band\b|\bthen\b)\s*/);
  const result = parts.map((part) => {
    const key = part.replace(
      /^(?:please )?(?:(?:build|make|place|add|plant|create|put down) )?(?:a |an |some |the )?/,
      '',
    );
    if (/^(?:street ?|spawn )?(?:lights?|lamps?|lamp ?post)$/.test(key)) return 'lights';
    if (/^(?:potted )?tree$/.test(key)) return 'tree';
    if (/^(?:park )?bench$/.test(key)) return 'bench';
    if (/^(?:lighted |lit )?(?:path|walkway)$/.test(key)) return 'path';
    return undefined;
  });
  return result.length <= 2 && result.every(Boolean) ? result : [];
}
export function readPlan(line) {
  const prefix = 'server Output CITY_PLAN ';
  if (!line.startsWith(prefix)) return;
  try {
    const item = JSON.parse(line.slice(prefix.length));
    if (item?.proposal != null) {
      if (
        Number.isSafeInteger(item.proposal) &&
        item.proposal > 0 &&
        Array.isArray(item.anchors) &&
        [1, 2].includes(item.anchors.length) &&
        item.anchors.every(isSite)
      )
        return { proposal: item.proposal, anchors: item.anchors };
      return;
    }
    if (item?.turn != null && (!Number.isSafeInteger(item.turn) || item.turn < 1)) return;
    if (
      item?.id === undefined &&
      ([0, 1, 2].includes(item?.pins) ||
        typeof item?.paused === 'boolean' ||
        typeof item?.error === 'string')
    )
      return item;
    if (
      Number.isSafeInteger(item.id) &&
      item.id > 0 &&
      (item.turn == null || (!item.quest && [1, 2].includes(item.slot))) &&
      (item.target == null || typeof item.target === 'string') &&
      (item.anchor == null || isSite(item.anchor)) &&
      (item.duration == null || (Number.isFinite(item.duration) && item.duration >= 0)) &&
      (item.checked == null || typeof item.checked === 'boolean') &&
      Object.hasOwn(recipes, item.kind) &&
      ['building', 'review', 'kept', 'removed'].includes(item.status) &&
      (item.quest == null || (typeof item.quest === 'string' && /^CV-\d+$/.test(item.quest))) &&
      Number.isInteger(item.step) &&
      item.step >= 0 &&
      item.step <= 4
    )
      return item;
  } catch {
    /* Ignore unrelated or incomplete log entries. */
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
  { worker, ready, fire, canvas, audio, user, viewport = () => [canvas.width, canvas.height] },
  camera,
  mount,
) {
  const root = document.createElement('div');
  root.id = 'planner';
  const narrow = matchMedia('(max-width: 920px)');
  root.classList.toggle('folded', narrow.matches);
  document.body.append(root);
  const interview = mount(root, () => {
    clearPlan();
    menu(false);
    output.textContent = '';
    if (mode) setMode(0);
  });
  moveComposer(root, canvas, (on) => {
    if (on) {
      clearPlan();
      dismiss();
      root.querySelector('.freeze[aria-pressed=true]')?.click();
    }
    if (on && mode) setMode(0);
    if (on) setSelecting(false);
  });
  const find = (s) => root.querySelector(s);
  const input = find('form input'),
    task = find('.task'),
    options = find('.options'),
    output = find('output');
  const sound = feedback(find('.sound'), audio);
  const form = find('form');
  const cameraButton = find('.chat-avatar');
  const freeze = find('.freeze');
  let resumeOnExit = false;
  function enterCamera(site) {
    clearPlan();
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
    clearPlan();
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
  const jobs = new Map();
  let board, starting;
  let queue = [];
  function openQuests(questId, draft) {
    clearPlan();
    dismiss();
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
      questId,
      draft,
      send,
      close,
      tickets: () => [
        ...queue.map(queuedTicket),
        ...[...jobs.values()].map((j) => buildTicket(j, recipes[j.kind], paused)),
      ],
      chat(text) {
        interview.draft(text);
        close();
      },
      start: ({ id, kind }) => {
        if (!ready() || !connected) return 'The world is still loading. Try again in a moment.';
        if (starting) return 'A build is already starting.';
        if (!/^CV-\d+$/.test(id) || !Object.hasOwn(recipes, kind))
          return 'Pick something to build first.';
        if (active().length >= 2) return 'Finish a build first.';
        // The board saves edits before it sends a start request.
        quests.load();
        starting = id;
        send('quest', kind + ' ' + id);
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
    if (!board && typeof detail === 'string' && detail.trim()) openQuests(undefined, detail);
  });
  let selected,
    tab = 'active',
    editing,
    paused = false,
    connected = false,
    timer;
  const quests = connectBoard(notify);
  quests.load();
  window.addEventListener('storage', (event) => {
    if (!changedBoard(event)) return;
    quests.load();
    render();
  });
  const active = () => [...jobs.values()].filter((j) => j.status !== 'kept');
  const state = (j) =>
    j.status === 'kept'
      ? 'Accepted'
      : j.status === 'review'
        ? 'Ready'
        : paused || j.paused
          ? 'Paused'
          : 'Building';
  const title = (j) => recipes[j.kind][0];
  let nextTurn = 0;
  const submitted = new Map();
  function showBuild(job) {
    if (!job.turn) return;
    const command = submitted.get(job.turn);
    submitted.delete(job.turn);
    interview.build(job.turn, command, {
      slot: job.slot,
      kind: job.kind,
      title: title(job),
      state: job.status === 'removed' ? 'Removed' : state(job),
      target: job.target?.trim(),
    });
  }
  const status = (j) =>
    `<small class="${j.status}">${state(j)}${j.status === 'building' ? ' / ' + j.step * 25 + '%' : ''}</small>`;
  const choices = (op) =>
    Object.keys(recipes)
      .map(
        (k) =>
          `<button type="button" data-do="${op}" data-kind="${k}">${icon(k)} ${recipes[k][0]}</button>`,
      )
      .join('');
  options.innerHTML = choices('pick');
  function notify(message) {
    menu(false);
    clearTimeout(timer);
    output.textContent = message;
    timer = setTimeout(() => (output.textContent = ''), 5000);
  }
  function send(op, value = '', ...args) {
    if (!ready() || !connected) return notify('Waiting for the local game to start.');
    fire('CityPlanner', op, String(value), ...args);
  }
  const strip = find('.sites');
  let mode = 0,
    pins = 0,
    request = 0,
    picking = false,
    selecting = false;
  let proposal;
  function endReview(hide = true) {
    proposal = null;
    interview.review(null);
    if (hide && connected) fire('CityPlanner', 'hideCard', '');
  }
  function showResult(job) {
    if (!job.turn || !job.anchor || job.status !== 'review') return;
    proposal = { job };
    interview.review(proposal);
    send('showResult', job.id);
  }
  function clearPlan(restore = true) {
    if (!proposal) return;
    if (proposal.job) return endReview();
    const { turn, text } = proposal;
    endReview();
    if (connected) fire('CityPlanner', 'dismissPlan', '', turn);
    if (restore && !input.value) setBuild(text);
  }
  function cardAction(turn, id, slot, op, kind) {
    const job = proposal?.job;
    if (job) {
      if (job.turn !== turn || job.id !== id || job.slot !== slot || jobs.get(id) !== job) return;
      switch (op) {
        case 'dismiss-result':
          return endReview();
        case 'check-result':
          return send('test', id);
        case 'accept-result':
          return send('accept', id);
        case 'reject-result':
          return send('remove', id);
        case 'replace-result':
          if (Object.hasOwn(recipes, kind) && kind !== job.kind) send('edit', id + ' ' + kind);
          return;
      }
      return;
    }
    if (!proposal?.anchors || id !== 0 || proposal.turn !== turn || proposal.slot !== slot) return;
    if (op === 'confirm-build' && slot === proposal.kinds.length) return confirmBuild();
    if (op === 'edit-plan' || op === 'dismiss-plan') {
      clearPlan();
      input.focus({ preventScroll: true });
      if (op === 'edit-plan') input.select();
      return;
    }
    if (proposal.kinds.length !== 2) return;
    if ((op === 'next-plan' && slot === 1) || (op === 'back-plan' && slot === 2)) {
      proposal.slot = 3 - slot;
      send('showPlan', turn, proposal.slot);
    }
  }
  input.addEventListener('input', () => clearPlan(false));
  function dismiss() {
    selected = editing = null;
    const returnFocus = task.contains(document.activeElement);
    task.hidden = true;
    task.replaceChildren();
    const row = find('.roster [aria-pressed=true]');
    row?.setAttribute('aria-pressed', 'false');
    if (returnFocus) row?.focus({ preventScroll: true });
  }
  let previewing = false;
  function aim(...args) {
    worker.postMessage({
      server: false,
      script: `game:GetService("ReplicatedStorage").CityPoint:Fire(${args.join(',')})`,
    });
  }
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
    if (active) aim(0, selecting);
    else aim(false);
  }
  for (const event of ['pointerenter', 'pointerleave']) canvas.addEventListener(event, preview);
  document.addEventListener('pointerlockchange', preview);
  window.addEventListener('blur', preview);
  window.addEventListener('focus', preview);
  function showSites() {
    clearPlan();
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
  function setSelecting(on) {
    if (on === selecting) return;
    if (on && (!connected || !ready()))
      return interview.report('Waiting for the local game to start.');
    if (on) {
      if (mode) setMode(0);
      resumePlay();
      if (narrow.matches) opened(false);
    }
    selecting = on;
    request++;
    picking = false;
    showSites();
    interview.selecting(on);
  }
  root.addEventListener('banana-select', ({ detail }) => setSelecting(detail));
  function setMode(next) {
    if (next && (selecting || interview.starting || interview.targeting)) return;
    if (next && interview.active) interview.leave();
    if (next && (!connected || !ready())) return notify('Waiting for the local game to start.');
    if (next) resumePlay();
    dismiss();
    if (pins || picking) send('clearPins');
    request++;
    picking = false;
    pins = 0;
    mode = next;
    root.classList.toggle('placing', !!mode);
    output.textContent = '';
    menu(false);
    showSites();
  }
  window.addEventListener(
    'keydown',
    (e) => {
      if (root.classList.contains('game-menu') || root.querySelector('#design-board[open]')) return;
      if (e.ctrlKey || e.altKey || e.metaKey || document.body.classList.contains('immersive'))
        return;
      const field = e.target.closest?.('input,textarea,select,[contenteditable]');
      if (!field && camera.keydown(e)) {
        e.preventDefault();
        e.stopImmediatePropagation();
        return;
      }
      if (e.repeat) return;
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
      if (e.key === 'Escape' && proposal) {
        e.preventDefault();
        e.stopImmediatePropagation();
        clearPlan();
        input.focus({ preventScroll: true });
        return;
      }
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
        if (interview.idle || (interview.starting && form.dataset.interview === 'idea'))
          document.activeElement.blur();
        else interview.leave();
        return;
      }
      if (e.key === 'Escape' && selected) {
        e.preventDefault();
        e.stopImmediatePropagation();
        dismiss();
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
        if (next === 1) setSelecting(!selecting);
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
      picking = true;
      output.textContent = '';
      showSites();
      const box = canvas.getBoundingClientRect();
      const [width, height] = viewport();
      const x = ((e.clientX - box.left) * width) / box.width;
      const y = ((e.clientY - box.top) * height) / box.height;
      const id = ++request;
      aim(id, x, y);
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
  function menu(show) {
    if (show) {
      clearPlan();
      output.textContent = '';
    }
    options.hidden = !show;
    find('[data-do=menu]').setAttribute('aria-expanded', String(show));
  }
  function render() {
    const builds = [...jobs.values()].reverse(),
      kept = builds.filter((j) => j.status === 'kept');
    const current = active();
    find('.builds').hidden = jobs.size === 0 && !paused;
    find('[data-do=active] span').textContent = current.length;
    find('[data-do=builds] span').textContent = kept.length;
    for (const b of root.querySelectorAll('nav button'))
      b.setAttribute('aria-pressed', String(b.dataset.do === tab));
    const roster = find('.roster');
    const focused = roster.contains(document.activeElement) ? document.activeElement.dataset : null;
    const row = (job) => {
      const button = document.createElement('button');
      button.dataset.do = 'select';
      button.dataset.id = job.id;
      button.setAttribute('aria-pressed', String(selected === job.id));
      button.innerHTML = icon(job.kind) + '<div><b></b>' + status(job) + '</div>';
      const heading = button.querySelector('b');
      heading.textContent = title(job);
      if (job.quest) {
        button.dataset.quest = job.quest;
        const ref = document.createElement('small');
        ref.className = 'reference';
        ref.textContent = job.quest;
        heading.before(ref);
        const ticket = quests.find(job.quest);
        if (ticket) heading.textContent = ticket.title;
        const progress = button.querySelector('small:last-child');
        if (ticket) progress.prepend(title(job) + ' / ');
      }
      return button;
    };
    roster.replaceChildren(...(tab === 'active' ? current : kept).map(row));
    if (focused)
      roster.querySelector('[data-id="' + focused.id + '"]')?.focus({ preventScroll: true });
    const busy = builds.filter((j) => j.status === 'building' && !j.paused && !paused).length;
    find('.controls').hidden = !paused && !builds.some((j) => j.status === 'building');
    find('.count').textContent = paused ? 'All paused' : busy + ' building';
    find('[data-do=all]').innerHTML = paused
      ? icon('play') + ' Resume all'
      : icon('pause') + ' Pause all';
    const j = jobs.get(selected);
    if (!j) return dismiss();
    const held = j.paused || paused;
    let actions;
    if (j.status === 'review') {
      actions =
        editing === j.id
          ? '<div class="replacements">' +
            choices('replace') +
            '</div><button data-do="back">Back</button>'
          : `<div class="actions"><button data-do="test">Test</button><button data-do="edit">Edit</button><button data-do="accept">Accept</button></div>
           <button data-do="remove">Reject build</button>`;
      if (typeof j.checked === 'boolean')
        actions += `<p role="status">${j.checked ? 'All parts verified' : 'Check failed'}</p>`;
    } else
      actions =
        j.status === 'kept'
          ? '<button data-do="remove">Remove build</button>'
          : `<div class="actions"><button data-do="${paused ? 'all' : held ? 'resume' : 'pause'}">${icon(held ? 'play' : 'pause')} ${paused ? 'Resume all' : held ? 'Resume' : 'Pause'}</button><button data-do="remove">Cancel</button></div>`;
    const focusAction = task.contains(document.activeElement)
      ? document.activeElement.dataset.do
      : null;
    task.innerHTML = `
   <div class="by"><b>${state(j)}</b><button data-do="close" aria-label="Close build details">${icon('close')}</button></div>
   <h2>${icon(j.kind)}${title(j)}</h2>
   <ol>${recipes[j.kind]
     .slice(1)
     .map(
       (text, k) =>
         `<li class="${k < j.step ? 'done' : k === j.step ? 'current' : ''}"><span>${k < j.step ? icon('check') : k + 1}</span>${text}</li>`,
     )
     .join('')}</ol>
   <div class="bar"><div style="width:${j.step * 25}%"></div></div>
   <div class="progress"><span>${j.step} of 4 steps</span>${j.step * 25}%</div>
   ${isSite(j.site) ? '<button data-do="teleport">Teleport</button>' : ''}
   ${actions}`;
    const quest = j.quest && quests.find(j.quest);
    if (quest) {
      const heading = task.querySelector('h2');
      heading.textContent = quest.title;
      const note = document.createElement('p');
      note.className = 'quest-note';
      note.textContent = quest.description;
      heading.after(note);
      const ref = document.createElement('small');
      ref.textContent = j.quest + ' / ' + title(j);
      heading.before(ref);
    }
    task.hidden = false;
    if (focusAction || focused) {
      const action = focusAction && task.querySelector('[data-do="' + focusAction + '"]');
      (action || task.querySelector('[data-do=close]')).focus({ preventScroll: true });
    }
  }
  root.addEventListener('click', (event) => {
    const button = event.target.closest('button[data-do]');
    if (!button) return;
    act(button.dataset);
  });
  function setBuild(value) {
    input.value = value;
    input.dispatchEvent(new Event('input', { bubbles: true }));
  }
  function act({ do: op, id, kind, sites }) {
    menu(op === 'menu' && options.hidden);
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
        dismiss();
        opened(root.classList.contains('folded'));
        return;
      case 'menu':
        return;
      case 'pick':
        setBuild(recipes[kind][0]);
        input.focus();
        return;
      case 'teleport': {
        const site = jobs.get(selected)?.site;
        if (isSite(site)) enterCamera(site);
        return;
      }
      case 'active':
      case 'builds':
        dismiss();
        if (tab !== op) slide(find('.roster'), op === 'builds' ? 14 : -14);
        tab = op;
        break;
      case 'all':
        send(paused ? 'resumeAll' : 'pauseAll');
        return;
      case 'select':
        clearPlan();
        selected = +id;
        editing = null;
        break;
      case 'close':
        dismiss();
        return;
      case 'edit':
        editing = selected;
        break;
      case 'back':
        editing = null;
        break;
      case 'replace':
        send('edit', selected + ' ' + kind);
        return;
      default:
        send(op, selected);
        return;
    }
    render();
  }
  find('form').onsubmit = (e) => {
    e.preventDefault();
    menu(false);
    if (interview.active) return interview.submit();
    if (proposal?.job) endReview();
    if (proposal) return;
    const prompt = input.value.trim();
    if (!prompt) return;
    sound('tap', true);
    if (!connected || !ready()) return notify('Waiting for the local game to start.');
    if (mode && pins !== mode)
      return notify('Choose ' + mode + ' location' + (mode === 1 ? '' : 's') + ' first.');
    const kinds = plan(prompt);
    if (!kinds.length && !mode) return interview.open();
    if (!kinds.length) return notify('Choose lights, a bench, a tree or a path.');
    if (mode === 1 && kinds.length > 1) return notify('Use Many for two builds.');
    if (mode === 2 && kinds.length === 1) kinds.push(kinds[0]);
    if (active().length + kinds.length > 2) return notify('Finish a build first.');
    dismiss();
    output.textContent = '';
    const text = input.value;
    const turn = ++nextTurn;
    setBuild('');
    proposal = { text, mode, kinds, turn };
    send(mode ? 'proposeAtPins' : 'propose', kinds.join(','), turn);
  };
  function confirmBuild() {
    const reviewed = proposal;
    if (!reviewed?.anchors || reviewed.slot !== reviewed.kinds.length || interview.active) return;
    input.focus({ preventScroll: true });
    if (input.value || mode !== reviewed.mode || pins !== mode || picking) return clearPlan();
    if (!connected || !ready() || active().length + reviewed.kinds.length > 2) {
      clearPlan();
      return notify(
        !connected || !ready() ? 'Waiting for the local game to start.' : 'Finish a build first.',
      );
    }
    endReview(false);
    const { turn } = reviewed;
    submitted.set(turn, { message: reviewed.text.trim(), sentAt: Date.now() });
    send(mode ? 'buildAtPins' : 'build', reviewed.kinds.join(','), turn);
    tab = 'active';
    output.textContent = '';
    if (!narrow.matches) opened(true);
  }
  root.addEventListener('keydown', (e) => {
    if (e.target.closest?.('#design-board')) return;
    if (e.key === 'Escape') {
      menu(false);
      input.blur();
    }
  });
  opened(!root.classList.contains('folded'));
  render();
  let identified = false;
  return (lines = []) => {
    let changed = false;
    for (const line of lines) {
      if (line === 'client Output CITY_MENU open' || line === 'client Output CITY_MENU closed') {
        root.classList.toggle('game-menu', line.endsWith(' open'));
        preview();
        continue;
      }
      const action = line.match(
        /^client Output CITY_WORKER (\d+) (\d+) ([12]) ([a-z-]+)(?: ([a-z]+))?$/,
      );
      if (action) {
        cardAction(+action[1], +action[2], +action[3], action[4], action[5]);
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
      const object = line.match(/^client Output CITY_OBJECT (\d+) (.+)$/);
      if (object) {
        if (selecting && picking && +object[1] === request) {
          setSelecting(false);
          interview.pick(object[2]);
        }
        continue;
      }
      const hit = line.match(/^client Output CITY_POINT (\d+) (.+)$/);
      if (hit && selecting && picking && +hit[1] === request) {
        picking = false;
        showSites();
        interview.report('Banana didn’t build this.');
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
      if (j.proposal) {
        if (proposal?.turn !== j.proposal) continue;
        if (proposal.kinds.length !== j.anchors.length) {
          clearPlan();
          notify('Couldn’t locate the builder.');
          continue;
        }
        proposal = { ...proposal, anchors: j.anchors, slot: 1 };
        send('showPlan', proposal.turn, proposal.slot);
        interview.review(proposal);
        continue;
      }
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
        if (j.turn && j.turn !== proposal?.turn && !submitted.has(j.turn)) continue;
        const original = submitted.get(j.turn);
        if (original && !input.value && !proposal) setBuild(original.message);
        submitted.delete(j.turn);
        if (starting) {
          starting = null;
          board?.buildError?.(j.error);
        }
        picking = false;
        showSites();
        notify(j.error);
        continue;
      }
      changed = true;
      if (!j.id) {
        if (!connected) {
          connected = true;
          const quest = location.hash.match(/^#quest=(CV-\d+)$/);
          if (quest) {
            history.replaceState(null, '', location.pathname + location.search);
            openQuests(quest[1]);
          }
        }
        paused = j.paused;
        for (const job of active()) showBuild(job);
        continue;
      }
      const before = jobs.get(j.id);
      if (j.status === 'removed') jobs.delete(j.id);
      else jobs.set(j.id, j);
      showBuild(j);
      if (proposal?.job?.id === j.id) {
        if (j.status === 'review') showResult(j);
        else {
          endReview();
          const next = active().find((item) => item.turn === j.turn && item.status === 'review');
          if (next) showResult(next);
        }
      } else if (
        !proposal &&
        j.status === 'review' &&
        before?.status === 'building' &&
        !selected &&
        !interview.active &&
        !input.value &&
        !mode &&
        !camera.active &&
        !models?.open &&
        !document.getElementById('ticket-board')?.open
      )
        showResult(j);
      if (j.quest && starting === j.quest) {
        starting = null;
        board?.planner.close();
        tab = 'active';
        opened(true);
      }
      if (j.quest && before?.status !== j.status) {
        try {
          saveOutcome(j);
        } catch {
          notify('Could not save the quest result.');
        }
      }
      if (!before || before.status !== j.status) {
        if (before && j.status === 'review') sound('ready');
        else if (j.status === 'kept') sound('done');
        else if (!before) sound('move');
      }

      if (selected === j.id && ['kept', 'removed'].includes(j.status)) {
        dismiss();
      }
    }
    if (proposal && (!ready() || (!proposal.job && active().length + proposal.kinds.length > 2)))
      clearPlan();
    if (changed) {
      render();
      board?.refresh?.();
    }
  };
}
