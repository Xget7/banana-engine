import { readFile } from 'node:fs';

export function localProfile(id) {
  const configured = /^[1-9]\d*$/.test(id) && Number.isSafeInteger(Number(id));
  return (req, res, { path, url }) => {
    if (req.method !== 'GET') return false;
    if (configured && path === 'index.html' && url?.search === '?play') {
      res.writeHead(302, { Location: '/?play&user=' + id, 'Cache-Control': 'no-store' }).end();
      return true;
    }
    if (!/^avatar\/[1-9]\d*\.png$/.test(path)) return false;
    res.setHeader('Cache-Control', 'no-store');
    if (!configured || path !== 'avatar/' + id + '.png') {
      res.writeHead(204).end();
      return true;
    }
    readFile(new URL('../../out/avatars/' + id + '.png', import.meta.url), (error, photo) => {
      if (error) res.writeHead(error.code === 'ENOENT' ? 204 : 500).end();
      else res.writeHead(200, { 'Content-Type': 'image/png' }).end(photo);
    });
    return true;
  };
}
