// Each instance has private scratch memory and the already compiled module.
// Rook main installs the codec platform. It never runs a game here.
importScripts('browser.js');
let ready;
self.onmessage = async ({ data }) => {
  if (data.module) {
    const mod = data.module;
    ready = Rook({
      instantiateWasm(imports, done) {
        const instance = new WebAssembly.Instance(mod, imports);
        done(instance, mod);
        return instance.exports;
      },
    });
    ready.catch(() => {});
    return;
  }
  const { id, kind, bytes, max } = data;
  try {
    const m = await ready;
    const at = m._reserve(bytes.length) >>> 0;
    m.HEAPU8.set(bytes, at);
    const start = performance.timeOrigin + performance.now();
    const size = m._decode_asset(kind) >>> 0;
    const ptr = m._ptr() >>> 0;
    const result = size && size <= max ? m.HEAPU8.slice(ptr, ptr + size) : null;
    const end = performance.timeOrigin + performance.now();
    postMessage({ id, bytes: result, start, end }, result ? [result.buffer] : []);
  } catch {
    // Force a worker error instead of leaving a rejected promise unobserved.
    setTimeout(() => {
      throw Error('Rook decode worker unavailable');
    }, 0);
  }
};
