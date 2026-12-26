// One inspector for local files and asset IDs. Only the current selection may insert.
export function attach({ fire, ready }) {
  const panel = document.createElement('details');
  panel.id = 'models';
  panel.innerHTML = `<summary>Import 3D</summary><section>
 <label class="drop">Choose or drop a .rbxmx or .rbxm file<input type="file" accept=".rbxmx,.rbxm"></label>
 <form><input placeholder="Roblox model ID or URL" aria-label="Roblox model ID or URL" required><button>Inspect</button></form>
 <output aria-live="polite"></output>
 <details hidden><summary>Compatibility report</summary><pre></pre></details>
 <fieldset hidden>
 <label><input type="checkbox" name="original"> Keep saved coordinates</label>
 <label><input type="checkbox" name="active"> Run trusted scripts</label>
 <button type="button">Insert ahead</button>
 </fieldset>
 <small>Session only. Scripts run in the current game and can change it. Remove deletes imported roots only.</small>
 <div class="imports"></div></section>`;
  document.body.append(panel);
  const find = (s) => panel.querySelector(s);
  const form = find('form'),
    file = find('[type=file]'),
    output = find('output'),
    controls = find('fieldset');
  const active = find('[name=active]'),
    original = find('[name=original]'),
    insert = find('fieldset button');
  const report = find('details'),
    details = find('pre'),
    imports = new Map();
  const say = (text) => (output.textContent = text);
  let current,
    version = 0;
  function reset() {
    current = null;
    controls.hidden = report.hidden = true;
    active.checked = original.checked = false;
    insert.textContent = 'Insert ahead';
    say('Inspecting…');
    return ++version;
  }
  async function inspect(blob, name, token) {
    if (!blob.size || blob.size > 32 * 1024 * 1024) throw Error('Select a model up to 32 MiB.');
    const response = await fetch('model-inspect', {
      method: 'POST',
      headers: { 'content-type': 'application/octet-stream' },
      body: blob,
    });
    const info = await response.json();
    if (token !== version) return;
    if (!response.ok) throw Error(info.error);
    current = { ...info, name };
    controls.hidden = report.hidden = false;
    controls.disabled = false;
    active.disabled = !info.scripts;
    const inactive = info.inactiveConstraints || [];
    const warnings =
      inactive.length +
      info.unknownClasses.length +
      info.unrecognizedProperties.length +
      info.missingReferences;
    say(
      name +
        '   ' +
        info.count +
        ' instances   ' +
        info.scripts +
        ' scripts' +
        (warnings ? '   ' + warnings + ' warnings' : '') +
        (inactive.length ? '   Loaded without physics simulation for ' + inactive.join(', ') : ''),
    );
    details.textContent = JSON.stringify({ ...info, id: undefined }, null, 2);
    report.open = warnings > 0;
  }
  function local(f) {
    if (!f) return;
    const token = reset();
    if (!/\.rbxmx?$/i.test(f.name)) return say('Choose a .rbxm or .rbxmx file.');
    inspect(f, f.name, token).catch((e) => {
      if (token === version) say(e.message);
    });
  }
  file.onchange = () => {
    local(file.files[0]);
    file.value = '';
  };
  panel.ondragover = (e) => e.preventDefault();
  panel.ondrop = (e) => {
    e.preventDefault();
    panel.open = true;
    local(e.dataTransfer.files[0]);
  };
  async function get(url) {
    const response = await fetch('relay', {
      method: 'POST',
      headers: { 'x-relay-url': url, 'x-relay-method': 'GET' },
    });
    if (!response.ok) throw Error('Asset unavailable. Check the ID and access permissions.');
    return response;
  }
  form.onsubmit = async (e) => {
    e.preventDefault();
    const token = reset();
    try {
      const value = find('form input').value.trim();
      const match = value.match(
        /^(?:rbxassetid:\/\/|https:\/\/(?:www\.|create\.)?roblox\.com\/(?:store\/asset|catalog|library)\/)?([1-9]\d{0,15})(?:[/?#].*)?$/i,
      );
      if (!match || !Number.isSafeInteger(Number(match[1])))
        throw Error('Use a numeric model ID or Roblox asset link.');
      const id = match[1];
      const data = await (await get('https://assetdelivery.roblox.com/v2/assetId/' + id)).json();
      const url =
        data.location ||
        data.locations?.find((l) => l.assetFormat === 'source')?.location ||
        data.locations?.[0]?.location;
      if (!url) throw Error('This asset is unavailable or restricted. Try a local export.');
      const target = new URL(url);
      if (target.protocol !== 'https:' || !/(^|\.)rbxcdn\.com$/.test(target.hostname))
        throw Error('Unexpected asset host.');
      await inspect(await (await get(url)).blob(), 'Model ' + id, token);
    } catch (err) {
      if (version === token) say(err.message);
    }
  };
  original.onchange = () =>
    (insert.textContent = original.checked ? 'Insert in place' : 'Insert ahead');
  insert.onclick = () => {
    if (!current || !ready()) return say('Wait for the game to start.');
    if (
      active.checked &&
      !confirm(
        'Only run scripts from a source you trust. They can modify the game, load dependencies and persist changes in this session. Continue?',
      )
    )
      return;
    const { id, name, count, roots, assetReferences } = current;
    const row = document.createElement('div'),
      label = document.createElement('span'),
      remove = document.createElement('button');
    remove.textContent = 'Remove';
    remove.onclick = () => fire('CityModels', 'remove', id);
    label.textContent = name + '   Loading…';
    row.append(label, remove);
    find('.imports').prepend(row);
    const identifiers = [
      ...roots.map((r) => r[1]).filter((s) => s.length > 2),
      ...assetReferences.map((url) => url.match(/\d{4,}/)?.[0]).filter(Boolean),
    ];
    imports.set(id, { name, row, label, count, identifiers, errors: new Set() });
    fire('CityModels', 'insert', id, active.checked, original.checked);
    active.checked = false;
    controls.hidden = true;
    current = null;
    say('Select another file or ID to insert again.');
  };
  const requests = new Map();
  let request = 0;
  document.addEventListener('banana-placement', ({ detail }) => {
    if (!ready()) return;
    const id = ++request;
    detail.result = new Promise((resolve) => {
      const timeout = setTimeout(() => {
        requests.delete(id);
        resolve();
      }, 750);
      requests.set(id, (data) => {
        clearTimeout(timeout);
        requests.delete(id);
        resolve(data);
      });
      fire('CityModels', 'placement', id);
    });
  });
  return {
    read(lines, host) {
      if (!imports.size && !requests.size) return;
      for (const line of [...lines, ...host]) {
        const site = line.match(/^server Output CITY_PLACEMENT (\d+) (.+)$/);
        if (site) {
          const done = requests.get(Number(site[1]));
          if (done) {
            try {
              done(JSON.parse(site[2]));
            } catch {
              done();
            }
          }
          continue;
        }
        if (/ Error |\] ERROR |not implemented/.test(line)) {
          for (const entry of imports.values()) {
            if (entry.errors.size >= 20 || !entry.identifiers.some((key) => line.includes(key)))
              continue;
            entry.errors.add(line.slice(0, 350));
            if (!entry.log) {
              entry.log = document.createElement('pre');
              entry.row.after(entry.log);
            }
            entry.log.textContent = 'Related runtime messages\n' + [...entry.errors].join('\n');
          }
        }
        const found = line.match(/^server Output CITY_MODEL (\d+) (\w+) ?(.*)$/);
        if (found) {
          const id = Number(found[1]),
            entry = imports.get(id);
          if (!entry) continue;
          if (found[2] === 'removed') {
            entry.log?.remove();
            entry.row.remove();
            imports.delete(id);
            continue;
          }
          const mismatch = found[2] === 'ready' && parseInt(found[3]) !== entry.count;
          entry.label.textContent =
            entry.name + '   ' + found[3] + (mismatch ? ' (expected ' + entry.count + ')' : '');
        }
      }
    },
  };
}
