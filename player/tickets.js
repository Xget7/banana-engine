import { feedback, slide } from './feedback.js';
import {
  builds,
  changedBoard,
  connectBoard,
  filterTickets,
  labels,
  owners,
  priorities,
  stages,
} from './ticket-model.js';

const $ = (selector) => document.querySelector(selector);
const shared = window.frameElement?.planner;
const sound = shared?.sound || feedback($('.sound'));
$('.sound').hidden = !!shared;
document.addEventListener(
  'click',
  (e) => {
    if (e.target.closest('button:not(.sound), select, input[type=checkbox]')) sound('tap', true);
  },
  true,
);
const icons = {
  search: 'M17 17l4.5 4.5M19 11a8 8 0 1 1-16 0 8 8 0 1 1 16 0',
  box: 'M3 7l9-5 9 5v10l-9 5-9-5zM3 7l9 5 9-5m-9 5v10',
  down: 'M6 9l6 6 6-6',
  play: 'M6 4l13 8-13 8z',
  plus: 'M5 12h14M12 5v14',
  close: 'M6 6l12 12M18 6L6 18',
  board: 'M3 5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2zM9 3v18m6-18v18',
  list: 'M8 5h13M8 12h13M8 19h13M3 5h.5M3 12h.5M3 19h.5',
  stack: 'M2 7l10-5 10 5-10 5zM2 12l10 5 10-5M2 17l10 5 10-5',
  checklist: 'M9 6h12M9 12h12M9 18h12M2 5l1.5 1.5L6 4M2 11l1.5 1.5L6 10M2 17l1.5 1.5L6 16',
  more: 'M4 12h.1m7.9 0h.1m7.9 0h.1',
  user: 'M16 8a4 4 0 1 1-8 0 4 4 0 1 1 8 0M5 20a7 6 0 0 1 14 0',
  back: 'M20 12H4m7-7-7 7 7 7',
};
function icon(name) {
  return `<svg class="icon icon-${name}" aria-hidden="true" viewBox="0 0 24 24"><path d="${icons[name]}"/></svg>`;
}
for (const el of document.querySelectorAll('[data-icon]'))
  el.insertAdjacentHTML('afterbegin', icon(el.dataset.icon));

const esc = (s) =>
  String(s)
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;');
const avatar = '<span class="avatar" aria-hidden="true">' + icon('user') + '</span>';
function options(items, selected, indexed = false) {
  return items
    .map((name, i) => {
      const value = indexed ? i : name;
      return `<option value="${value}" ${selected === value ? 'selected' : ''}>${name}</option>`;
    })
    .join('');
}
const filters = { status: stages, owner: owners, priority: priorities, tag: labels };
for (const [key, items] of Object.entries(filters)) {
  const field = $('#' + key);
  field.innerHTML =
    '<option value="">All</option>' + options(items, null, key === 'status' || key === 'priority');
  field.onchange = render;
}

const dialog = $('#detail'),
  form = $('#form'),
  results = $('#results');
let view = 'board',
  session,
  editing,
  dragId,
  store;
function warn(message) {
  $('#notice').hidden = false;
  $('#notice').textContent = message;
}
const board = connectBoard(warn);
const save = board.save;
function load() {
  store = board.load();
}
function all() {
  return board.tickets(session);
}
const fixed = (ticket) => !!(ticket?.jobId || ticket?.queued);
function card(t) {
  const { title, checks, owner } = t;
  const id = esc(t.id);
  return `<article data-id="${id}" ${fixed(t) ? '' : 'draggable="true"'}>
  <button class="title" data-open="${id}">${esc(title)}</button>
  <button class="more-btn" data-more="${id}" aria-label="Actions for ${esc(title)}" popovertarget="actions">${icon('more')}</button>
  <div class="foot">
   ${avatar}${esc(owner)}
   ${t.jobId ? '<span class="live">' + (t.status === 3 ? 'Accepted' : t.paused ? 'Paused' : 'Live') + '</span>' : ''}
   ${t.queued ? '<span class="live">' + t.queued + '</span>' : ''}
   ${checks.length ? `<span class="steps" aria-label="Steps complete">${icon('checklist')}${checks.filter((c) => c.done).length}/${checks.length}</span>` : ''}
  </div>
 </article>`;
}
function render() {
  const filter = Object.fromEntries(
    Object.keys(filters).map((name) => [name, $('#' + name).value]),
  );
  const tickets = all();
  const done = tickets.filter((t) => t.status === 3).length;
  $('#score').textContent = done + ' of ' + tickets.length + ' done';
  $('.meter div').style.width = (tickets.length ? (done / tickets.length) * 100 : 0) + '%';
  const visible = filterTickets(tickets, { ...filter, query: $('#search').value });
  $('#clear').hidden = !Object.values(filter).some(Boolean) && !$('#search').value;
  $('#examples').innerHTML =
    icon('stack') + (store.showExamples ? 'Hide' : 'Show') + ' sample tasks';
  results.className = view;
  results.innerHTML = stages
    .map((name, i) => {
      const items = visible.filter((t) => t.status === i);
      if (filter.status !== '' && i !== +filter.status) return '';
      return `<section data-stage="${i}" aria-label="${name}">
   <div class="column-head"><span class="state s${i}"></span><h2>${name}</h2></div>
   ${items.map(card).join('') || `<button class="empty" data-new="${i}">${icon('plus')}Add a task</button>`}
  </section>`;
    })
    .join('');
}
function clearFilters() {
  for (const key in filters) $('#' + key).value = '';
  $('#search').value = '';
  render();
}
$('#reset').onclick = $('#clear').onclick = clearFilters;
$('#search').oninput = render;
$('#examples').onclick = () => {
  store.showExamples = !store.showExamples;
  save();
  render();
  $('#workspace').hidePopover();
};
for (const b of document.querySelectorAll('[data-view]'))
  b.onclick = () => {
    if (view === b.dataset.view) return;
    view = b.dataset.view;
    $('#filters').hidePopover();
    for (const tab of document.querySelectorAll('[data-view]'))
      tab.setAttribute('aria-pressed', String(tab === b));
    render();
    slide(results, view === 'list' ? 14 : -14);
  };
