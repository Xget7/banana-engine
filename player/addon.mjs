// The editor runs beside the shared web player. Keep all city-specific routes here.

import { inspect, modelResponse } from './server/model-server.mjs';
import { opening } from './server/opening.mjs';
import { world as fixture } from './server/world.mjs';

export default async function bananaEngine({ manual, world }) {
  const showOpening = opening(world || fixture, manual);
  const control = await import(
    process.env.CITY_CONTROL || new URL('../control/proxy.mjs', import.meta.url)
  ).catch(() => null);
  return {
    world: fixture,
    title: 'BananaEngine | Banana',
    styles: ['design.css', 'city.css', 'planner.css'],
    page: ['city.js', 'models.js', 'items.js', 'planner.js'],
    server: ['spawn.luau', 'items.luau', 'models.luau', 'planner.luau', 'crew-motion.luau'],
    client: ['arrival.luau', 'crew-motion.luau', 'crew-review.luau', 'review-models.luau'],
    events: ['CityPlanner', 'CityModels', 'CityItems'],
    files: [
      'banana.svg',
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
    route(req, res, { path, whole, origin, json }) {
      if (path === 'opening') showOpening(req, res, whole);
      else if (path === 'model-inspect') inspect(req, json);
      else if (path === 'relay' && req.method === 'POST') return modelResponse(req, res);
      else if (path === 'api/turn' || path === 'api/hud') {
        if (!control) res.writeHead(503).end();
        else control.handle(req, res, path, origin).catch(() => res.destroy());
      } else return false;
      return true;
    },
    close() {
      control?.shutdown?.();
    },
  };
}
