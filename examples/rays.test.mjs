import assert from 'node:assert/strict';
import { tmpdir } from 'node:os';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { openTab } from '../web/tab.mjs';

async function probe() {
  const { bindGeometry, intersection } = await import('/rays.js');
  const device = await (await navigator.gpu.requestAdapter()).requestDevice();
  try {
    const vertices = [];
    const indices = [];
    for (const z of [9, 1, 3, -1, 8, 6, 7, 2, 4, 5]) {
      for (const [x, y] of [
        [0, 0],
        [1, 0],
        [0, 1],
      ]) {
        indices.push(indices.length);
        vertices.push(x, y, z, 0, 0, 0, 1);
      }
    }
    const module = device.createShaderModule({
      code:
        intersection +
        `
      @group(0) @binding(0) var<storage,read_write> distances:array<f32,6>;
      @compute @workgroup_size(1) fn examine(){
        let o=vec3f(.2,.5,0.);
        let d=vec3f(0.,0.,1.);
        distances[0]=intersectRay(2u,o,d,30.,false).distance;
        distances[1]=intersectRay(2u,o,-d,30.,false).distance;
        distances[2]=intersectRay(2u,vec3f(.65,.65,0.),d,30.,false).distance;
        distances[3]=f32(intersectRay(2u,o,d,.95,true).facet);
        distances[4]=f32(intersectRay(2u,o,d,1.05,true).facet);
        distances[5]=intersectRay(2u,o+3.25*d,d,30.,false).distance;
      }
    `,
    });
    const diagnostics = (await module.getCompilationInfo()).messages.filter(
      (m) => m.type === 'error',
    );
    if (diagnostics.length)
      throw Error(diagnostics.map((m) => `${m.lineNum} ${m.message}`).join('\n'));
    const pipeline = await device.createComputePipelineAsync({
      layout: 'auto',
      compute: { module, entryPoint: 'examine' },
    });
    const target = device.createBuffer({
      size: 24,
      usage: GPUBufferUsage.STORAGE | GPUBufferUsage.COPY_SRC,
    });
    const readable = device.createBuffer({
      size: 24,
      usage: GPUBufferUsage.COPY_DST | GPUBufferUsage.MAP_READ,
    });
    const group = device.createBindGroup({
      layout: pipeline.getBindGroupLayout(0),
      entries: [
        { binding: 0, resource: { buffer: target } },
        ...bindGeometry(device, [{ body: 2, vertices, indices }]),
      ],
    });
    const encoder = device.createCommandEncoder();
    const pass = encoder.beginComputePass();
    pass.setPipeline(pipeline);
    pass.setBindGroup(0, group);
    pass.dispatchWorkgroups(1);
    pass.end();
    encoder.copyBufferToBuffer(target, 0, readable, 0, 24);
    device.queue.submit([encoder.finish()]);
    await readable.mapAsync(GPUMapMode.READ);
    return Array.from(new Float32Array(readable.getMappedRange()));
  } finally {
    device.destroy();
  }
}

test('secondary rays find the nearest surface on either face and stop at the light', async () => {
  const tab = await openTab({
    pagePath: 'play.js',
    profiles: tmpdir(),
    env: {
      ROBLOX_PACKAGES: fileURLToPath(new URL('starbase/packages/', import.meta.url)),
      ADDON: fileURLToPath(new URL('starbase/', import.meta.url)),
    },
  });
  try {
    await tab.until(
      'document.readyState==="complete" && location.protocol==="http:"',
      'world server',
    );
    const { result, exceptionDetails } = await tab.send('Runtime.evaluate', {
      expression: `(${probe})()`,
      awaitPromise: true,
      returnByValue: true,
    });
    if (exceptionDetails)
      assert.fail(exceptionDetails.exception?.description || exceptionDetails.text);
    const [front, back, miss, before, behind, inside] = result.value;
    assert.deepEqual([front, back, miss, before, inside], [1, 1, 30, 0, 0.75]);
    assert.ok(behind > 0);
  } finally {
    await tab.close();
  }
});