function move(id, status) {
  const ticket = store.tickets.find((t) => t.id === id);
  if (!ticket || status === ticket.status) return;
  const origin = results
    .querySelector('[data-id="' + CSS.escape(id) + '"]')
    ?.getBoundingClientRect();
  ticket.status = status;
  save();
  render();
  react(id, status === 3, origin);
}
results.ondragstart = (e) => {
  dragId = e.target.closest('article')?.dataset.id;
  if (dragId) e.dataTransfer.setData('text/plain', dragId);
};
results.ondragover = (e) => {
  const target = e.target.closest('section');
  if (!dragId || !target) return;
  e.preventDefault();
  target.classList.add('over');
};
results.ondragleave = (e) => {
  const target = e.target.closest('section');
  if (target && !target.contains(e.relatedTarget)) target.classList.remove('over');
};
results.ondragend = () => {
  dragId = null;
  for (const target of results.querySelectorAll('.over')) target.classList.remove('over');
};
results.ondrop = (e) => {
  e.preventDefault();
  const column = e.target.closest('section');
  if (dragId && column) move(dragId, +column.dataset.stage);
  results.ondragend();
};

const actions = document.createElement('div');
actions.id = 'actions';
actions.popover = 'auto';
document.body.append(actions);
function position(panel, trigger) {
  const rect = trigger.getBoundingClientRect();
  const y = rect.bottom + 7;
  panel.style.left = Math.max(8, Math.min(innerWidth - panel.offsetWidth - 8, rect.left)) + 'px';
  panel.style.top =
    (y + panel.offsetHeight > innerHeight ? Math.max(8, rect.top - panel.offsetHeight - 7) : y) +
    'px';
}
for (const [panel, button] of [
  ['#workspace', '#project'],
  ['#filters', '#filter'],
]) {
  $(panel).ontoggle = () => position($(panel), $(button));
}
results.onclick = (e) => {
  const b = e.target.closest('button');
  if (!b) return;
  if (b.dataset.new !== undefined) return edit(null, +b.dataset.new);
  const t = all().find((t) => t.id === (b.dataset.open || b.dataset.more));
  if (!t) return;
  if (b.dataset.open) return edit(t);
  actions.innerHTML =
    '<button>Open task</button>' +
    (fixed(t)
      ? ''
      : stages
          .map((name, i) =>
            i === t.status
              ? ''
              : `<button data-move="${i}"><span class="state s${i}"></span>Move to ${name}</button>`,
          )
          .join(''));
  actions.ontoggle = () => position(actions, b);
  actions.onclick = (event) => {
    const button = event.target.closest('button');
    if (!button) return;
    actions.hidePopover();
    if (button.dataset.move !== undefined) move(t.id, +button.dataset.move);
    else edit(t);
  };
};
function checkRow({ text = '', done = false } = {}) {
  return `<div class="check"><input type="checkbox" aria-label="Completed" ${done ? 'checked' : ''}>
  <input aria-label="Step" maxlength="180" placeholder="Add a step…" value="${esc(text)}">
  <button type="button" aria-label="Remove step">${icon('close')}</button></div>`;
}
function liveDetail(t) {
  form.innerHTML = `<h2>${esc(t.title)}</h2><p>${avatar} ${esc(t.owner)} / ${builds[t.kind]} / ${esc(t.description)}</p>
  <div class="checks">${t.checks.map((c) => `<p>${c.done ? '✓' : '○'} &nbsp; ${esc(c.text)}</p>`).join('')}</div>
  <span role="status">${t.checked === true ? 'All parts verified' : t.checked === false ? 'Check failed' : ''}</span>
  <div class="end">${
    t.status === 2
      ? `<button type="button" data-op="test">Test parts</button>
   <button type="button" data-op="remove">Reject</button><button type="button" data-op="accept" class="primary">Accept</button>`
      : ''
  }</div>`;
  for (const b of form.querySelectorAll('[data-op]'))
    b.onclick = () => {
      if (b.dataset.op === 'remove' && !confirm('Reject and remove this build from the scene?'))
        return;
      session.send(b.dataset.op, t.jobId);
    };
}
function queuedDetail(t) {
  form.innerHTML = `<h2>${esc(t.goal)}</h2><p>${avatar} ${esc(t.owner)} / ${esc(t.description)}</p>
  <div class="end">${t.chat === undefined ? '' : '<button type="button" class="primary" id="chat">Open in chat</button>'}</div>`;
  if (t.chat !== undefined) $('#chat').onclick = () => session.chat(t.chat);
}
const showFixed = (ticket) => (ticket.jobId ? liveDetail : queuedDetail)(ticket);
function edit(ticket, status = 0, draft = '') {
  editing = ticket;
  $('#ticket-id').textContent = ticket
    ? ticket.jobId
      ? 'Live build'
      : ticket.queued || (ticket.example ? 'Sample task' : 'Task')
    : 'New task';
  if (fixed(ticket)) {
    showFixed(ticket);
    dialog.showModal();
    return;
  }
  const t = ticket || {
    title: draft.length > 140 ? draft.slice(0, 139).trimEnd() + '…' : draft,
    description: draft.length > 140 ? draft : '',
    checks: [],
    comments: [],
    status,
    owner: $('#owner').value || owners[0],
    priority: Number($('#priority').value || 1),
    tag: $('#tag').value || labels[0],
  };
  const field = (name, label) =>
    `<label>${label}<select name="${name}">${options(filters[name], t[name], name === 'status' || name === 'priority')}</select></label>`;
  form.innerHTML = `<input class="name" aria-label="Task name" name="title" required maxlength="140" placeholder="What shall we make?" value="${esc(t.title)}">
  <div class="fields">${field('owner', 'Owner')}${field('status', 'Stage')}</div>
  <label>Build in the world<select name="kind">
   <option value="">Just a plan</option>
   ${Object.entries(builds)
     .map(
       ([kind, name]) =>
         `<option value="${kind}" ${kind === t.kind ? 'selected' : ''}>${name}</option>`,
     )
     .join('')}
  </select></label>
  <details ${t.checks.length || t.comments.length || draft.length > 140 ? 'open' : ''}><summary>Notes and steps</summary>
   <textarea name="description" aria-label="Description" maxlength="4000" placeholder="What should it look like?">${esc(t.description)}</textarea>
   <div class="section"><strong>Steps</strong><button type="button" id="add-step">${icon('plus')}Add step</button></div>
   <div class="checks">${t.checks.map(checkRow).join('')}</div>
   ${t.comments.map((c) => `<p class="comment">${esc(c)}</p>`).join('')}
   <textarea name="comment" aria-label="Comment" maxlength="2000" placeholder="Leave a note…"></textarea>
   <div class="fields">${field('priority', 'Priority')}${field('tag', 'Label')}</div>
  </details>
  <p id="build-error" role="alert"></p>
  <div class="end">${ticket ? '<button type="button" id="delete">Delete</button>' : ''}
   <button id="save">${ticket ? 'Save' : 'Add task'}</button>
   ${ticket && t.status === 2 ? '<button type="submit" value="request">Try again</button><button type="submit" value="approve">Approve</button>' : ''}
   <button id="start" class="primary" value="build">${session ? 'Build now' : 'Open in editor'}</button>
  </div>`;
  const syncAction = () => {
    const canBuild = !!form.elements.kind.value && form.elements.status.value !== '3';
    $('#start').hidden = !canBuild;
    $('#save').classList.toggle('primary', !canBuild);
  };
  form.elements.kind.onchange = form.elements.status.onchange = syncAction;
  syncAction();
  $('#add-step').onclick = () => {
    $('.checks').insertAdjacentHTML('beforeend', checkRow());
    $('.check:last-child input:last-of-type').focus();
  };
  $('.checks').onclick = (e) => e.target.closest('button')?.parentElement.remove();
  if (ticket)
    $('#delete').onclick = () => {
      if (!confirm('Delete ' + ticket.id + '?')) return;
      store.tickets = store.tickets.filter((t) => t.id !== ticket.id);
      save();
      dialog.close();
      render();
    };
  dialog.showModal();
  $('.name').focus();
}
form.onsubmit = (e) => {
  e.preventDefault();
  if (fixed(editing)) return;
  const data = new FormData(form);
  const title = data.get('title').trim();
  if (!title) {
    $('.name').focus();
    return;
  }
  const ticket = editing || { id: 'CV-' + store.next++, comments: [] };
  const action = e.submitter?.value;
  const status = action === 'approve' ? 3 : action === 'request' ? 1 : Number(data.get('status'));
  const finished = status === 3 && ticket.status !== 3;
  const checks = [...form.querySelectorAll('.check')]
    .map((row) => ({
      done: row.firstElementChild.checked,
      text: row.querySelector('input:last-of-type').value.trim(),
    }))
    .filter((c) => c.text);
  Object.assign(ticket, {
    title,
    status,
    checks,
    kind: data.get('kind'),
    owner: data.get('owner'),
    priority: Number(data.get('priority')),
    tag: data.get('tag'),
    description: data.get('description').trim(),
  });
  const comment = data.get('comment').trim();
  if (comment) ticket.comments.push(comment);
  if (!editing) store.tickets.unshift(ticket);
  const persisted = save();
  if (action === 'build' && ticket.kind) {
    editing = ticket;
    // A rejected start leaves the form open. Keep the saved note out of the next submission.
    if (comment) {
      const note = document.createElement('p');
      note.className = 'comment';
      note.textContent = comment;
      form.elements.comment.before(note);
      form.elements.comment.value = '';
    }
    render();
    if (!persisted) return buildError('Allow browser storage to connect this task to the editor.');
    if (!session) {
      location.assign('/?play#quest=' + ticket.id);
      return;
    }
    const error = session.start(ticket);
    if (error) return buildError(error);
    $('#start').disabled = true;
    return;
  }
  dialog.close();
  clearFilters();
  react(ticket.id, finished);
};
$('#new').onclick = () => edit(null, Number($('#status').value));
$('#close').onclick = () => dialog.close();
dialog.onclose = () => {
  if (!dialog.open) editing = null;
};
document.addEventListener('keydown', (e) => {
  if (dialog.open || document.querySelector(':popover-open') || e.ctrlKey || e.metaKey || e.altKey)
    return;
  if (e.key === 'Escape' && session) {
    session.close();
    return;
  }
  if (e.key === '/' && !e.target.matches('input,textarea,select')) {
    e.preventDefault();
    $('#filters').showPopover();
    $('#search').focus();
  }
});
window.addEventListener('storage', (e) => {
  if (!changedBoard(e)) return;
  if (dialog.open && !fixed(editing)) {
    dialog.close();
    warn('Tasks changed in another tab. Reopen your task to see the latest version.');
  }
  load();
  render();
});
load();
function buildError(message) {
  const error = $('#build-error');
  if (!error) return warn(message);
  error.textContent = message;
  $('#start').disabled = false;
}
if (shared) {
  window.frameElement.buildError = buildError;
  session = shared;
  $('#editor').innerHTML = icon('back') + 'Back to editor';
  $('#editor').onclick = (e) => {
    e.preventDefault();
    session.close();
  };
  window.frameElement.refresh = () => {
    render();
    if (!fixed(editing) || !dialog.open) return;
    const job = all().find((t) => fixed(t) && t.id === editing.id);
    if (!job) {
      dialog.close();
      return;
    }
    if (job.status === 3 && editing.status !== 3) {
      dialog.close();
      react(job.id, true);
    } else showFixed(job);
    editing = job;
  };
}
const motion = matchMedia('(prefers-reduced-motion: reduce)');
function react(id, finished, origin) {
  if (!editing?.jobId) sound(finished ? 'done' : 'move');
  if (motion.matches) return;
  const card = results.querySelector('[data-id="' + CSS.escape(id) + '"]');
  if (card) {
    const target = card.getBoundingClientRect();
    const start = origin
      ? 'translate(' + (origin.x - target.x) + 'px,' + (origin.y - target.y) + 'px)'
      : 'translateY(6px) scale(.98)';
    card.animate(
      [
        { transform: start, zIndex: 2 },
        { transform: 'none', zIndex: 2 },
      ],
      { duration: 240, easing: 'cubic-bezier(.2,.8,.25,1)' },
    );
  }
}
render();
if (session?.questId) {
  const ticket = all().find((t) => t.id === session.questId);
  if (ticket) edit(ticket);
  else warn('Could not find that task in this browser.');
} else if (session?.draft) edit(null, 0, session.draft);
