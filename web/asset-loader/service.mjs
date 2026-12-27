import { setTimeout as delay } from 'node:timers/promises';

const retryable = new Set([408, 429, 500, 502, 503, 504]);
const networkErrors = new Set([
  'ECONNRESET',
  'ECONNREFUSED',
  'EAI_AGAIN',
  'ENOTFOUND',
  'ENETUNREACH',
  'EHOSTUNREACH',
  'ETIMEDOUT',
  'EPIPE',
  'UND_ERR_CONNECT_TIMEOUT',
  'UND_ERR_HEADERS_TIMEOUT',
  'UND_ERR_BODY_TIMEOUT',
  'UND_ERR_SOCKET',
]);
const budget = 60000;

function failure(answer, binary) {
  if (answer.status !== 200 || binary) return retryable.has(answer.status) ? answer.status : 0;
  try {
    const data = JSON.parse(answer.body);
    const entries = Array.isArray(data) ? data : [data];
    let code = 0;
    for (const entry of entries) {
      if (!Array.isArray(entry?.errors)) continue;
      for (const error of entry.errors) {
        if (error?.code === 429) return 429;
        if (retryable.has(error?.code)) code = error.code;
        else if (!code) code = -1;
      }
    }
    return code;
  } catch {
    return 0;
  }
}

function retryAfter(headers, now) {
  const value = headers.find(([name]) => name === 'retry-after')?.[1]?.trim();
  if (!value) return 0;
  if (/^\d+$/.test(value)) {
    const ms = Number(value) * 1000;
    return Number.isSafeInteger(ms) ? ms : 0;
  }
  if (!value.endsWith('GMT')) return 0;
  return Math.max(0, Date.parse(value) - now) || 0;
}

export class AssetUnavailable extends Error {
  constructor(status, wait) {
    super('Asset unavailable after backoff (HTTP ' + status + ')');
    this.status = status;
    this.retryAfter = Math.ceil(wait / 1000);
  }
}

export function createAssetLoader({
  spacing = 10,
  binary = false,
  now = () => Date.now(),
  sleep = delay,
  random = Math.random,
} = {}) {
  const pending = new Map();
  const active = new Set();
  const stats = {
    attempts: 0,
    retries: 0,
    throttled: 0,
    recovered: 0,
    exhausted: 0,
    joined: 0,
    peak: 0,
    peakPerSecond: 0,
  };
  const starts = [];
  let interval = spacing;
  let tail = Promise.resolve();
  let next = 0;
  let paused = 0;
  let reason = 429;

  async function enter(deadline) {
    const previous = tail;
    const turn = Promise.withResolvers();
    tail = turn.promise;
    await previous;
    try {
      if (active.size >= 4) await Promise.race(active);
      for (;;) {
        const time = now();
        const start = Math.max(next, paused);
        if (paused > time && paused >= deadline) throw new AssetUnavailable(reason, paused - time);
        if (Math.max(start, time) >= deadline) throw new AssetUnavailable(504, 0);
        if (start <= time) break;
        await sleep(start - time);
      }
      const start = now();
      next = start + interval;
      while (starts.length && starts[0] <= start - 1000) starts.shift();
      stats.peakPerSecond = Math.max(stats.peakPerSecond, starts.push(start));
      const slot = Promise.withResolvers();
      active.add(slot.promise);
      stats.peak = Math.max(stats.peak, active.size);
      return () => {
        active.delete(slot.promise);
        slot.resolve();
      };
    } finally {
      turn.resolve();
    }
  }

  async function run(request) {
    const deadline = now() + budget;
    for (let attempt = 0; ; attempt++) {
      const leave = await enter(deadline);
      let wait;
      try {
        let answer, status;
        stats.attempts++;
        if (attempt) stats.retries++;
        try {
          const remaining = Math.max(1, deadline - now());
          answer = await request(
            AbortSignal.timeout(binary ? remaining : Math.min(15000, remaining)),
          );
          status = failure(answer, binary);
        } catch (error) {
          if (error.name === 'TimeoutError') status = 504;
          else if (networkErrors.has(error.cause?.code ?? error.code)) status = 502;
          else throw error;
        }
        if (!retryable.has(status)) {
          if (now() >= paused) interval = Math.max(spacing, Math.floor(interval * 0.9));
          if (attempt && !status && answer.status === 200) stats.recovered++;
          return answer;
        }
        const time = now();
        const after = answer ? retryAfter(answer.headers, time) : 0;
        wait = Math.max(after, Math.floor(500 * 2 ** attempt * (1 + random())));
        if (status === 429) {
          stats.throttled++;
          if (time >= paused) interval = Math.min(500, Math.max(100, interval * 2));
        }
        if ((status === 429 || after) && time + wait > paused) {
          paused = time + wait;
          reason = status;
        }
        if (attempt >= 2 || time + wait >= deadline) throw new AssetUnavailable(status, wait);
      } finally {
        leave();
      }
      await sleep(wait);
    }
  }

  function load(key, request) {
    if (pending.has(key)) {
      stats.joined++;
      return pending.get(key);
    }
    const result = run(request)
      .catch((error) => {
        if (error instanceof AssetUnavailable) stats.exhausted++;
        throw error;
      })
      .finally(() => pending.delete(key));
    pending.set(key, result);
    return result;
  }
  load.stats = () => ({ ...stats, interval, active: active.size, pending: pending.size });
  return load;
}
