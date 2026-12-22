import { readFile, readFileSync } from 'node:fs';

export function localProfile(id, account) {
  const configured = /^[1-9]\d*$/.test(id) && Number.isSafeInteger(Number(id)) ? id : undefined;
  function play(res, user) {
    if (!user) return false;
    res.writeHead(302, { Location: '/?play&user=' + user, 'Cache-Control': 'no-store' }).end();
    return true;
  }
  // Signed out, the editor and the game are never loaded.
  function start(res) {
    res
      .writeHead(200, { 'Content-Type': 'text/html; charset=utf-8', 'Cache-Control': 'no-store' })
      .end(readFileSync(new URL('../start.html', import.meta.url)));
    return true;
  }
  return (req, res, { path, url, origin }) => {
    if (req.method !== 'GET') return false;
    if (path === 'index.html') {
      const plain = url?.search === '?play';
      if (!account) return plain && play(res, configured);
      if (!url.searchParams.has('play')) return false;
      return account
        .user(req, origin)
        .catch(() => {})
        .then((user) => (user ? plain && play(res, user.id) : start(res)));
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
