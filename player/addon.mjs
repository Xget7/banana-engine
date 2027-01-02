// The editor runs beside the shared web player. Keep all city-specific routes here.

import { photograph } from '../web/photos/photograph.mjs';
import { loadControl } from './server/control.mjs';
import { bundleEditor } from './server/editor.mjs';
import { inspect, modelResponse } from './server/model-server.mjs';
import { opening } from './server/opening.mjs';
import { localProfile } from './server/profile.mjs';
import { onlyEditor } from './server/single.mjs';
import { testView } from './server/test-view.mjs';
import { visuals } from './server/visuals.mjs';
import { world as fixture } from './server/world.mjs';

export default async function bananaEngine({ manual, world }) {
  const showOpening = opening(world || fixture, manual);
  const control = await loadControl(process.env.CITY_CONTROL, photograph);
  const account = manual ? control.account : undefined;
  const profile = localProfile(manual && process.env.BANANA_ROBLOX_ID, account);
  const answer = (res, work) =>
    work.catch(() => (res.headersSent ? res.destroy() : res.writeHead(503).end()));
  const editor = await bundleEditor(control.connected, world || fixture);
  const leave = manual && Number(process.env.PORT) ? await onlyEditor() : () => {};
  return {
    world: fixture,
    title: 'Banana',
    styles: ['design.css', 'city.css', 'planner.css', 'interview.css', 'test-world.css'],
    views: { test: testView(control) },
    page: [
      'test-world.js',
      'city.js',
      'models.js',
      'items.js',
      'planner.js',
      'blueprint.js',
      'robots.js',
    ],
    server: ['spawn.luau', 'items.luau', 'models.luau', 'planner.luau', 'robots.luau'],
    client: ['arrival.luau', 'point.luau', 'robot-cast.luau', 'robot-path.luau'],
    events: ['CityPlanner', 'CityModels', 'CityItems', 'CityRobots'],
    files: [
      'banana.png',
      'visuals.svg',
      'robots.png',
      'robot-faces.webp',
      'blueprint-model.js',
      'interview/runtime/crew.js',
      'first-game.png',
      'start.css',
      'start.js',
      'feedback.js',
      'ticket-model.js',
      'quests/types.js',
      'quests/config.js',
      'quests/repo.js',
      'quests/service.js',
      'tickets.js',
      'tickets.css',
    ],
    pages: { tickets: 'tickets.html' },
    arrive(req, res, { url, origin }) {
      if (!account?.arrives(req, url, origin)) return false;
      answer(res, account.arrive(req, res, url, origin));
      return true;
    },
    assetToken: account && ((req, origin) => account.assetToken(req, origin)),
    route(req, res, { path, url, whole, origin, json }) {
      if (path === 'world') {
        const ext = /\.rbxlx$/i.test(world || fixture) ? 'rbxlx' : 'rbxl';
        res.setHeader('Content-Disposition', 'attachment; filename="original-place.' + ext + '"');
        return false;
      }
      if (visuals(req, res, path, json)) return true;
      const own = profile(req, res, { path, url, origin });
      if (own) return own;
      if (path === 'planner.js') {
        res.writeHead(200, {
          'Content-Type': 'text/javascript; charset=utf-8',
          'Cache-Control': 'no-store',
        });
        res.end(editor);
      } else if (path === 'opening') showOpening(req, res, whole);
      else if (path === 'model-inspect') inspect(req, json);
      else if (account?.handles(req, path)) answer(res, account.handle(req, res, path, origin));
      else if (path === 'auth/roblox' && req.method === 'GET') json(200, { available: false });
      else if (path === 'relay' && req.method === 'POST') return modelResponse(req, res);
      else if (
        path === 'api/turn' ||
        path === 'api/hud' ||
        path.startsWith('api/library/') ||
        (control.photos && path.startsWith('api/photos/'))
      ) {
        control.handle(req, res, path, origin).catch(() => res.destroy());
      } else return false;
      return true;
    },
    close() {
      leave();
      control.close();
    },
  };
}
