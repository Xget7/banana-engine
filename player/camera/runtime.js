export function isSite(value) {
  return (
    Array.isArray(value) &&
    value.length === 3 &&
    [...value].every((part) => Number.isFinite(part) && Number.isFinite(Math.fround(part)))
  );
}

function cameraPacket(bytes) {
  const packet = bytes.slice();
  const data = new DataView(packet.buffer, packet.byteOffset, packet.byteLength);
  let offset = 0;
  function vector(count) {
    if (packet[offset++] !== 0x90 + count) return;
    const fields = [];
    for (let i = 0; i < count; i++) {
      if (packet[offset++] !== 0xca || offset + 4 > packet.length) return;
      fields.push(offset);
      offset += 4;
    }
    return fields;
  }
  if (packet[offset++] !== 0x93 || packet[offset++] !== 0x94) return;
  const position = vector(3);
  const rotation = vector(9);
  if (!position || !rotation || packet[offset] !== 0xca) return;
  offset += 5;
  const focus = packet[offset] === 0xc0 ? [] : vector(3);
  if (!focus || offset >= packet.length) return;
  const read = (field) => data.getFloat32(field);
  if (![...position, ...rotation].every((field) => Number.isFinite(read(field)))) return;
  return {
    position: position.map(read),
    rotation: rotation.map(read),
    update(eye, axes) {
      for (const [i, field] of position.entries()) data.setFloat32(field, eye[i]);
      for (const [i, field] of rotation.entries()) data.setFloat32(field, axes[i]);
      for (const [i, field] of focus.entries()) data.setFloat32(field, eye[i] - 20 * axes[i + 6]);
      return packet;
    },
  };
}

export function freeCamera({ canvas, view, ready }) {
  const held = new Set();
  let latest, packet, eye, axes, drag, animation, previous, dirty;
  function turn(yaw, pitch) {
    const limit = Math.PI / 2 - 0.01;
    pitch = Math.max(-limit, Math.min(limit, pitch));
    const c = Math.cos(yaw),
      s = Math.sin(yaw);
    const up = Math.sin(pitch),
      forward = Math.cos(pitch);
    axes = [c, 0, s, -s * up, forward, c * up, -s * forward, -up, c * forward];
    dirty = true;
  }
  function move(right, up, forward, distance) {
    if (!right && !up && !forward) return;
    for (let i = 0; i < 3; i++)
      eye[i] += distance * (right * axes[i] + (i === 1 ? up : 0) - forward * axes[6 + i]);
    dirty = true;
  }
  const axis = (a, b) => Number(held.has(a)) - Number(held.has(b));
  const draw = (bytes) => view.frame(bytes, window.rookLoad.step / 60);
  function tick(time) {
    const dt = Math.max(0, Math.min((time - previous) / 1000, 0.05));
    previous = time;
    const x = axis('KeyD', 'KeyA'),
      y = axis('KeyE', 'KeyQ'),
      z = axis('KeyW', 'KeyS');
    const speed = held.has('ShiftLeft') || held.has('ShiftRight') ? 80 : 24;
    move(x, y, z, (speed * dt) / Math.max(1, Math.hypot(x, y, z)));
    if (dirty && !view.backlogged?.()) {
      draw(packet.update(eye, axes));
      dirty = false;
    }
    animation = requestAnimationFrame(tick);
  }
  function release() {
    held.clear();
    if (drag !== undefined && canvas.hasPointerCapture(drag)) canvas.releasePointerCapture(drag);
    drag = undefined;
  }
  window.addEventListener('blur', release);
  window.addEventListener('focusin', release);
  window.addEventListener('keyup', (event) => held.delete(event.code));
  window.addEventListener('resize', () => {
    if (packet) dirty = true;
  });
  function intercept(event) {
    if (!packet) return;
    event.stopImmediatePropagation();
    event.preventDefault();
    if (event.type === 'wheel') {
      move(0, 0, 1, Math.max(-6, Math.min(6, -event.deltaY * 0.04)));
    } else if (event.type === 'pointerdown' && event.isPrimary) {
      document.activeElement?.blur();
      drag = event.pointerId;
      canvas.setPointerCapture(drag);
    } else if (event.pointerId === drag) {
      if (event.type === 'pointermove')
        turn(
          Math.atan2(-axes[6], axes[8]) + event.movementX * 0.004,
          Math.atan2(-axes[7], Math.hypot(axes[6], axes[8])) - event.movementY * 0.004,
        );
      else drag = undefined;
    }
  }
  for (const type of [
    'pointerdown',
    'pointermove',
    'pointerup',
    'pointercancel',
    'lostpointercapture',
    'wheel',
  ])
    canvas.addEventListener(type, intercept, { capture: true, passive: false });
  return {
    get active() {
      return !!packet;
    },
    frame(bytes) {
      if (packet) {
        const next = cameraPacket(bytes);
        if (!next) return;
        packet = next;
        dirty = true;
      }
      latest = bytes;
    },
    keydown(event) {
      if (!packet || !/^(Key[WASDQE]|ShiftLeft|ShiftRight)$/.test(event.code)) return false;
      held.add(event.code);
      return true;
    },
    enter(site) {
      if (!ready() || !latest || (site !== undefined && !isSite(site))) return false;
      if (!packet) {
        packet = cameraPacket(latest);
        if (!packet) return false;
        eye = packet.position;
        axes = packet.rotation;
        dirty = false;
        previous = performance.now();
        animation = requestAnimationFrame(tick);
      }
      if (site) {
        eye = [site[0] + 8, site[1] + 7, site[2] + 12];
        turn(-Math.atan2(8, 12), -Math.atan2(5, Math.hypot(8, 12)));
      }
      return true;
    },
    leave() {
      if (!packet) return;
      cancelAnimationFrame(animation);
      release();
      packet = undefined;
      draw(latest);
    },
  };
}
