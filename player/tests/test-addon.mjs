// Only the isolated checks load this add-on. Serve fixture assets locally so no
// test writes into the shared relay cache or depends on the asset service.
import { readFileSync } from 'node:fs';
import bananaEngine from '../addon.mjs';

const tool =
  '<roblox version="4"><Item class="Tool" referent="RBX1"><Properties><string name="Name">Pearl</string></Properties><Item class="Part" referent="RBX2"><Properties><string name="Name">Handle</string></Properties><Item class="Script" referent="RBX3"><Properties><ProtectedString name="Source">print("CITY_ITEM unexpected")</ProtectedString></Properties></Item></Item></Item></roblox>';
export default async (context) => {
  const city = await bananaEngine(context);
  const fixtures = new Map([
    ['45678901', readFileSync(new URL('model-test.rbxmx', import.meta.url))],
    ['123456789012345', tool],
  ]);
  return {
    ...city,
    page: [...city.page, 'driver.js'],
    route(req, res, details) {
      if (details.path === 'relay') {
        const url = req.headers['x-relay-url'];
        for (const [id, bytes] of fixtures) {
          const location = 'https://test.rbxcdn.com/' + id;
          if (url === 'https://assetdelivery.roblox.com/v2/assetId/' + id || url === location) {
            res.writeHead(200, { 'x-relay': '1', 'content-type': 'application/octet-stream' });
            res.end(
              url === location
                ? bytes
                : JSON.stringify({ locations: [{ assetFormat: 'source', location }] }),
            );
            return true;
          }
        }
      }
      return city.route(req, res, details);
    },
  };
};
