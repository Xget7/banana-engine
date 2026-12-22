// A control adapter with synthetic accounts, so the editor's side of sign-in needs no database.
export const version = 'banana-control-v1';
const builderman = { id: '156', name: 'builderman' };
const signedIn = (req) => /(^|; )synthetic=1/.test(req.headers.cookie || '');
let visits = 0;
let problem;

function go(res, location, headers = {}) {
  res.writeHead(302, { Location: location, ...headers }).end();
}
export function openAccount() {
  return {
    arrives: (_req, url) => url.pathname === '/auth/roblox/callback',
    async arrive(_req, res) {
      problem = visits++ ? undefined : 'Sign-in failed';
      go(res, '/?play', problem ? {} : { 'Set-Cookie': 'synthetic=1; Path=/; HttpOnly' });
    },
    handles: (_req, path) => path === 'auth/roblox' || path === 'auth/roblox/start',
    async handle(req, res, path) {
      if (path === 'auth/roblox/start') return go(res, '/auth/roblox/callback');
      if (req.method === 'DELETE')
        return res.writeHead(204, { 'Set-Cookie': 'synthetic=; Path=/; Max-Age=0' }).end();
      const player = signedIn(req) ? builderman : undefined;
      res.writeHead(200, { 'Content-Type': 'application/json' });
      res.end(JSON.stringify({ available: true, player, problem }));
      problem = undefined;
    },
    user: async (req) => (signedIn(req) ? builderman : undefined),
    portrait: async () => {},
    assetToken: async () => {},
  };
}
export async function handle(req, res, path) {
  if (!signedIn(req)) return res.writeHead(401).end();
  if (path === 'api/hud') return res.writeHead(200, { 'Content-Type': 'text/event-stream' });
  res.writeHead(200, { 'Content-Type': 'application/json' });
  res.end(JSON.stringify({ revision: 0, units: [], reviews: [] }));
}
