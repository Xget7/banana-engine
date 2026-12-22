const POLL = 100;

export function attach({ pause }) {
  let open;

  const tell = (job, state) =>
    document.dispatchEvent(new CustomEvent('banana-test-state', { detail: { job, state } }));

  function move(state) {
    if (open.state === state) return;
    open.state = state;
    open.dialog.dataset.state = state;
    tell(open.job, state);
  }

  function close() {
    if (!open) return;
    const { job, dialog, watching } = open;
    open = undefined;
    clearInterval(watching);
    dialog.close();
    dialog.remove();
    pause(false);
    tell(job, 'closed');
  }

  function leave(event) {
    if (event.code !== 'Escape') return;
    event.preventDefault();
    event.stopImmediatePropagation();
    close();
  }

  function keys(event) {
    if (!open) return;
    event.stopImmediatePropagation();
    if (event.type === 'keydown') leave(event);
  }

  function watch() {
    const page = open.frame.contentWindow;
    if (!open.heard && page.location.href !== 'about:blank') {
      open.heard = true;
      page.addEventListener('keydown', leave, true);
      open.frame.focus();
      page.focus();
    }
    if (page.rookLoad?.state === 'error' || page.bananaTest === 'failed') move('failed');
    else if (page.bananaTest === 'playing' && page.document.getElementById('joining').hidden)
      move('playing');
  }

  function start(job, label) {
    const dialog = document.createElement('dialog');
    dialog.id = 'test-world';
    dialog.innerHTML = `<header><h2></h2><button type="button" aria-label="Close test">×</button></header>
      <div><iframe title="Test copy" allow="autoplay"></iframe><p role="alert">The test could not load</p></div>`;
    dialog.querySelector('h2').textContent = label;
    dialog.querySelector('button').onclick = close;
    dialog.addEventListener('cancel', (event) => {
      event.preventDefault();
      close();
    });
    const frame = dialog.querySelector('iframe');
    const asked = new URLSearchParams(location.search);
    const query = new URLSearchParams({ play: '' });
    for (const name of ['user', 'place', 'sharp', 'nativeResolution'])
      if (asked.has(name)) query.set(name, asked.get(name));
    frame.src = `test/${job}/?${query}`;
    document.exitPointerLock();
    pause(true);
    document.body.append(dialog);
    dialog.showModal();
    open = { job, dialog, frame };
    move('loading');
    open.watching = setInterval(watch, POLL);
  }

  const labels = new Map();
  window.addEventListener('keydown', keys, true);
  window.addEventListener('keyup', keys, true);
  document.addEventListener('banana-test', ({ detail }) => {
    const job = detail?.job;
    if (typeof job !== 'string' || !/^[\w-]{1,64}$/.test(job) || open?.job === job) return;
    close();
    start(job, labels.get(job) ?? '');
  });
  document.addEventListener('banana-work', ({ detail }) => {
    if (!detail?.reviews) return;
    for (const { job, label, title } of detail.reviews) labels.set(job, title ?? label);
    if (open && !detail.reviews.some(({ job }) => job === open.job)) close();
  });
  return {};
}
