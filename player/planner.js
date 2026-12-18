import { feedback, slide } from './feedback.js';
import { buildTicket, changedBoard, connectBoard, saveOutcome } from './ticket-model.js';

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
const paths = {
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
   <section class="builds" hidden>
    <nav><button data-do="active">Active <span>0</span></button><button data-do="builds">Accepted <span>0</span></button></nav>
    <div class="roster"></div>
    <section class="task" aria-label="Selected build" hidden></section>
    <div class="controls">
     <small class="count"></small>
     <button data-do="all"></button>
    </div>
   </section>
  </aside>
  <button data-do="toggle" aria-label="Toggle planner"></button>
  <form aria-label="Build">
   <output role="status"></output>
   <div class="prompt"><button type="button" class="emblem" aria-label="Move command bar">${mark}</button><input aria-label="Build command" placeholder="Build command" maxlength="100" autocomplete="off"><button class="go" aria-label="Build">${icon('send')}</button></div>
   <div class="sites" hidden><span role="status"></span><button type="button" data-do="clear">Clear</button></div>
   <div class="tools"><div class="modes">
    <button type="button" data-do="point" data-sites="1" aria-pressed="false" title="Choose one location (Q)">${icon('pin')} Point <kbd>Q</kbd></button>
    <button type="button" data-do="many" data-sites="2" aria-pressed="false" title="Choose two locations (M)">${icon('layers')} Many <kbd>M</kbd></button>
   </div><button type="button" data-do="menu" aria-label="Builds" title="Builds" aria-expanded="false">${icon('plus')}</button>
   <button class="immerse" type="button" title="Immersive mode / F8. Esc to return" aria-label="Hide editor (F8)"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M3 9V3h6m6 0h6v6m0 6v6h-6m-6 0H3v-6"/></svg></button>
   </div>
   <div class="options" hidden></div>
  </form>`;
  document.body.append(root);
  moveComposer(root, (on) => {
    if (on) dismiss();
    if (on && mode) setMode(0);
  });
  const find = (s) => root.querySelector(s);
  const input = find('input'),
    task = find('.task'),
    options = find('.options'),
    output = find('output');
  const sound = feedback(find('.sound'), audio);
  root.addEventListener(
    'click',
    (e) => {
      if (e.target.closest('button:not(.sound)')) sound('tap', true);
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
      tickets: () => [...jobs.values()].map((j) => buildTicket(j, recipes[j.kind], paused)),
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
  function send(op, value = '') {
    if (!ready() || !connected) return notify('Waiting for the local game to start.');
    fire('CityPlanner', op, String(value));
  }
  const strip = find('.sites');
  let mode = 0,
    pins = 0,
    request = 0,
    picking = false;
  function dismiss() {
    selected = editing = null;
    const returnFocus = task.contains(document.activeElement);
    task.hidden = true;
    task.replaceChildren();
    const row = find('.roster [aria-pressed=true]');
    row?.setAttribute('aria-pressed', 'false');
    if (returnFocus) row?.focus({ preventScroll: true });
  }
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
    const prompt = input.value.trim();
    if (prompt) sound('tap', true);
    if (!prompt) return menu(true);
    if (!connected || !ready()) return notify('Waiting for the local game to start.');
    if (mode && pins !== mode)
      return notify('Choose ' + mode + ' location' + (mode === 1 ? '' : 's') + ' first.');
    const kinds = plan(prompt);
    if (!kinds.length) return notify('Try lights, a bench, a tree or a path. Join two with “and”.');
    if (mode === 1 && kinds.length > 1) return notify('Use Many for two builds.');
    if (mode === 2 && kinds.length === 1) kinds.push(kinds[0]);
    if (active().length + kinds.length > 2) return notify('Finish a build first.');
    dismiss();
    send(mode ? 'buildAtPins' : 'build', kinds.join(','));
    tab = 'active';
    input.value = '';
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
      if (j.status === 'removed') jobs.delete(j.id);
      else jobs.set(j.id, j);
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
    if (changed) {
      render();
      board?.refresh?.();
    }
  };
}
