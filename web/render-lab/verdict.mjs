// check.mjs can legitimately pass with an unavailable fixture. A benchmark
// claiming full coverage must additionally see every expected case exactly once.
const expected = {
  correct:
    'walk prompt jump fall drive model align slide talk pose mouse pointer resize dense light skin backpack user relay opencloud sync roblox addon manual',
  timed: 'look perf load sound',
};

export function verdict(tier, result) {
  const lines = Array.from(result.stdout.matchAll(/^(PASS|FAIL) (\w+): (.*)$/gm));
  const cases = Object.fromEntries(
    lines.map(([, status, name, details]) => {
      // The stock model test also passes if only one of two file types exists.
      const partial = name === 'model' && !details.endsWith('inserted from .rbxm and .rbxmx');
      return [name, details.includes('skipped') || partial ? 'SKIP' : status];
    }),
  );
  const required = expected[tier].split(' ');
  const n = Object.keys(cases).length;
  const passed =
    result.status === 0 &&
    lines.length === n &&
    n === required.length &&
    required.every((name) => cases[name] === 'PASS') &&
    result.stdout.trimEnd().endsWith(n + ' of ' + n + ' PASS');
  return { passed, cases };
}

export function verifyWorkers(read, log) {
  const lines = log.split('\n');
  return expected.correct.split(' ').every((name) => {
    try {
      const child = JSON.parse(read(name));
      if (child?.status !== 0 || typeof child.stdout !== 'string') return false;
      const first = child.stdout.split('\n')[0];
      return (
        first.startsWith('PASS ' + name + ': ') &&
        lines.includes(first) &&
        child.stdout.trimEnd().endsWith('1 of 1 PASS')
      );
    } catch {
      return false;
    }
  });
}
