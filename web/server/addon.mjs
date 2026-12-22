// An add-on: a folder of a game's own tools (an editor, a planner, a world's spawn) that this server serves beside
// the tab, so every world plays from one server and one page. ADDON names the folder; its addon.mjs exports, as its
// default, a function that this calls once with {manual, world} (whether a person plays, and the place WORLD names)
// and that returns what the add-on brings:
//
//   world    the place file it plays when WORLD names none
//   title    the page's title
//   styles   stylesheets the page links
//   page     modules the page imports; each exports attach(api) and may return hooks (play.js says what api
//            holds and which hooks). Game positions are in api.viewport(), the game's [width, height] in CSS
//            pixels; api.canvas has more pixels than that on a dense display.
//   server   Luau run on the server, in this order, once the place has loaded
//   client   Luau run as the player's, in this order, after the tab's own (bare.luau)
//   events   names of the BindableEvents in ServerStorage the page may fire, with plain values only
//   files    any other file of the folder the page or a module asks for
//   pages    other pages a person may open, by address (`{tickets: 'tickets.html'}` is /tickets), which the tab may frame
//   route    (req, res, {path, url, whole, origin, json}) => true, or a promise of it, when it answers a request itself
//            json(status, value) replies with a JSON body that must not be cached
//   views    add-ons of the same shape by name, each a second tab at /<name>/<id>/ with these files, its own manifest
//            and its own route, which also gets the id. A view takes none of the above from the add-on but assetToken
//   arrive   (req, res, {url, origin}) => true when it answered a request itself, before the rule on who may ask:
//            for an address another site must send its visitor back to. It checks who is asking on its own
//   assetToken  (req, origin) => a promise of the player's own Roblox token when it may read assets, or of nothing
//   close    () => what it does when the server stops
//
// Every file is served from the folder at the server's root under its own name, as the tab's own files are; a name
// the tab already uses is refused, so an add-on adds and never replaces.
import { readFileSync } from 'node:fs';
import { resolve, sep } from 'node:path';
import { pathToFileURL } from 'node:url';

const event = /^[A-Za-z][A-Za-z0-9_]{0,40}$/;
const name = /^[\w-][\w.-]*(\/[\w-][\w.-]*)*$/;

function checker(reserved) {
  // A plain name of a file in the folder, that is not the tab's.
  return (file, what) => {
    if (
      typeof file !== 'string' ||
      !name.test(file) ||
      file.split('/').some((part) => part === '..')
    )
      throw Error(`add-on ${what} "${file}" is not a plain file name in its folder`);
    if (reserved.has(file) || reserved.has(file.split('/')[0]))
      throw Error(`add-on ${what} "${file}" takes a name the tab uses`);
    return file;
  };
}

/**
 * Loads the add-on in `folder` (from `from` when relative). `reserved` holds the names the tab serves and answers
 * itself, a folder's name standing for all below it. Throws, naming what is wrong, for an add-on this cannot serve.
 */
export async function loadAddon(folder, from, reserved, context) {
  const root = resolve(from, folder);
  const check = checker(reserved);
  const made = await (await import(pathToFileURL(root + sep + 'addon.mjs').href)).default(context);
  const loaded = shaped(made, root, reserved, check);
  const views = new Map(
    Object.entries(made.views ?? {}).map(([as, view]) => {
      if (!/^[a-z][a-z0-9-]{0,40}$/.test(as) || reserved.has(as))
        throw Error(`add-on view "${as}" is not a plain name of its own`);
      return [as, shaped({ assetToken: made.assetToken, ...view }, root, reserved, check)];
    }),
  );
  return {
    ...loaded,
    view(path) {
      const [, as, id, rest] = path.match(/^([a-z][a-z0-9-]*)\/([\w-]{1,64})\/(.*)$/) ?? [];
      const found = views.get(as);
      return found && { addon: found, id, path: rest };
    },
  };
}

function shaped(made, root, reserved, check) {
  if (!made || typeof made !== 'object')
    throw Error('add-on ' + root + ': addon.mjs gives no add-on');
  const list = (key, what) => {
    const value = made[key] ?? [];
    if (!Array.isArray(value)) throw Error(`add-on ${key} is not a list`);
    return value.map((file) => check(file, what));
  };
  const styles = list('styles', 'style'),
    page = list('page', 'module'),
    server = list('server', 'script'),
    client = list('client', 'script'),
    files = list('files', 'file');
  const events = made.events ?? [];
  if (!Array.isArray(events)) throw Error('add-on events is not a list');
  for (const e of events)
    if (typeof e !== 'string' || !event.test(e))
      throw Error(`add-on event "${e}" is not a plain name`);
  const pages = Object.entries(made.pages ?? {}).map(([at, file]) => {
    if (!/^[a-z][a-z0-9-]{0,40}$/.test(at) || reserved.has(at))
      throw Error(`add-on page address "${at}" is not a plain name of its own`);
    return [at, check(file, 'page')];
  });
  for (const [key, value] of [
    ['route', made.route],
    ['arrive', made.arrive],
    ['assetToken', made.assetToken],
    ['close', made.close],
  ])
    if (value != null && typeof value !== 'function')
      throw Error(`add-on ${key} is not a function`);
  if (made.world != null && typeof made.world !== 'string')
    throw Error('add-on world is not a file name');
  if (made.title != null && typeof made.title !== 'string') throw Error('add-on title is not text');
  const servable = new Set([
    ...styles,
    ...page,
    ...server,
    ...client,
    ...files,
    ...pages.map(([, file]) => file),
  ]);
  return {
    root,
    world: made.world && resolve(root, made.world),
    // What the page and the worker are told (the `addon` request): the rest stays on the server.
    manifest: { title: made.title, styles, page, server, client, events },
    /** The file a request's path names, or nothing for one the add-on does not serve. */
    file(path) {
      if (!servable.has(path)) return;
      try {
        return readFileSync(root + sep + path);
      } catch {}
    },
    /** The file behind one of the add-on's own page addresses, or nothing. */
    page(path) {
      return pages.find(([at]) => at === path)?.[1];
    },
    route: made.route || (() => false),
    arrive: made.arrive || (() => false),
    assetToken: made.assetToken || (async () => {}),
    close: made.close || (() => {}),
  };
}
