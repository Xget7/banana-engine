// The actual hotbar, number keys, equip and stow belong to the Backpack CoreScript.
// Only pickup and the optional local light template use the city bridge.
export function attach({ fire, wake }) {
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
        if (!line.startsWith('server Output CITY_ITEM ')) continue;
        const text = line.slice('server Output CITY_ITEM '.length);
        if (text.startsWith('slot 2 ')) pick = false;
        if (text === 'hide' || text === 'show') hidden = text === 'hide';
        if (text.startsWith('note ')) notify(text.slice(5));
      }
    },
  };
}
