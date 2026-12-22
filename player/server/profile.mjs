import { readFile } from 'node:fs';

export function localProfile(id, account) {
  const configured = /^[1-9]\d*$/.test(id) && Number.isSafeInteger(Number(id)) ? id : undefined;
  function play(res, user) {
    if (!user) return false;
    res.writeHead(302, { Location: '/?play&user=' + user, 'Cache-Control': 'no-store' }).end();
    return true;
  }
  return (req, res, { path, url, origin }) => {
    if (req.method !== 'GET') return false;
    if (path === 'index.html' && url?.search === '?play') {
      if (!account) return play(res, configured);
      return account.user(req, origin).then(
        (user) => play(res, user?.id ?? configured),
        () => play(res, configured),
      );
    }
    if (!/^avatar\/[1-9]\d*\.png$/.test(path)) return false;
    res.setHeader('Cache-Control', 'no-store');
    const photo = (bytes) =>
      bytes
        ? res.writeHead(200, { 'Content-Type': 'image/png' }).end(bytes)
        : res.writeHead(204).end();
    if (account) {
      const id = path.slice('avatar/'.length, -'.png'.length);
      account
        .portrait(req, origin, id)
        .catch(() => {})
        .then((bytes) => (bytes ? photo(bytes) : local()));
    } else local();
    return true;

    function local() {
      if (!configured || path !== 'avatar/' + configured + '.png') {
        return photo();
      }
      readFile(
        new URL('../../out/avatars/' + configured + '.png', import.meta.url),
        (error, bytes) => {
          if (error && error.code !== 'ENOENT') res.writeHead(500).end();
          else photo(bytes);
        },
      );
    }
  };
}
