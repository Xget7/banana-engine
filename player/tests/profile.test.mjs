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

test('a signed-in account comes before the configured one, which stands in when accounts are down', async () => {
  const visit = async (user) => {
    const res = {
      writeHead(_status, headers) {
        this.location = headers.Location;
        return this;
      },
      end() {},
    };
    const details = { path: 'index.html', url: { search: '?play' }, origin: 'http://127.0.0.1:1' };
    const handled = await localProfile('123', { user })({ method: 'GET' }, res, details);
    return handled && res.location;
  };
  assert.equal(await visit(async () => ({ id: '156' })), '/?play&user=156');
  assert.equal(await visit(async () => undefined), '/?play&user=123');
  assert.equal(await visit(() => Promise.reject(Error('down'))), '/?play&user=123');
});
