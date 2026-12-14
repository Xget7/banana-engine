// Classic worker script. A slot owns at most one job, including its unread
// result. Saturation leaves work on the serial path with its normal slice.
// No JS queue of resources waiting for another queue of resources.
globalThis.DecodePool = class DecodePool {
  constructor(
    module,
    {
      cores = navigator.hardwareConcurrency || 2,
      memory = navigator.deviceMemory || 4,
      focused = true,
      spawn = () => new Worker('decode-worker.js'),
      timeout = 15000,
      idleMs = 30000,
    } = {},
  ) {
    this.module = module;
    this.spawn = spawn;
    this.timeout = timeout;
    this.idleMs = idleMs;
    this.slots = [];
    this.next = 0;
    this.focused = focused;
    this.capacity = Math.max(0, Math.min(cores - 2, memory <= 2 ? 1 : memory <= 4 ? 3 : 6));
    this.limit = focused ? this.capacity : Math.min(1, this.capacity);
    this.inputBytes = 0;
    this.outputBytes = 0;
    this.slow = this.fast = 0;
    this.counters = {
      peak: 0,
      dispatched: 0,
      completed: 0,
      fallbacks: 0,
      failedWorkers: 0,
      peakInputBytes: 0,
      peakOutputBytes: 0,
      workerMs: 0,
      workersUsed: 0,
      overlap: false,
    };
  }
  focus(active) {
    this.focused = active;
    this.limit = active ? this.capacity : Math.min(1, this.capacity);
    this.slow = this.fast = 0;
  }
  frame(ms) {
    if (!this.focused || !this.capacity) return;
    if (ms > 40) {
      this.fast = 0;
      if (++this.slow >= 4) {
        this.limit = Math.max(Math.min(2, this.capacity), this.limit - 1);
        this.slow = 0;
      }
    } else {
      this.slow = 0;
      if (ms < 24 && ++this.fast >= 16) {
        this.limit = Math.min(this.capacity, this.limit + 1);
        this.fast = 0;
      }
    }
  }
  stats() {
    return {
      ...this.counters,
      active: this.slots.filter((s) => s.job).length,
      capacity: this.capacity,
      limit: this.limit,
      resident: this.slots.filter((s) => !s.dead).length,
      focused: this.focused,
    };
  }
  fail(s) {
    if (s.dead) return;
    s.dead = true;
    this.counters.failedWorkers++;
    s.worker?.terminate();
    if (s.job) {
      clearTimeout(s.job.timer);
      s.job.result = undefined;
    }
  }
  create() {
    const s = {};
    this.slots.push(s);
    try {
      s.worker = this.spawn();
      s.worker.onerror = s.worker.onmessageerror = (e) => {
        e.preventDefault?.();
        this.fail(s);
      };
      s.worker.onmessage = ({ data }) => {
        if (s.dead || !s.job || data.id !== s.job.id) return;
        clearTimeout(s.job.timer);
        const { start, end, bytes } = data;
        // Use absolute monotonic timestamps: workers have distinct time origins.
        this.counters.workerMs += end - start;
        if (!s.used) {
          s.used = true;
          this.counters.workersUsed++;
        }
        for (const other of this.slots) {
          if (other !== s && other.start < end && other.end > start) this.counters.overlap = true;
        }
        s.start = start;
        s.end = end;
        if (bytes?.length && bytes.length <= this.outputLimit) {
          s.job.result = bytes;
          this.outputBytes += bytes.length;
          this.counters.peakOutputBytes = Math.max(this.counters.peakOutputBytes, this.outputBytes);
        } else s.job.result = undefined;
      };
      s.worker.postMessage({ module: this.module });
    } catch {
      this.fail(s);
    }
    return s;
  }
  // Upper bounds apply to the transport, not temporary decoder allocations.
  get outputLimit() {
    return 16 * 1024 * 1024;
  }
  start(kind, input) {
    if (!this.limit || input.length < 4096 || input.length > 4 * 1024 * 1024) return 0;
    const active = this.slots.filter((s) => s.job).length;
    if (active >= this.limit) return 0;
    const s =
      this.slots.find((slot) => !slot.dead && !slot.job) ||
      (this.slots.length < this.capacity && this.create());
    if (!s || s.dead) return 0;
    this.next = (this.next + 1) >>> 0 || 1;
    const id = this.next;
    clearTimeout(s.idleTimer);
    const bytes = input.slice();
    s.job = {
      id,
      size: bytes.length,
      result: null,
      timer: setTimeout(() => this.fail(s), this.timeout),
    };
    this.inputBytes += bytes.length;
    this.counters.peakInputBytes = Math.max(this.counters.peakInputBytes, this.inputBytes);
    this.counters.peak = Math.max(this.counters.peak, active + 1);
    this.counters.dispatched++;
    try {
      s.worker.postMessage({ id, kind, bytes, max: this.outputLimit }, [bytes.buffer]);
    } catch {
      this.fail(s);
    }
    return id;
  }
  retire(s) {
    // WASM memory grows but never shrinks. Retire idle instances after a
    // burst rather than keeping their high-water marks for the whole game.
    if (s.dead) return;
    s.idleTimer = setTimeout(() => {
      const index = this.slots.indexOf(s);
      if (index < 0 || s.job) return;
      this.slots.splice(index, 1);
      s.worker.terminate();
    }, this.idleMs);
    s.idleTimer.unref?.();
  }
  // null means pending, undefined invokes Rook's synchronous fallback.
  take(id) {
    const s = this.slots.find((slot) => slot.job?.id === id);
    if (!s) return;
    const { result, size } = s.job;
    if (result === null) return null;
    this.inputBytes -= size;
    this.outputBytes -= result?.length || 0;
    this.counters[result ? 'completed' : 'fallbacks']++;
    s.job = null;
    this.retire(s);
    return result;
  }
  cancel(id) {
    const s = this.slots.find((slot) => slot.job?.id === id);
    if (!s) return;
    clearTimeout(s.job.timer);
    if (s.job.result === null) {
      // A synchronous wait or a dropped owner cannot accept the reply.
      s.worker.terminate();
      this.slots.splice(this.slots.indexOf(s), 1);
    }
    this.inputBytes -= s.job.size;
    this.outputBytes -= s.job.result?.length || 0;
    s.job = null;
    if (this.slots.includes(s)) this.retire(s);
  }
};
