const work = 8000000000000001;

export function attach({ fire, ready }) {
  let inserted = false;
  window.bananaTest = 'loading';
  return {
    read(lines) {
      if (!inserted && ready()) {
        inserted = true;
        fire('CityModels', 'insert', work, true, true, true);
      }
      for (const line of lines) {
        const [, state] = line.match(/^server Output CITY_MODEL \d+ (ready|error)/) || [];
        if (state) window.bananaTest = state === 'ready' ? 'playing' : 'failed';
      }
    },
  };
}
