// The shared player handles rendering. This add-on owns the city's loading art and death sound.
export function attach({ view, audio, query, user, place, ready }) {
  // The web player owns the transition to gameplay and the final content warning.
  const joining = document.querySelector('#joining');
  if (!joining.hidden) {
    joining.classList.add('city');
    joining.innerHTML = `
 <div class="mascot" aria-hidden="true">
  <i class="ear"></i><div class="face"><i class="eyes"></i></div>
  <i class="sparkle"></i><i class="sparkle"></i><i class="ear"></i>
 </div>
 <div class="shade" aria-hidden="true"></div>
 <div>Loading your world<span class="dots" aria-hidden="true"><i></i><i></i><i></i></span></div>`;
  }
  const local = !user && !place && !query.includes('gpu');
  const bake = local && query.includes('bake');
  if (local && !bake && !query.includes('paced'))
    view.enable_interactive?.(new URLSearchParams(query).has('sharp'));
  if (local && !bake && query.includes('opening')) {
    fetch('opening')
      .then((r) => (r.status === 200 ? r.arrayBuffer() : null))
      .then((buffer) => {
        if (!buffer || ready()) return;
        view.frame(new Uint8Array(buffer), 0);
        performance.mark('city-preview');
      })
      .catch((error) => console.warn('Preview skipped', error));
  }
  // A falling voiced "oo" and a short filtered breath for the final "f".
  let oof;
  function playOof() {
    if (audio?.state !== 'running') return;
    if (!oof) {
      const rate = audio.sampleRate;
      oof = audio.createBuffer(1, Math.round(rate * 0.34), rate);
      const samples = oof.getChannelData(0);
      let phase = 0,
        low = 0;
      for (let i = 0; i < samples.length; i++) {
        const t = i / rate;
        phase += (2 * Math.PI * (95 + 115 * Math.exp(-11 * t))) / rate;
        const env = Math.min(1, t / 0.012) * Math.max(0, 1 - (t / 0.245) ** 2);
        const voice =
          Math.sin(phase) +
          0.64 * Math.sin(2 * phase) +
          0.22 * Math.sin(3 * phase) +
          0.12 * Math.sin(6 * phase);
        const noise = Math.random() * 2 - 1;
        low += 0.35 * (noise - low);
        samples[i] =
          0.24 * env * voice + 0.105 * (noise - low) * Math.exp(-(((t - 0.219) / 0.042) ** 2));
      }
    }
    const source = audio.createBufferSource();
    source.buffer = oof;
    source.connect(audio.destination);
    source.start();
  }

  let meter;
  function progress({ state, requested, pending }) {
    if (state !== 'partial') {
      meter?.remove();
      return;
    }
    if (!meter) {
      meter = document.createElement('label');
      meter.id = 'world-progress';
      meter.innerHTML = '<span>Loading world</span><b></b><progress max="100"></progress>';
      document.body.append(meter);
    }
    // Count resolved jobs, including failures. The existing warning reports
    // missing content on settlement. More requests can arrive during play.
    const percent = requested
      ? Math.min(99, Math.floor((100 * (requested - pending)) / requested))
      : 0;
    if (!meter.lastElementChild.hasAttribute('value') || meter.lastElementChild.value !== percent) {
      meter.querySelector('b').textContent = percent + '%';
      meter.lastElementChild.value = percent;
    }
  }

  return {
    playAfter: local && !bake ? 440 : undefined,
    progress,
    frame(bytes) {
      if (ready()) return;
      if (bake) fetch('opening', { method: 'POST', body: bytes });
      if (local && query.includes('opening')) performance.mark('city-frame');
    },
    read(lines) {
      if (lines.some((line) => line.endsWith('BARE CITY_DIED'))) playOof();
    },
  };
}
