// The actual hotbar, number keys, equip and stow belong to the Backpack CoreScript.
// Only pickup and the optional local light template use the city bridge.
export function attach({ fire, wake }) {
  const prefix = 'client Output CITY_HOTBAR ';
  function foreground(bounds) {
    const hud = document.querySelector('#planner form');
    if (!hud || !/^\d+,\d+(?: \d+,\d+,\d+,\d+){0,10}$/.test(bounds)) return;
    const [bar, ...slots] = bounds.split(' ');
    const [width, height] = bar.split(',').map(Number);
    let clearance = 8;
    const origin = '-100vw -100vh';
    const edges = [origin, '200vw -100vh', '200vw 200vh', '-100vw 200vh', origin];
    for (const slot of slots) {
      const [x, y, w, h] = slot.split(',').map(Number);
      const left = Math.round(x - width / 2);
      const top = y - height;
      clearance = Math.max(clearance, 8 - top);
      const point = (dx, dy) =>
        `calc(var(--hotbar-x) + ${left + dx}px) calc(var(--hotbar-y) + ${top + dy}px)`;
      edges.push(point(0, 0), point(w, 0), point(w, h), point(0, h), point(0, 0), origin);
    }
    hud.style.clipPath = slots.length ? `polygon(evenodd, ${edges.join(',')})` : '';
    hud.style.setProperty('--dock', clearance + 'px');
  }
  const send = (op, value = 1) => {
    wake();
    fire('CityItems', op, value);
  };
  const button = document.createElement('button');
  button.type = 'button';
  button.textContent = 'Import gear as a light';
  button.onclick = () => {
    button.blur();
    const raw = prompt(
      'Roblox gear or accessory ID or catalog link. Uses the handle as a light. Scripts are ignored.',
    );
    if (raw == null) return;
    const id = Number(
      raw
        .trim()
        .match(
          /^(?:https:\/\/(?:www\.)?roblox\.com\/catalog\/|rbxassetid:\/\/)?(\d+)(?:\/[^\s]*)?$/i,
        )?.[1],
    );
    if (!Number.isSafeInteger(id) || id <= 0) return notify('Enter a positive Roblox asset ID');
    send('load', id);
  };
  const note = document.createElement('output');
  const form = document.querySelector('#models form');
  form.after(button, note);
  let timer,
    pick = true,
    hidden = false;
  function notify(text) {
    note.textContent = text;
    clearTimeout(timer);
    timer = setTimeout(() => (note.textContent = ''), 4200);
  }
  return {
    key(e) {
      if (hidden || !pick || e.code !== 'KeyE' || e.metaKey || e.ctrlKey || e.altKey) return false;
      if (!e.repeat) send('pickup');
      return false; // Native proximity prompts also use E.
    },
    read(lines) {
      for (const line of lines) {
        if (line.startsWith(prefix)) foreground(line.slice(prefix.length).trim());
        if (!line.startsWith('server Output CITY_ITEM ')) continue;
        const text = line.slice('server Output CITY_ITEM '.length);
        if (text.startsWith('slot 2 ')) pick = false;
        if (text === 'hide' || text === 'show') hidden = text === 'hide';
        if (text.startsWith('note ')) notify(text.slice(5));
      }
    },
  };
}
