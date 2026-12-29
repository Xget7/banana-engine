const scenes = [
  ['starbase', 'Boca Chica'],
  ['launch', 'Despegue'],
  ['engines', 'Raptor 3'],
  ['ascent', 'Ascenso'],
  ['separation', 'Separación'],
  ['turn', 'Retorno'],
  ['entry', 'Reentrada'],
  ['field', 'Desde la costa'],
  ['tower', 'Desde la torre'],
  ['contact', 'Captura lateral'],
  ['solar', 'Contraluz'],
  ['control', 'Sala de control'],
  ['vector', 'Tres Raptor'],
  ['shutdown', 'Apagado'],
];

export function chapters({ canvas, fire, pause, wake }, options) {
  const cinema = options.has('cinema');
  let selected = Math.max(
    0,
    scenes.findIndex(([name]) => name === options.get('scene')),
  );
  let started = false;
  let onboard = false;
  const recording =
    cinema && options.has('onboardAudio')
      ? fetch('packages/index')
          .then((response) => response.json())
          .then((files) => files.some(([path]) => path === 'sounds/onboard.mp3'))
          .catch(() => false)
      : false;
  let paused = false;
  let menu, button, timer, panel;
  function toggle(on) {
    paused = on;
    pause(on);
    if (button) {
      button.setAttribute('aria-label', on ? 'Reproducir' : 'Pausar');
      button.innerHTML = `<svg viewBox="0 0 24 24" width="16" height="16" fill="currentColor"><path d="${on ? 'M5 3L21 12L5 21Z' : 'M5 4H10V20H5ZM14 4H19V20H14Z'}"/></svg>`;
    }
    reveal();
  }
  function select(index) {
    if (paused) toggle(false);
    selected = index;
    const name = scenes[index][0];
    fire('Launch', cinema, name, onboard);
    if (menu) {
      menu.selectedIndex = index;
      const url = new URL(location.href);
      url.searchParams.set('scene', name);
      history.replaceState(null, '', url);
      reveal();
    }
  }
  function reveal() {
    if (!panel) return;
    panel.style.opacity = 1;
    clearTimeout(timer);
    if (!paused)
      timer = setTimeout(() => {
        if (!panel.matches(':hover, :focus-within')) panel.style.opacity = 0;
      }, 2400);
  }
  function controls() {
    panel = document.createElement('div');
    panel.style.cssText =
      'position:fixed;bottom:26px;left:26px;z-index:20;display:flex;align-items:center;padding:5px;border:1px solid #ffffff47;border-radius:12px;background:#0c1626ca;color:white;box-shadow:0 4px 20px #0003;backdrop-filter:blur(18px);transition:opacity .28s;color-scheme:dark';
    button = document.createElement('button');
    button.style.cssText =
      'border:0;color:inherit;background:none;cursor:pointer;display:grid;place-items:center;height:34px;width:34px';
    menu = document.createElement('select');
    menu.setAttribute('aria-label', 'Escena');
    menu.style.cssText =
      'border:0;border-left:1px solid #ffffff40;background:transparent;color:inherit;cursor:pointer;font:500 14px system-ui;padding:3px 10px';
    for (const [name, label] of scenes) menu.add(new Option(label, name));
    menu.onchange = () => {
      wake();
      select(menu.selectedIndex);
      menu.blur();
    };
    button.onclick = () => {
      wake();
      toggle(!paused);
      button.blur();
    };
    panel.append(button, menu);
    document.body.appendChild(panel);
    for (const event of ['pointerdown', 'pointerup', 'wheel', 'click'])
      panel.addEventListener(event, (e) => e.stopPropagation());
    panel.addEventListener('pointerleave', reveal);
    panel.addEventListener('focusin', reveal);
    panel.addEventListener('focusout', reveal);
    window.addEventListener('pointermove', reveal, { passive: true });
    toggle(false);
  }
  return {
    async progress({ state }) {
      if (started || state === 'loading') return;
      if (recording) {
        onboard = await recording;
        if (started) return;
      }
      started = true;
      if (cinema && options.has('chapters') && canvas.isConnected) controls();
      select(selected);
    },
    key(event) {
      if (!cinema || !started || event.metaKey || event.ctrlKey || event.altKey) return false;
      const digit = /^Digit(\d)$/.exec(event.code);
      if (!digit && !['Space', 'KeyR'].includes(event.code)) return false;
      if (event.repeat) return true;
      if (digit) select((Number(digit[1]) + 9) % 10);
      else if (event.code === 'Space') toggle(!paused);
      else select(selected);
      return true;
    },
    get paused() {
      return paused;
    },
  };
}
