import http from 'node:http';

const real = globalThis.fetch;
const oauth = 'https://apis.roblox.com/oauth/v1/';
globalThis.fetch = async (url, init) => {
  if (!String(url).startsWith(oauth)) return real(url, init);
  const path = String(url).slice(oauth.length);
  if (path === 'token')
    return Response.json({
      access_token: 'access',
      refresh_token: 'refresh',
      expires_in: 899,
      scope: 'openid profile',
    });
  if (path === 'userinfo') return Response.json({ sub: '156', preferred_username: 'builderman' });
  return new Response('');
};
const { writeHead } = http.ServerResponse.prototype;
let visits = 0;
http.ServerResponse.prototype.writeHead = function (status, headers, ...rest) {
  if (headers?.Location?.startsWith(oauth + 'authorize')) {
    const query = new URL(headers.Location).searchParams;
    const state = visits++ ? query.get('state') : 'forged';
    headers.Location =
      query.get('redirect_uri') + '?' + new URLSearchParams({ code: 'once', state });
  }
  return writeHead.call(this, status, headers, ...rest);
};
