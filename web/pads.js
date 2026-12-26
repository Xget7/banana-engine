// The gamepads the browser reports, for the game (browser.rs `pad`): a pad's whole state is sent when any of it changes,
// and the engine finds what changed. A browser lists a pad only once the player has pressed something on it.
// Only the standard mapping says which button is which, so a pad without it isn't sent.

// Which pad it is, from the ids Chrome and Firefox put in its name.
const usb = (name) => {
  const ids =
    /vendor: ([\da-f]{4}) product: ([\da-f]{4})/i.exec(name) ||
    /^([\da-f]{1,4})-([\da-f]{1,4})-/i.exec(name);
  return ids ? ids.slice(1).map((id) => parseInt(id, 16)) : [0, 0];
};

// Returns what reads the pads, to be called each frame with whether the page has the player's keyboard.
export function pads(send) {
  const known = new Map();
  return (focused) => {
    const present = new Map();
    for (const pad of navigator.getGamepads?.() ?? [])
      if (pad?.connected && pad.mapping === 'standard') present.set(pad.index, pad);
    for (const [index, { name }] of known)
      if (present.get(index)?.id !== name) {
        known.delete(index);
        send({ padLeft: index });
      }
    for (const [index, { id, buttons, axes }] of present) {
      if (!known.has(index)) {
        known.set(index, { name: id, sent: '' });
        send({ pad: index, usb: usb(id) });
      }
      const down = buttons.reduce((all, { pressed }, i) => all | (+pressed << i), 0);
      const state = [+focused, down, ...axes.slice(0, 4), buttons[6].value, buttons[7].value];
      const pad = known.get(index),
        now = state.join();
      if (pad.sent === now) continue;
      pad.sent = now;
      send({ padState: index, state });
    }
  };
}
