// A job is one resolution in one Rook loader, after coalescing tickets.
// A single job may use several relay requests or none at all.
export function loading() {
  const status = {
    state: 'loading',
    frames: 0,
    staged: 0,
    firstFrameMs: null,
    idleMs: null,
    readyMs: null,
    stepsMs: 0,
    packetMs: 0,
    drawMs: 0,
  };
  let idleStep,
    settled = false;

  // Call after applying each packet. The simulation can request more jobs
  // while applying a previous batch, including while taking the snapshot.
  // Check for half a simulated second of inactivity AND another submission.
  // Time passing while the page is suspended can never clear this gate.
  function submitted(at, step, content, cost, presented = true) {
    if (status.state === 'error') return false;
    const { requested, pending, failed, cancelled } = content;
    if (
      ![requested, pending, failed, cancelled].every((n) => Number.isSafeInteger(n) && n >= 0) ||
      pending + failed + cancelled > requested ||
      requested < status.requested
    )
      throw Error('Invalid content counters from the simulation');
    const active = pending > 0 || requested !== status.requested;
    Object.assign(status, content, { completed: requested - pending - cancelled, step });
    if (presented) {
      status.frames++;
      status.firstFrameMs ??= at;
    } else status.staged++;
    status.stepsMs += cost[0];
    status.packetMs += cost[1];
    status.drawMs += cost[2];
    // Later streaming still updates the counters, without reopening the screen.
    if (status.readyMs !== null) {
      if (failed || cancelled) status.state = 'degraded';
      return false;
    }
    if (active) {
      status.idleMs = null;
      settled = false;
    }
    if (pending) return false;
    if (status.idleMs === null) {
      status.idleMs = at;
      idleStep = step;
    }
    if (!settled) {
      settled = step - idleStep >= 30;
      return false;
    }
    if (!presented) return false;
    status.readyMs = at;
    status.state = failed || cancelled ? 'degraded' : 'ready';
    status.atReady = { ...status };
    return true;
  }
  // An add-on can opt into early play after a successful asset count.
  // Manual entry remains available after 15 s. Neither marks content ready.
  function enterPartial(at, after) {
    if (
      status.state !== 'loading' ||
      status.firstFrameMs === null ||
      (after === undefined
        ? at - status.firstFrameMs < 15000
        : !Number.isSafeInteger(after) ||
          after <= 0 ||
          !status.pending ||
          status.completed - status.failed < after)
    )
      return false;
    status.state = 'partial';
    status.enteredMs = at;
    status.loadedAtEntry = status.completed - status.failed;
    return true;
  }
  return { status, submitted, enterPartial };
}

// Never discard a delta. During the opaque loading screen only, budget the
// amount of staging work between presentations by both time and packet bytes.
export function coveredFrames(enabled) {
  let last = -Infinity,
    bytes = 0;
  return (now, covered, pending, size) => {
    bytes += size;
    if (enabled && covered && pending > 0 && now - last < 200 && bytes < 16 * 1024 * 1024)
      return true;
    last = now;
    bytes = 0;
    return false;
  };
}
