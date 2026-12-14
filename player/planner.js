import { feedback, slide } from './feedback.js';
import { buildTicket, changedBoard, connectBoard, nickname, saveOutcome } from './ticket-model.js';

function moveComposer(root, onImmersive) {
  const bar = root.querySelector('form'),
    grip = bar.querySelector('.emblem');
  const restore = document.createElement('button');
  restore.id = 'return-editor';
  restore.textContent = 'Show editor / Esc';
  restore.type = 'button';
  document.body.append(restore);
  const clamp = (v, lo, hi) => Math.min(Math.max(lo, v), Math.max(lo, hi));
  let xy, drag;
  function position(x, y) {
    const w = bar.offsetWidth,
      h = bar.offsetHeight;
    if (!w || !h) return;
    const left = clamp(x, 10, innerWidth - w - 10),
      top = clamp(y, 24, innerHeight - h - 12);
    Object.assign(bar.style, { left: left + 'px', top: top + 'px', right: 'auto', bottom: 'auto' });
    bar.classList.toggle('below', top < 165);
    xy = [left, top];
  }
  function reset() {
    xy = null;
    for (const key of ['left', 'top', 'right', 'bottom']) bar.style[key] = '';
    bar.classList.remove('below');
  }
  function fit() {
    if (xy) position(...xy);
  }
  const observer = new ResizeObserver(fit);
  observer.observe(bar);
  window.addEventListener('resize', fit);
  bar.addEventListener('pointerdown', (e) => {
    if (
      !e.isPrimary ||
      e.button !== 0 ||
      (!grip.contains(e.target) && e.target.closest('button,select,input,output,.options'))
    )
      return;
    const bounds = bar.getBoundingClientRect();
    drag = { id: e.pointerId, dx: e.clientX - bounds.left, dy: e.clientY - bounds.top };
    (grip.contains(e.target) ? grip : bar).setPointerCapture(e.pointerId);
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
  grip.ondblclick = reset;
  grip.onkeydown = (e) => {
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
  };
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
      if (e.repeat || e.metaKey || e.ctrlKey || e.altKey) return;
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
const recipes = {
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
const names = ['Alma', 'Pip', 'Reef'];
const ownerOf = (job) => job.reviewer ?? job.worker;
const anchorOf = (job) => (job.status === 'review' ? ownerOf(job) : job.worker);
const paths = {
  edit: 'M4 16l-1 5 5-1L21 7l-4-4L4 16zm10-10 4 4',
  trash: 'M4 7h16M9 7V4h6v3M6 7l1 14h10l1-14M10 11v6m4-6v6',
  test: 'M9 3h6M10 3v7L4 19q-1 2 2 2h12q3 0 2-2l-6-9V3M7 15h10',
  tickets: 'M3 5h18v14H3zM9 5v14m6-14v14',
  close: 'M6 6l12 12M6 18L18 6',
  left: 'M14 6l-6 6 6 6',
  right: 'M10 6l6 6-6 6',
  play: 'M7 5l11 7L7 19Z',
  pause: 'M9 6v12m6-12v12',
  check: 'M4 12l5 5L20 6',
  send: 'M5 12h14m-6-6 6 6-6 6',
  plus: 'M12 5v14M5 12h14',
  layers: 'M2 7l10-5 10 5-10 5zM2 12l10 5 10-5M2 17l10 5 10-5',
  lights: 'M5 4h14M12 4v16M9 20h6M5 7h3m8 0h3',
  bench: 'M4 14h16M6 14v6m12-6v6M5 5h14v5H5zM8 10v4m8-4v4',
  tree: 'M12 21v-5m-6 0a4 4 0 0 1 0-8 6 6 0 1 1 12 0 4 4 0 0 1 0 8z',
  path: 'M8 3 3 21M16 3l5 18M12 5v2m0 4v2m0 4v2',
  spark: 'M9 5c0 6-2 8-7 9 5 1 7 2 7 8 1-6 3-7 8-8-5-1-7-3-8-9zM18 2v7m-3.5-3.5h7',
  pin: 'M12 22S4 14 4 9a8 8 0 0 1 16 0c0 5-8 13-8 13zm0-10a3 3 0 1 0 0-6 3 3 0 0 0 0 6',
};
const icon = (id) =>
  `<svg aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="${id === 'pause' ? 3.6 : 1.9}" stroke-linecap="round" stroke-linejoin="round"><path d="${paths[id]}"/></svg>`;
const mark = '<img src="./banana.svg" alt="" width="22" height="22" draggable="false">';
const portrait = (i) => `<svg class="portrait b${i}" aria-hidden="true" viewBox="0 0 40 40">
 <path fill="#203148" d="M3 39v-8l8-5h18l8 5v8z"/>
 <path fill="${i === 1 ? '#ff792a' : i === 2 ? '#7aacff' : '#6894c9'}" d="M9 39V27h22v12z"/>
 <path stroke="#faf8db" stroke-width="3" d="M14 29v10m12-10v10"/>
 <rect x="9" y="10" width="22" height="19" rx="6" fill="${i === 1 ? '#ca895b' : i === 2 ? '#ffcf9c' : '#e0a67d'}"/>
 <path stroke="#302522" stroke-width="2" stroke-linecap="round" d="M15 18v2m10-2v2m-8 4q3 3 6 0" fill="none"/>
 <rect x="9" y="16" width="22" height="6" rx="3" fill="#203148"/><path stroke="${i === 1 ? '#78ffff' : '#96d6fa'}" stroke-width="3" d="M12 19h6m4 0h6"/>
 <path fill="${i ? '#ffbb27' : '#f8faff'}" d="M6 13C7 4 13 2 20 2s13 2 14 11l3 1v2H3v-2z"/>
 <path fill="none" stroke="${i ? '#e48a0e' : '#a8c9e3'}" stroke-width="2.4" d="M20 2v9M6 13h28"/>
</svg>`;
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
      [1, 2].includes(item.worker) &&
      (item.reviewer === undefined || item.reviewer === 0 || item.reviewer === item.worker) &&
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

export function attach(api) {
  return {
    read: planner(api),
    batch: () => (document.getElementById('ticket-board')?.open ? 4 : 1),
  };
}
function planner({
  worker,
  ready,
  fire,
  canvas,
  audio,
  viewport = () => [canvas.width, canvas.height],
}) {
  const root = document.createElement('div');
  root.id = 'planner';
  root.classList.toggle('folded', matchMedia('(max-width: 920px)').matches);
  root.innerHTML = `
  <aside aria-label="Banana planner">
   <header>${mark}<strong>Banana</strong><span title="Builds reset on reload">Local</span><button class="sound" type="button"></button></header>
   <section class="project">
    <h2>BananaEngine <button type="button" class="tickets">${icon('tickets')}Quests</button></h2>
   </section>
   <section class="crew">
    <nav><button data-do="workers">Workers <span>2</span></button><button data-do="builds">Builds <span>0</span></button></nav>
    <div class="roster"></div>
    <section class="task" aria-label="Selected build" hidden></section>
    <div class="controls">
     <div class="architect">${portrait(0)}<div><b title="Architect">Pixel</b><small class="count"></small></div></div>
     <button data-do="all"></button>
    </div>
   </section>
   <footer hidden><div>${portrait(0)}</div><div><b></b><small></small></div></footer>
  </aside>
  <button data-do="toggle" aria-label="Toggle planner"></button>
  <section class="overhead" hidden></section>
  <form aria-label="Assign a build">
   <output role="status"></output>
   <div class="agent-feed" hidden>
    <button type="button" aria-expanded="true" aria-controls="agent-steps">${icon('spark')}<span role="status"></span>${icon('right')}</button>
    <div id="agent-steps" role="list" aria-label="Model activity"></div>
   </div>
   <div class="prompt"><button type="button" class="emblem" aria-label="Move command bar" title="Drag to move / Double-click to reset / Arrow keys to adjust">${mark}</button><input aria-label="Build command" placeholder="Build a bench and a tree…" maxlength="100" autocomplete="off"><button class="go" aria-label="Assign build">${icon('send')}</button></div>
   <div class="sites" hidden><span role="status"></span><button type="button" data-do="clear">Clear</button></div>
   <div class="tools"><div class="modes">
    <button type="button" data-do="point" data-sites="1" aria-pressed="false" title="Choose one location (Q)">${icon('pin')} Point <kbd>Q</kbd></button>
    <button type="button" data-do="many" data-sites="2" aria-pressed="false" title="Choose two locations (M)">${icon('layers')} Many <kbd>M</kbd></button>
   </div><button type="button" data-do="menu" aria-label="Builds" title="Builds" aria-expanded="false">${icon('plus')}</button>
    <button type="button" class="ai" aria-pressed="false" title="Pixel / On-device AI">AI</button>
   <button class="immerse" type="button" title="Immersive mode / F8. Esc to return" aria-label="Hide editor (F8)"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M3 9V3h6m6 0h6v6m0 6v6h-6m-6 0H3v-6"/></svg></button><select aria-label="Assign to"><option value="0">Auto assign</option><option value="1">Pip</option><option value="2">Bubbles</option></select>
   </div>
   <div class="options" hidden></div>
  </form>`;
  document.body.append(root);
  moveComposer(root, (on) => {
    if (on) dismiss();
    if (on && mode) setMode(0);
    if (connected) syncMotion();
  });
  const find = (s) => root.querySelector(s);
  const input = find('input'),
    select = find('select'),
    task = find('.task'),
    options = find('.options'),
    output = find('output');
  const reducedMotion = matchMedia('(prefers-reduced-motion: reduce)');
  const syncMotion = () =>
    worker.postMessage({
      server: false,
      script:
        'game.Players.LocalPlayer:SetAttribute("BananaReducedMotion",' +
        reducedMotion.matches +
        ');game.Players.LocalPlayer:SetAttribute("EditorHidden",' +
        document.body.classList.contains('immersive') +
        ')',
    });
  const sound = feedback(find('.sound'), audio);
  root.addEventListener(
    'click',
    (e) => {
      if (e.target.closest('button:not(.sound),select')) sound('tap', true);
    },
    true,
  );
  const jobs = new Map();
  let board, starting;
  function openQuests(questId) {
    dismiss();
    const dialog = document.createElement('dialog');
    dialog.id = 'ticket-board';
    dialog.setAttribute('aria-label', 'BananaEngine quests');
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
    board.title = 'Quests';
    board.planner = {
      sound,
      questId,
      send,
      close,
      tickets: () =>
        [...jobs.values()].map((j) => buildTicket(j, recipes[j.kind], names[ownerOf(j)], paused)),
      start: ({ id, kind, owner }) => {
        if (!ready() || !connected) return 'The world is still loading. Try again in a moment.';
        if (starting || pending) return 'A build is already starting.';
        if (!/^CV-\d+$/.test(id) || !Object.hasOwn(recipes, kind))
          return 'Pick something to build first.';
        const chosen = names.indexOf(owner);
        const worker = (chosen > 0 ? [chosen] : [1, 2]).find((i) => !active(i));
        if (!worker)
          return chosen > 0
            ? 'That builder is busy. Pick Anyone to use a free builder.'
            : 'Both builders are busy. Finish a build first.';
        // The board saves edits before it sends a start request.
        quests.load();
        starting = id;
        send('quest', worker + ' ' + kind + ' ' + id + (chosen === 0 ? ' architect' : ''));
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
  let selected,
    tab = 'workers',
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
  const active = (i) => [...jobs.values()].find((j) => j.worker === i && j.status !== 'kept');
  const state = (j) =>
    !j
      ? 'Available'
      : j.status === 'kept'
        ? 'Accepted'
        : j.status === 'review'
          ? 'Ready'
          : paused || j.paused
            ? 'Paused'
            : j.activity || 'Building';
  const title = (j) => recipes[j.kind][0];
  const status = (j) =>
    `<small class="${j?.status || 'idle'}">${state(j)}${j?.status === 'building' ? ' / ' + j.step * 25 + '%' : ''}</small>`;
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
  function send(op, value = '') {
    if (!ready() || !connected) return notify('Waiting for the local game to start.');
    fire('CityPlanner', op, String(value));
  }
  const strip = find('.sites');
  let mode = 0,
    pins = 0,
    request = 0,
    picking = false;
  const anchors = new Map();
  let pinned = false,
    leaveTimer;
  function anchor(i) {
    const coords = anchors.get(i);
    if (!coords) return;
    const [x, y, feet, badge] = coords,
      rect = canvas.getBoundingClientRect();
    // Crew positions and camera rays use the game's viewport, even on a denser canvas.
    const [width, height] = viewport();
    const sx = rect.width / width,
      sy = rect.height / height;
    return {
      x: rect.left + x * sx,
      y: rect.top + y * sy,
      bottom: rect.top + feet * sy,
      badge: rect.top + badge * sy,
      r: Math.max(10, Math.abs(feet - y) * sy * 0.43),
      scale: sx,
    };
  }
  function dismiss() {
    enter();
    if (task.dataset.waiting) {
      delete task.dataset.waiting;
      output.textContent = '';
    }
    pinned = false;
    selected = editing = null;
    const returnFocus =
      task.contains(document.activeElement) || panel.contains(document.activeElement);
    hideCard();
    task.hidden = true;
    if (task.firstChild) task.replaceChildren();
    const row = find('.roster [aria-pressed=true]');
    row?.setAttribute('aria-pressed', 'false');
    if (returnFocus) row?.focus({ preventScroll: true });
  }
  // The world provides projected head positions. Keep text, focus and hit targets
  // on the same CSS pixel grid as the prompt, independent of render resolution.
  const panel = find('.overhead');
  const badges = names.map((_name, i) => {
    const badge = document.createElement('button');
    badge.className = 'nameplate';
    badge.hidden = true;
    badge.innerHTML = portrait(i) + '<span></span>' + icon('right');
    root.prepend(badge);
    return badge;
  });
  function updateBadges() {
    for (const [i, badge] of badges.entries()) {
      const name = nickname(names[i]);
      const job = [...jobs.values()].find((j) => j.status !== 'kept' && anchorOf(j) === i);
      const review = job?.status === 'review';
      badge.disabled = !job;
      badge.dataset.id = job?.id || '';
      badge.dataset.do = 'inspect';
      badge.classList.toggle('ready', review);
      const label = review ? 'Review' : name;
      badge.querySelector('span').textContent = label;
      badge.title = job
        ? name + ' · ' + (quests.find(job.quest)?.title || title(job)) + ' · ' + state(job)
        : name;
      badge.setAttribute('aria-label', badge.title);
      badge.style.setProperty(
        '--progress',
        job?.status === 'building' ? job.step * 25 + '%' : '0%',
      );
      badge.classList.toggle('working', job?.status === 'building');
    }
  }
  function placeBadge(i) {
    const a = anchor(i),
      badge = badges[i];
    badge.hidden = !a || panel.dataset.index === String(i);
    if (badge.hidden) return;
    badge.style.left = Math.round(a.x) + 'px';
    badge.style.top = Math.round(Math.min(a.badge, a.y - 40)) + 'px';
  }
  let cardKey, highlight;
  function selectModel(owner, height) {
    const args = owner + ',' + height;
    if (highlight === args) return;
    highlight = args;
    worker.postMessage({
      server: false,
      script: 'game.Players.LocalPlayer.PlayerGui.CrewDetails:Fire(' + args + ')',
    });
  }
  function hideCard() {
    if (panel.hidden) return;
    const index = Number(panel.dataset.index);
    panel.hidden = true;
    delete panel.dataset.index;
    cardKey = null;
    panel.replaceChildren();
    root.classList.remove('review-clear');
    selectModel(-1, 0);
    placeBadge(index);
  }
  function fillCard(job, owner) {
    const ticket = job.quest && quests.find(job.quest);
    const heading = ticket?.title || title(job);
    const edit = editing === job.id,
      review = job.status === 'review';
    const key = JSON.stringify([
      job.id,
      owner,
      edit,
      heading,
      ticket?.description,
      job.step,
      state(job),
      job.checked,
    ]);
    if (key === cardKey) return;
    cardKey = key;
    const focus = panel.contains(document.activeElement) && document.activeElement.dataset.do;
    const expanded =
      panel.dataset.job === String(job.id) && !!panel.querySelector('[aria-expanded=true]');
    panel.dataset.job = job.id;
    panel.dataset.owner = nickname(names[owner]);
    panel.setAttribute('aria-label', panel.dataset.owner + ' · ' + state(job));
    const verified = job.checked === true;
    const hold = paused || job.paused;
    const controls = review
      ? `<button data-do="test" title="Test parts" aria-live="polite">${icon(verified ? 'check' : 'test')}${verified ? 'Passed' : job.checked === false ? 'Retry' : 'Test'}</button>
         <button data-do="edit">${icon('edit')}Edit</button>
         <button data-do="accept">${icon('check')}Accept</button>`
      : `<button data-do="${paused ? 'all' : hold ? 'resume' : 'pause'}">${icon(hold ? 'play' : 'pause')}${paused ? 'Resume all' : hold ? 'Resume' : 'Pause'}</button>
         <button data-do="remove">Cancel</button><small>${job.step * 25}%</small>`;
    panel.innerHTML =
      `<div class="prompt">${portrait(owner)}
      ${edit ? '<b>Replace build</b>' : '<button data-do="details" aria-controls="plan-notes" aria-expanded="' + expanded + '"><span></span>' + icon('right') + '</button>'}
      <button data-do="${edit ? 'back' : 'close'}" aria-label="${edit ? 'Back' : 'Close'}">${icon(edit ? 'left' : 'close')}</button>
    </div>` +
      (edit
        ? '<div class="replacements">' + choices('replace') + '</div>'
        : `<div id="plan-notes" ${expanded ? '' : 'hidden'}>
      <p></p>
      ${recipes[job.kind]
        .slice(1)
        .map(
          (text, i) => '<div>' + (i < job.step ? icon('check') : icon('right')) + text + '</div>',
        )
        .join('')}
      ${review ? '<button data-do="remove">' + icon('trash') + 'Reject build</button>' : ''}
    </div>
    <div class="tools">${controls}</div>`);
    if (!edit) {
      const text = panel.querySelector('[data-do=details] span');
      text.textContent = heading;
      text.parentElement.title = heading + ' · Plan details';
      const note = panel.querySelector('p');
      note.textContent = ticket?.description || '';
      note.hidden = !note.textContent;
      panel.querySelector('[data-do=test]')?.classList.toggle('passed', verified);
    }
    if (focus)
      (
        panel.querySelector('[data-do="' + focus + '"]') ||
        panel.querySelector(edit ? '[data-do=back]' : '[data-do=edit]')
      )?.focus({ preventScroll: true });
  }
  function positionTask() {
    const job = jobs.get(selected);
    if (!job) return dismiss();
    const review = job.status === 'review';
    const owner = anchorOf(job);
    const a = job.status !== 'kept' && !(pinned && job.quest && !review) && anchor(owner);
    if (!a || a.y < 148 || a.x < 0 || a.x > innerWidth) {
      hideCard();
      if (!pinned) return dismiss();
      if (review) {
        task.hidden = true;
        if (task.dataset.waiting !== String(job.id)) {
          task.dataset.waiting = job.id;
          notify('Look toward ' + nickname(names[owner]) + ' to review the plan.');
        }
        return;
      }
      if (root.classList.contains('folded')) opened(true);
      task.hidden = false;
      return;
    }
    task.hidden = true;
    if (task.dataset.waiting) {
      delete task.dataset.waiting;
      output.textContent = '';
    }
    if (panel.dataset.index !== String(owner)) {
      hideCard();
      panel.dataset.index = owner;
      panel.hidden = false;
      placeBadge(owner);
    }
    fillCard(job, owner);
    const bottom = Math.round(a.y - Math.max(34, a.r * 0.54));
    panel.style.maxHeight = bottom - 8 + 'px';
    panel.dataset.headX = a.x;
    panel.dataset.headY = a.y;
    const left = Math.round(
      Math.max(8, Math.min(a.x - panel.offsetWidth / 2, innerWidth - panel.offsetWidth - 8)),
    );
    panel.style.left = left + 'px';
    panel.style.bottom = innerHeight - bottom + 'px';
    root.classList.toggle('review-clear', left < find('aside').getBoundingClientRect().right);
    selectModel(owner, Math.round((a.y - bottom + panel.offsetHeight) / a.scale));
  }
  function underPointer(e) {
    if (mode || document.pointerLockElement || document.body.classList.contains('immersive'))
      return;
    for (const i of [1, 2]) {
      const job = active(i);
      if (!job) continue;
      const a = anchor(anchorOf(job));
      if (!a) continue;
      const reviewing = job.status === 'review';
      const other = active(3 - i);
      const paired =
        reviewing && anchorOf(job) === 0 && other?.status === 'review' && anchorOf(other) === 0;
      if (paired && (i === 1 ? e.clientX > a.x : e.clientX <= a.x)) continue;
      const dx = Math.abs(e.clientX - a.x);
      if (
        (dx < a.r && e.clientY >= a.y - a.r * 0.6 && e.clientY <= a.bottom) ||
        (reviewing &&
          dx < a.r * (paired ? 1.8 : 1) &&
          e.clientY < a.badge &&
          e.clientY > a.badge - a.r * 2.6)
      )
        return job;
    }
  }
  function leave() {
    if (!pinned && selected && !leaveTimer)
      leaveTimer = setTimeout(() => {
        leaveTimer = null;
        if (!pinned && ![panel, task].some((el) => el.contains(document.activeElement))) dismiss();
      }, 320);
  }
  function enter() {
    clearTimeout(leaveTimer);
    leaveTimer = null;
  }
  panel.addEventListener('pointerenter', enter);
  panel.addEventListener('pointerleave', leave);
  panel.addEventListener('focusout', leave);
  task.addEventListener('pointerenter', enter);
  task.addEventListener('pointerleave', leave);
  task.addEventListener('focusout', leave);
  canvas.addEventListener('pointerleave', leave);
  canvas.addEventListener('pointermove', (e) => {
    if (pinned || e.buttons || e.pointerType === 'touch') return;
    const j = underPointer(e);
    if (!j) return leave();
    // Keep the first tap on a miniature from landing on an action it just opened.
    if (j.status === 'review' && e.clientY < anchor(anchorOf(j)).badge - 18) return leave();
    enter();
    if (selected !== j.id) {
      selected = j.id;
      editing = null;
      render();
    }
  });
  canvas.addEventListener('click', (e) => {
    const j = underPointer(e);
    if (!j) return dismiss();
    sound('tap', true);
    enter();
    pinned = true;
    selected = j.id;
    editing = null;
    render();
  });
  new ResizeObserver(() => {
    for (const i of badges.keys()) placeBadge(i);
    if (selected) positionTask();
  }).observe(canvas);
  function showSites() {
    canvas.classList.toggle('pointing', mode > pins);
    for (const b of root.querySelectorAll('[data-sites]'))
      b.setAttribute('aria-pressed', String(mode === +b.dataset.sites));
    strip.hidden = !mode;
    strip.querySelector('span').textContent = picking
      ? 'Checking surface…'
      : pins === mode
        ? pins === 2
          ? '2 points / One build per point'
          : '1 point selected'
        : 'Click a surface / ' + pins + '/' + mode;
  }
  function setMode(next) {
    if (next && (!connected || !ready())) return notify('Waiting for the local game to start.');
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
      if (
        e.ctrlKey ||
        e.altKey ||
        e.metaKey ||
        e.repeat ||
        document.body.classList.contains('immersive')
      )
        return;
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
      if (e.target.closest?.('input,textarea,select,[contenteditable]')) return;
      const next = { KeyQ: 1, KeyM: 2 }[e.code];
      if (!next) return;
      e.preventDefault();
      e.stopImmediatePropagation();
      setMode(mode === next ? 0 : next);
    },
    true,
  );
  let captured;
  canvas.addEventListener(
    'pointerdown',
    (e) => {
      if (!e.isPrimary || e.button !== 0 || mode <= pins || document.pointerLockElement) return;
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
      const x = Math.round(((e.clientX - box.left) * width) / box.width);
      const y = Math.round(((e.clientY - box.top) * height) / box.height);
      const id = ++request;
      // Cast on the client that owns this camera, in viewport coordinates.
      worker.postMessage({
        server: false,
        script: `
   local ray=workspace.CurrentCamera:ViewportPointToRay(${x},${y})
   local params=RaycastParams.new()
   local ignore={}
   for _,p in game.Players:GetPlayers() do if p.Character then table.insert(ignore,p.Character) end end
   params.FilterDescendantsInstances=ignore
   local hit=workspace:Raycast(ray.Origin,ray.Direction*1000,params)
   print("CITY_POINT ${id} "..(hit and hit.Normal.Y>=0.85 and string.format("%.4f %.4f %.4f",hit.Position.X,hit.Position.Y,hit.Position.Z) or "miss"))
  `,
      });
      setTimeout(() => {
        if (request === id && picking) {
          request++;
          picking = false;
          showSites();
          notify('Try another surface.');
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
    toggle.innerHTML = expand ? icon('left') : mark + icon('right');
    toggle.setAttribute('aria-expanded', String(expand));
  }
  function menu(show) {
    if (show) output.textContent = '';
    options.hidden = !show;
    find('[data-do=menu]').setAttribute('aria-expanded', String(show));
  }
  function render() {
    const builds = [...jobs.values()].reverse(),
      kept = builds.filter((j) => j.status === 'kept');
    updateBadges();
    const waiting = builds.filter((j) => j.status === 'review').length;
    find('.tickets').innerHTML = icon('tickets') + 'Quests' + (waiting ? ' · ' + waiting : '');
    find('[data-do=builds] span').textContent = kept.length;
    for (const b of root.querySelectorAll('nav button'))
      b.setAttribute('aria-pressed', String(b.dataset.do === tab));
    const roster = find('.roster');
    const focused = roster.contains(document.activeElement) ? document.activeElement.dataset : null;
    const row = (i, job) => {
      const name = nickname(names[i]);
      const button = document.createElement('button');
      button.dataset.do = 'select';
      button.dataset.index = i;
      button.dataset.id = job?.id || 0;
      button.setAttribute('aria-pressed', String(!!job && selected === job.id));
      button.innerHTML =
        portrait(i) +
        '<div><b></b>' +
        status(job) +
        '</div>' +
        (job ? '<span>' + name + '</span>' : icon('plus'));
      const heading = button.querySelector('b');
      heading.textContent = job ? title(job) : name;
      if (job?.quest) {
        button.dataset.quest = job.quest;
        button.lastElementChild.remove();
        const owner = document.createElement('small');
        owner.className = 'owner';
        owner.textContent = nickname(names[anchorOf(job)]) + ' · ' + job.quest;
        heading.before(owner);
        const ticket = quests.find(job.quest);
        if (ticket) heading.textContent = ticket.title;
        const progress = button.querySelector('small:last-child');
        if (ticket) progress.prepend(title(job) + ' · ');
      }
      return button;
    };
    if (tab === 'workers') {
      roster.replaceChildren();
      for (const i of [1, 2]) roster.append(row(i, active(i)));
    } else if (kept.length) roster.replaceChildren(...kept.map((j) => row(j.worker, j)));
    else roster.innerHTML = '<p>Accepted builds appear here.</p>';
    if (focused) {
      const key = tab === 'workers' ? 'index' : 'id';
      roster
        .querySelector('[data-' + key + '="' + focused[key] + '"]')
        ?.focus({ preventScroll: true });
    }
    if (!stream)
      input.placeholder =
        active(1) || active(2) ? 'Build a park bench…' : 'Build a bench and a tree…';
    const busy = builds.filter((j) => j.status === 'building' && !j.paused && !paused).length;
    find('.controls').hidden = !paused && !builds.some((j) => j.status === 'building');
    find('.count').textContent = paused ? 'Workers paused' : busy + ' of 2 building';
    find('[data-do=all]').innerHTML = paused
      ? icon('play') + ' Resume all'
      : icon('pause') + ' Pause all';
    const j = jobs.get(selected);
    if (!j) return dismiss();
    if (j.status === 'review') {
      if (task.firstChild) task.replaceChildren();
      positionTask();
      return;
    }
    const held = j.paused || paused;
    const actions =
      j.status === 'kept'
        ? '<button data-do="remove">Remove build</button>'
        : `<div class="actions"><button data-do="${paused ? 'all' : held ? 'resume' : 'pause'}">${icon(held ? 'play' : 'pause')} ${paused ? 'Resume all' : held ? 'Resume' : 'Pause'}</button><button data-do="remove">Cancel</button></div>`;
    const focusAction = task.contains(document.activeElement)
      ? document.activeElement.dataset.do
      : null;
    task.innerHTML = `
   <div class="by">${portrait(j.worker)}<div><b>${nickname(names[j.worker])}</b><small>${state(j)}</small></div><button data-do="close" aria-label="Close build details">${icon('close')}</button></div>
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
      ref.textContent = j.quest + ' · ' + title(j);
      heading.before(ref);
    }
    positionTask();
    if (!task.hidden && (focusAction || focused)) {
      const action = focusAction && task.querySelector('[data-do="' + focusAction + '"]');
      (action || task.querySelector('[data-do=close]')).focus({ preventScroll: true });
    }
  }
  root.addEventListener('click', (event) => {
    const button = event.target.closest('button[data-do]');
    if (!button) return;
    act(button.dataset);
  });
  function act({ do: op, index, id, kind, sites }) {
    menu(op === 'menu' && options.hidden);
    switch (op) {
      case 'clear':
        setMode(0);
        return;
      case 'point':
      case 'many':
        setMode(mode === +sites ? 0 : +sites);
        return;
      case 'toggle':
        dismiss();
        opened(root.classList.contains('folded'));
        return;
      case 'menu':
        return;
      case 'pick':
        input.value = recipes[kind][0];
        input.focus();
        return;
      case 'workers':
      case 'builds':
        dismiss();
        if (tab !== op) slide(find('.roster'), op === 'builds' ? 14 : -14);
        tab = op;
        break;
      case 'all':
        send(paused ? 'resumeAll' : 'pauseAll');
        return;
      case 'details': {
        const notes = panel.querySelector('#plan-notes');
        notes.hidden = !notes.hidden;
        panel
          .querySelector('[data-do=details]')
          .setAttribute('aria-expanded', String(!notes.hidden));
        pinned = true;
        positionTask();
        return;
      }
      case 'inspect':
      case 'select':
        if (+id) {
          enter();
          pinned = true;
          selected = +id;
          editing = null;
        } else {
          select.value = index;
          input.focus();
          menu(true);
          return;
        }
        break;
      case 'close':
        dismiss();
        return;
      case 'edit':
        pinned = true;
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
  const ai = find('.ai'),
    summary = find('footer b'),
    detail = find('footer small');
  const feed = find('.agent-feed'),
    expand = find('.agent-feed button'),
    headline = find('.agent-feed span'),
    steps = find('#agent-steps');
  expand.onclick = () => {
    steps.hidden = !steps.hidden;
    expand.setAttribute('aria-expanded', String(!steps.hidden));
  };
  function showActivity(calls = [], message = '') {
    const current = calls.filter((c) => c.current).reverse();
    const running = current.filter((c) => c.actual === undefined);
    const failed = current.some((c) => c.ok === false);
    feed.classList.toggle('running', !message && !!running.length);
    headline.textContent =
      message ||
      (running.length
        ? running.map((c) => nickname(c.role)).join(' + ') +
          (running[0].role === 'Alma' ? ' / Planning…' : ' / Choosing recipes…')
        : failed
          ? 'Plan incomplete'
          : current.length
            ? 'Latest plan'
            : 'On-device AI / Ready');
    expand.disabled = !current.length;
    steps.replaceChildren();
    for (const c of current) {
      const row = document.createElement('div');
      row.setAttribute('role', 'listitem');
      row.className = c.actual === undefined ? 'working' : c.ok ? 'done' : 'failed';
      row.innerHTML =
        portrait(Math.max(0, names.indexOf(c.role))) +
        '<div><b></b><small></small></div><span></span>';
      const result =
        c.actual === undefined
          ? c.role === 'Alma'
            ? 'Splitting request…'
            : 'Choosing recipe…'
          : !c.ok
            ? 'No result'
            : c.role === 'Alma'
              ? c.count + ' order' + (c.count === 1 ? '' : 's')
              : recipes[c.recipe]?.[0];
      row.querySelector('b').textContent = nickname(c.role) + ' / ' + result;
      const order = row.querySelector('small');
      order.textContent = c.order || '';
      order.title = order.textContent;
      row.querySelector('span').textContent = c.ms == null ? '…' : c.ms + ' ms';
      steps.append(row);
    }
  }
  let stream, pending;
  ai.onclick = () => {
    if (stream) {
      stream.close();
      stream = null;
      feed.hidden = true;
      steps.replaceChildren();
      pending?.abort();
      ai.setAttribute('aria-pressed', 'false');
      find('footer').hidden = true;
      input.placeholder = 'Build a bench and a tree…';
      return;
    }
    ai.setAttribute('aria-pressed', 'true');
    input.placeholder = 'Ask Pixel what to build…';
    find('footer').hidden = false;
    summary.textContent = 'Pixel / On device';
    detail.textContent = 'Connecting…';
    feed.hidden = false;
    showActivity([], 'Connecting to AI…');
    stream = new EventSource('/api/hud');
    stream.onerror = () => {
      detail.textContent = 'Turn AI off for local builds';
      showActivity([], 'AI offline');
    };
    stream.onmessage = (e) => {
      const hud = JSON.parse(e.data);
      showActivity(hud?.calls, hud?.killed ? 'AI stopped' : '');
      const running = hud?.calls
        .filter((c) => c.current && c.actual === undefined)
        .map((c) => nickname(c.role));
      const last = hud?.calls[0];
      summary.textContent = hud?.killed
        ? 'AI stopped'
        : running?.length
          ? running.join(' + ') + ' / Planning'
          : 'Pixel / On device';
      detail.textContent =
        '$' +
        ((hud?.spent || 0) / 1e6).toFixed(2) +
        ' / $5' +
        (last?.ms != null ? ' / ' + nickname(last.role) + ' ' + last.ms + ' ms' : '');
    };
  };
  const available = () => (+select.value ? [+select.value] : [1, 2]).filter((i) => !active(i));
  find('form').onsubmit = async (e) => {
    e.preventDefault();
    menu(false);
    if (pending) return;
    const prompt = input.value.trim();
    if (prompt) sound('tap', true);
    if (!prompt) return menu(true);
    if (!connected || !ready()) return notify('Waiting for the local game to start.');
    if (mode && pins !== mode)
      return notify('Choose ' + mode + ' location' + (mode === 1 ? '' : 's') + ' first.');
    const slots = available();
    if (!slots.length || (mode === 2 && slots.length < 2))
      return notify('Free a builder or select Auto assign.');
    let kinds;
    if (stream) {
      const snapshot = [mode, pins, request, select.value, input.value];
      pending = new AbortController();
      find('.go').disabled = true;
      showActivity([], 'Requesting a plan…');
      try {
        const reply = await fetch('/api/turn', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ prompt, slots, sites: mode }),
          signal: AbortSignal.any([pending.signal, AbortSignal.timeout(60000)]),
        });
        if (reply.status === 422) {
          headline.textContent = 'More builders or locations needed';
          return notify('Choose enough free builders and locations.');
        }
        if (!reply.ok) throw Error();
        const plan = await reply.json();
        if (!plan || typeof plan !== 'object' || !Object.hasOwn(plan, 'kinds'))
          throw Error('Invalid plan');
        kinds = plan.kinds;
        if (
          !Array.isArray(kinds) ||
          !kinds.length ||
          kinds.length > 2 ||
          !kinds.every((k) => typeof k === 'string' && Object.hasOwn(recipes, k))
        )
          throw Error();
        if (
          pending.signal.aborted ||
          !connected ||
          !ready() ||
          snapshot.some((v, i) => v !== [mode, pins, request, select.value, input.value][i]) ||
          slots.slice(0, kinds.length).some((i) => active(i))
        )
          return notify('Plan changed. Submit again.');
      } catch {
        if (!pending.signal.aborted) {
          feed.classList.remove('running');
          headline.textContent = 'Plan unavailable';
        }
        return notify(
          pending.signal.aborted
            ? 'Plan cancelled.'
            : 'No plan applied. Try a different request or turn AI off.',
        );
      } finally {
        pending = null;
        find('.go').disabled = false;
      }
    } else kinds = plan(prompt);
    if (!kinds.length) return notify('Try lights, a bench, a tree or a path. Join two with “and”.');
    if (mode === 1 && kinds.length > 1) return notify('Use Many for two builds.');
    if (mode === 2 && kinds.length === 1) kinds.push(kinds[0]);
    if (slots.length < kinds.length) return notify('Select Auto assign or free a builder first.');
    if (mode) send('buildAtPins', kinds.map((kind, i) => slots[i] + ' ' + kind).join(','));
    else
      kinds.forEach((kind, i) => {
        send('assign', slots[i] + ' ' + kind);
      });
    tab = 'workers';
    input.value = '';
    select.value = '0';
    output.textContent = '';
    opened(true);
  };
  root.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') {
      menu(false);
      input.blur();
    }
  });
  opened(!root.classList.contains('folded'));
  render();
  return (lines = []) => {
    let changed = false;
    for (const line of lines) {
      const loc = line.match(/^client Output CITY_ANCHOR ([012]) (-|-?\d+ -?\d+ -?\d+ -?\d+)$/);
      if (loc) {
        const i = Number(loc[1]);
        if (loc[2] === '-') anchors.delete(i);
        else anchors.set(i, loc[2].split(' ').map(Number));
        placeBadge(i);
        if (jobs.has(selected) && anchorOf(jobs.get(selected)) === i) positionTask();
        continue;
      }
      const hit = line.match(/^client Output CITY_POINT (\d+) (.+)$/);
      if (hit && picking && +hit[1] === request) {
        if (/^-?[\d.]+ -?[\d.]+ -?[\d.]+$/.test(hit[2])) send('pin', hit[2]);
        else {
          picking = false;
          showSites();
          notify('Choose flat ground in the world.');
        }
        continue;
      }
      const activity = line.match(
        /^server Output CITY_STATE (\d+) (Walking|Building|Planning|Blocked|Respawning|Paused|Review)$/,
      );
      if (activity) {
        const job = jobs.get(Number(activity[1]));
        if (job) {
          job.activity = activity[2];
          changed = true;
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
          syncMotion();
          reducedMotion.addEventListener('change', syncMotion);
          const quest = location.hash.match(/^#quest=(CV-\d+)$/);
          if (quest) {
            history.replaceState(null, '', location.pathname + location.search);
            openQuests(quest[1]);
          }
        }
        paused = j.paused;
        continue;
      }
      const before = jobs.get(j.id);
      if (before) j.activity = before.activity;
      if (j.status === 'removed') jobs.delete(j.id);
      else jobs.set(j.id, j);
      if (j.quest && starting === j.quest) {
        starting = null;
        board?.planner.close();
        tab = 'workers';
        opened(true);
      }
      if (j.quest && before?.status !== j.status) {
        try {
          saveOutcome(j, names[ownerOf(j)]);
        } catch {
          notify('Could not save the quest result.');
        }
      }
      if (!before || before.status !== j.status) {
        if (before && j.status === 'review') sound('ready');
        else if (j.status === 'kept') sound('done');
        else if (!before && !j.starter) sound('move');
      }

      if (selected === j.id && ['kept', 'removed'].includes(j.status)) {
        dismiss();
      }
    }
    if (changed) {
      render();
      board?.refresh?.();
    }
  };
}
