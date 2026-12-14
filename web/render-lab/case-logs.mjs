// The stock JOBS reporter prints only each child's first line. Observe the
// existing workers without modifying the checked copy or any test arguments.
import { channel } from 'node:diagnostics_channel';
import { writeFileSync } from 'node:fs';
import { resolve } from 'node:path';

channel('child_process').subscribe(({ process: worker }) => {
  worker.once('spawn', () => {
    const [, file, name] = worker.spawnargs;
    if (file !== resolve('check.mjs') || !/^\w+$/.test(name)) return;
    let stdout = '';
    worker.stdout.on('data', (chunk) => {
      stdout += chunk;
    });
    worker.once('close', (status) => {
      writeFileSync('../case-' + name + '.json', JSON.stringify({ status, stdout }), {
        flag: 'wx',
      });
    });
  });
});
