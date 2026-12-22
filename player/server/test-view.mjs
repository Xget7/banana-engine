import { deliver, readable } from '../../web/photos/addon.mjs';

const identity = /^https:\/\/users\.roblox\.com\/v1\/(users\/\d+|usernames\/users)$/;
const refused = /^(shot|input|relay-stats|sync\/(?!place$).*)$/;

export function testView(control) {
  return {
    styles: ['design.css', 'city.css'],
    page: ['city.js', 'test-copy.js'],
    server: ['spawn.luau', 'models.luau'],
    client: ['arrival.luau'],
    events: ['CityModels'],
    route(req, res, { path, origin, json, id }) {
      const answer = (status, headers, body) => res.writeHead(status, headers).end(body);
      if (path === 'relay') {
        const url = req.headers['x-relay-url'] || '';
        const method = req.headers['x-relay-method'] || 'GET';
        if (deliver(() => control.testWorld(req, id, origin), url, answer)) return true;
        if (readable(method, url) || identity.test(url)) return false;
        answer(403, { 'x-relay-error': 'not content' });
      } else if (path === 'perf' || path === 'result') answer(200);
      else if (path === 'sync') json(200, {});
      else if (refused.test(path)) answer(404);
      else return false;
      return true;
    },
  };
}
