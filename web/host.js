// What the simulation module imports from the worker it runs in: the tab's network.
addToLibrary({
  decoder_start: function (kind, ptr, size) {
    return (
      Module['decodePool']?.start(kind, HEAPU8.subarray(ptr >>> 0, (ptr >>> 0) + size), true) || 0
    );
  },
  decoder_cancel: function (id) {
    Module['decodePool']?.cancel(id);
  },
  decoder_take__deps: ['malloc'],
  decoder_take: function (id, len) {
    const bytes = Module['decodePool']?.take(id);
    len >>>= 0;
    if (!bytes) {
      HEAPU32[len >>> 2] = bytes === null ? 0 : 1;
      return 0;
    }
    const ptr = _malloc(bytes.length) >>> 0;
    if (ptr) HEAPU8.set(bytes, ptr);
    HEAPU32[len >>> 2] = ptr ? bytes.length : 1;
    return ptr;
  },
  // Answers that arrived for requests that didn't wait, and the requests on their way, by what was asked.
  $relayed: { answers: new Map(), asked: new Set(), swept: 0 },
  // How many requests may be on their way at once: the browser sends six at a time to one server.
  $RELAY_AT_ONCE: 12,
  // An answer nobody read for this long is dropped. A job reads all of its answers when its last one arrives.
  $RELAY_KEPT_MS: 8000,
  // u32 status (0 when there was no answer), u32 header bytes, the answer's headers as "name: value\r\n" lines
  // (or why there was none), then its body; in a buffer the caller frees.
  $relayPack__deps: ['malloc'],
  $relayPack: function (status, head, bytes, lenOut) {
    const headBytes = new TextEncoder().encode(head);
    const total = 8 + headBytes.length + bytes.length;
    const out = _malloc(total) >>> 0;
    HEAPU32[out >>> 2] = status;
    HEAPU32[(out >>> 2) + 1] = headBytes.length;
    HEAPU8.set(headBytes, out + 8);
    HEAPU8.set(bytes, out + 8 + headBytes.length);
    HEAPU32[lenOut >>> 2] = total;
    return out;
  },
  relay_send__deps: ['$relayed', '$relayPack', '$RELAY_AT_ONCE', '$RELAY_KEPT_MS'],
  // Send one request through the page's server (relay.mjs).
  // `meta` is "METHOD\nURL" and then a "name: value" line per header.
  //
  // With `wait`, it blocks until the answer is here: Rook's network is a call that returns the answer, and a
  // worker may block.
  //
  // Without, a request not answered yet is sent on its way and 0 is returned at once; the same call later
  // returns the answer. So a frame is never held up by a file, and several files arrive at a time. The answers
  // arrive between the worker's messages, when it is not running the game.
  relay_send: function (meta, metaLen, body, bodyLen, wait, lenOut) {
    // Wasm i32 pointers can arrive as negative JS numbers above 2 GiB.
    meta >>>= 0;
    body >>>= 0;
    lenOut >>>= 0;
    const asked = UTF8ToString(meta, metaLen),
      lines = asked.split('\n');
    const headers = { 'x-relay-method': lines[0], 'x-relay-url': lines[1] };
    for (const line of lines.slice(2)) {
      const cut = line.indexOf(': ');
      if (cut > 0) headers['x-relay-h-' + line.slice(0, cut)] = line.slice(cut + 2);
    }
    const sent = bodyLen ? HEAPU8.slice(body, body + bodyLen) : null;
    if (wait) {
      let status = 0,
        head = '',
        bytes = new Uint8Array(0);
      try {
        const xhr = new XMLHttpRequest();
        xhr.open('POST', 'relay', false);
        xhr.responseType = 'arraybuffer';
        for (const name in headers) xhr.setRequestHeader(name, headers[name]);
        xhr.send(sent);
        if (xhr.getResponseHeader('x-relay')) {
          status = xhr.status;
          head = xhr.getAllResponseHeaders();
          bytes = new Uint8Array(xhr.response);
        } else {
          head = xhr.getResponseHeader('x-relay-error') || 'the relay answered ' + xhr.status;
        }
      } catch (e) {
        head = String(e);
      }
      return relayPack(status, head, bytes, lenOut);
    }
    const now = performance.now(),
      key = asked + '\n\n' + (sent ? Array.from(sent).join(',') : '');
    if (now - relayed.swept > 1000) {
      relayed.swept = now;
      for (const [old, answer] of relayed.answers)
        if (now - answer.read > RELAY_KEPT_MS) relayed.answers.delete(old);
    }
    const answer = relayed.answers.get(key);
    if (answer) {
      answer.read = now;
      return relayPack(answer.status, answer.head, answer.bytes, lenOut);
    }
    if (!relayed.asked.has(key) && relayed.asked.size < RELAY_AT_ONCE) {
      relayed.asked.add(key);
      // Roblox saying to slow down (429) is asked again after the wait it names, a few times.
      const ask = (tries) =>
        fetch('relay', { method: 'POST', headers, body: sent }).then(
          async (got) => {
            if (!got.headers.get('x-relay'))
              return {
                status: 0,
                head: got.headers.get('x-relay-error') || 'the relay answered ' + got.status,
                bytes: new Uint8Array(0),
              };
            if (got.status === 429 && tries < 3) {
              const seconds = Math.min(30, +got.headers.get('retry-after') || 2 << tries);
              return new Promise((later) => setTimeout(later, seconds * 1000)).then(() =>
                ask(tries + 1),
              );
            }
            let head = '';
            for (const [name, value] of got.headers) head += name + ': ' + value + '\r\n';
            return { status: got.status, head, bytes: new Uint8Array(await got.arrayBuffer()) };
          },
          (e) => ({ status: 0, head: String(e), bytes: new Uint8Array(0) }),
        );
      // Sum of elapsed times, including retries and browser queueing.
      // Requests overlap. This is not time the simulation was blocked.
      ask(0)
        .catch((e) => ({ status: 0, head: String(e), bytes: new Uint8Array(0) }))
        .then((answer) => {
          Module['relayIO'] = (Module['relayIO'] || 0) + performance.now() - now;
          answer.read = performance.now();
          relayed.answers.set(key, answer);
          relayed.asked.delete(key);
        });
    }
    HEAPU32[lenOut >>> 2] = 0;
    return 0;
  },
});
