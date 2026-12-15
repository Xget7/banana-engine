// Disposable lab tabs only. Read queries after the fence (Metal may finish a pass
// after later commands). Never replace the frame clock's own timestamp writes.
export function passProbe(device, mode, omit = '', controls) {
  const split = mode === 'split' || mode === 'detail';
  const detail = mode === 'detail';
  if (!device.features.has('timestamp-query')) throw Error('timestamp-query unavailable');
  const querySet = device.createQuerySet({ type: 'timestamp', count: 12 });
  const resolved = device.createBuffer({
    size: 96,
    usage: GPUBufferUsage.QUERY_RESOLVE | GPUBufferUsage.COPY_SRC,
  });
  const result = device.createBuffer({
    size: 96,
    usage: GPUBufferUsage.MAP_READ | GPUBufferUsage.COPY_DST,
  });
  const begin = GPUCommandEncoder.prototype.beginRenderPass;
  let labels = [],
    counts = {};
  function timed(encoder, descriptor, label, start = begin) {
    if (descriptor.timestampWrites || labels.includes(label))
      throw Error('unexpected pass ' + label);
    const i = 2 * labels.length;
    labels.push(label);
    return start.call(encoder, {
      ...descriptor,
      timestampWrites: { querySet, beginningOfPassWriteIndex: i, endOfPassWriteIndex: i + 1 },
    });
  }
  const compute = GPUCommandEncoder.prototype.beginComputePass;
  GPUCommandEncoder.prototype.beginComputePass = function (d) {
    return d?.label === 'rook light volume fill'
      ? timed(this, d, 'lightVolume', compute)
      : compute.call(this, d);
  };
  const create = device.createBuffer.bind(device);
  device.createBuffer = (descriptor) => {
    if (descriptor.label === 'rook light entries')
      counts.lightRebuilds = (counts.lightRebuilds || 0) + 1;
    return create(descriptor);
  };
  GPUCommandEncoder.prototype.beginRenderPass = function (d) {
    const main = d.label === 'rook parts';
    if (!main && d.label !== 'rook shadow map') return begin.call(this, d);
    const cut = main && split;
    const depth = d.depthStencilAttachment;
    const stencil = !!depth.stencilLoadOp;
    // Preserve all samples across the optional split, including glass stencil.
    const initial = cut
      ? {
          ...d,
          colorAttachments: d.colorAttachments.map((a) => ({
            ...a,
            storeOp: 'store',
            resolveTarget: undefined,
          })),
          depthStencilAttachment: {
            ...depth,
            depthStoreOp: 'store',
            ...(stencil && { stencilStoreOp: 'store' }),
          },
        }
      : d;
    let pass = timed(this, initial, main ? (cut ? 'beforeTransparency' : 'main') : 'shadow');
    let pipeline,
      section = 0;
    const cuts = detail
      ? [
          [/^rook (water|glass)/, 'waterAndGlass'],
          [/^rook (transparent|additive|on top)/, 'transparentAndGui'],
          [/^rook (ribbons|particles)/, 'effectsAndFinalGui'],
        ]
      : [[/^rook (transparent|water|glass|additive|on top)/, 'transparencyAndEffects']];
    const transition = (label) => {
      const next = section === cuts.length ? d : initial;
      pass.end();
      pass = timed(
        this,
        {
          ...next,
          colorAttachments: next.colorAttachments.map((a) => ({ ...a, loadOp: 'load' })),
          depthStencilAttachment: {
            ...next.depthStencilAttachment,
            depthLoadOp: 'load',
            ...(stencil && { stencilLoadOp: 'load' }),
          },
        },
        label,
      );
    };
    const states = new Map();
    const methods = {};
    return new Proxy(pass, {
      get: (_, name) =>
        (methods[name] ??= (...args) => {
          if (name === 'setPipeline') {
            pipeline = args[0].label;
            if (main && controls && pipeline === 'rook transparent tiled') {
              const control = controls.get(args[0]);
              if (!control) throw Error('missing tiled control pipeline');
              // Count the original draw family on both arms.
              args[0] = control;
            }
            if (cut && cuts[section]?.[0].test(pipeline)) {
              const label = cuts[section++][1];
              transition(label);
              for (const [method, values] of states.values()) pass[method](...values);
            }
          } else if (name.startsWith('draw')) {
            // A live diagnostic may suppress one pipeline family to bound its cost.
            // Never skip state changes or draws in a different pass.
            if (
              main &&
              omit &&
              (omit === 'glass' ? /^rook glass /.test(pipeline) : pipeline === 'rook ' + omit)
            ) {
              counts.omitted = (counts.omitted || 0) + 1;
              return;
            }
            const key = pipeline + ' ' + name;
            counts[key] = (counts[key] || 0) + 1;
          } else if (cut && section < cuts.length && name === 'end') {
            // The effects pipeline is optional. Flush MSAA into the original
            // resolve target even when no particle or ribbon was submitted.
            if (!detail || section !== 2)
              throw Error('missing pipeline for diagnostic split ' + cuts[section][1]);
            section++;
            transition('resolveOnly');
          } else if (cut && section < cuts.length && name.startsWith('set')) {
            const slot = name === 'setBindGroup' || name === 'setVertexBuffer' ? args[0] : '';
            // Dynamic offsets point into a WASM view that may expire before the split.
            if (name === 'setBindGroup' && args.length === 5)
              args = [args[0], args[1], args[2].slice(args[3], args[3] + args[4])];
            states.set(name + slot, [name, args]);
          }
          return pass[name](...args);
        }),
    });
  };
  return async () => {
    if (!labels.some((s) => s === 'main' || s === 'beforeTransparency'))
      throw Error('missing main query');
    const encoder = device.createCommandEncoder();
    const n = labels.length * 2;
    encoder.resolveQuerySet(querySet, 0, n, resolved, 0);
    encoder.copyBufferToBuffer(resolved, 0, result, 0, n * 8);
    device.queue.submit([encoder.finish()]);
    await result.mapAsync(GPUMapMode.READ);
    const ticks = new BigUint64Array(result.getMappedRange());
    const row = { ...passTimes(labels, ticks), counts };
    result.unmap();
    labels = [];
    counts = {};
    return row;
  };
}

// Time relative to the first valid sample. On tile-based GPUs a new pass can
// start before the preceding pass has finished. Do not sum these durations.
export function passTimes(labels, ticks) {
  const passes = {},
    spans = {};
  let origin;
  for (const [i, label] of labels.entries()) {
    const a = ticks[2 * i],
      b = ticks[2 * i + 1];
    if (a === 0n || b <= a) {
      passes[label] = spans[label] = null;
      continue;
    }
    origin ??= a;
    passes[label] = Number(b - a) / 1e6;
    spans[label] = [Number(a - origin) / 1e6, Number(b - origin) / 1e6];
  }
  return { passes, spans };
}
