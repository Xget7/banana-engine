import assert from 'node:assert/strict';
import test from 'node:test';
import { localProfile } from '../server/profile.mjs';

function request(id, search, path = 'index.html') {
  const res = {
    setHeader() {},
    writeHead(status, headers) {
      this.status = status;
      this.headers = headers;
      return this;
    },
    end() {},
  };
  const handled = localProfile(id)({ method: 'GET' }, res, { path, url: { search } });
  return handled && res;
}

test('only plain play links opt into the configured Roblox account', () => {
  const redirect = request('123', '?play');
  assert.equal(redirect.status, 302);
  assert.equal(redirect.headers.Location, '/?play&user=123');
  assert.equal(redirect.headers['Cache-Control'], 'no-store');
  for (const query of ['', '?play&user=456', '?play&user=123', '?play&debug']) {
    assert.equal(request('123', query), false);
  }
  for (const id of [undefined, '0', '../123', '123&debug', '9007199254740992']) {
    assert.equal(request(id, '?play'), false);
  }
});

test('other players cannot inherit the configured portrait', () => {
  assert.equal(request('123', '', 'avatar/456.png').status, 204);
  assert.equal(request('123', '', 'avatar/../123.png'), false);
});

test('a signed-in account opens the editor and anyone else gets the start screen', async () => {
  const visit = async (user, search = '?play') => {
    const res = {
      writeHead(status, headers) {
        this.answer = headers.Location || status;
        return this;
      },
      end(page) {
        this.page = String(page || '');
      },
    };
    const url = new URL('http://127.0.0.1:1/' + search);
    const details = { path: 'index.html', url, origin: url.origin };
    const handled = await localProfile('123', { user })({ method: 'GET' }, res, details);
    if (res.page) assert.match(res.page, /Sign in with Roblox/);
    return handled && res.answer;
  };
  const player = async () => ({ id: '156' });
  assert.equal(await visit(player), '/?play&user=156');
  assert.equal(await visit(player, '?play&user=156'), false);
  for (const search of ['?play', '?play&user=156', '?play&debug', '?play=']) {
    assert.equal(await visit(async () => {}, search), 200);
    assert.equal(await visit(() => Promise.reject(Error('down')), search), 200);
  }
});
