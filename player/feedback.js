// A quiet mallet tap, a rising interval and a resolving chord. Start only on a
// user gesture. The editor and its board share the game's audio context.
const tones = {
  tap: [660],
  move: [392, 523],
  ready: [523, 784],
  done: [523, 659, 784],
  back: [523, 392],
};
const preference = 'banana.ui.sounds';

export function feedback(button, audio, output) {
  let enabled = true;
  let last = -Infinity;
  try {
    enabled = localStorage.getItem(preference) !== 'off';
  } catch {
    // A private session can still use the switch.
  }
  function play(event, gesture = false) {
    if (!enabled || document.hidden) return;
    const activation = globalThis.navigator?.userActivation;
    if (activation && !activation.hasBeenActive) return;
    if (gesture) {
      try {
        audio ??= new AudioContext();
        if (audio.state === 'suspended') audio.resume().catch(() => {});
      } catch {
        return;
      }
    }
    if (audio?.state !== 'running') return;
    const now = audio.currentTime;
    if (now - last < 0.07 && event === 'tap') return;
    last = now;
    for (const [i, hz] of tones[event].entries()) {
      const start = now + i * 0.065;
      const duration = event === 'tap' ? 0.075 : 0.19;
      const note = audio.createOscillator();
      const gain = audio.createGain();
      note.frequency.setValueAtTime(hz * 1.015, start);
      note.frequency.exponentialRampToValueAtTime(hz, start + 0.03);
      gain.gain.setValueAtTime(0, start);
      gain.gain.linearRampToValueAtTime(event === 'tap' ? 0.022 : 0.038, start + 0.006);
      gain.gain.exponentialRampToValueAtTime(0.0001, start + duration);
      note.connect(gain);
      gain.connect(output ?? audio.destination);
      note.start(start);
      note.stop(start + duration + 0.01);
    }
  }
  const refresh = () => {
    if (output) output.gain.value = enabled ? 1 : 0;
    button.setAttribute('aria-pressed', String(enabled));
    button.title = enabled ? 'Mute sound' : 'Unmute sound';
  };
  button.setAttribute('aria-label', 'Sound');
  button.innerHTML =
    '<svg aria-hidden="true" viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M3 9h4l5-4v14l-5-4H3z"/><path class="waves" d="M16 8q4 4 0 8m3-11q7 7 0 14"/><path class="silent" d="m16 10 5 5m0-5-5 5"/></svg>';
  refresh();
  window.addEventListener('storage', (e) => {
    if (e.key === preference) {
      enabled = e.newValue !== 'off';
      refresh();
    }
  });
  button.onclick = () => {
    enabled = !enabled;
    try {
      localStorage.setItem(preference, enabled ? 'on' : 'off');
    } catch {
      // Retain the preference for this page.
    }
    refresh();
    if (enabled) play('move', true);
  };
  return play;
}

export function slide(element, pixels) {
  if (matchMedia('(prefers-reduced-motion: reduce)').matches) return;
  element.animate(
    [
      { opacity: 0.45, transform: 'translateX(' + pixels + 'px)' },
      { opacity: 1, transform: 'none' },
    ],
    { duration: 180, easing: 'cubic-bezier(.2,.75,.25,1)' },
  );
}
