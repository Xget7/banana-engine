// A snapshot can finish before the simulation requests another batch.
// Even an upload-only packet can restart the clock.
export function observeContent(state, load, at) {
  if (load.pending || !load.readyMs) state.idleSince = null;
  else if (state.idleSince == null || state.lastRequested !== load.requested) state.idleSince = at;
  state.lastRequested = load.requested;
}
