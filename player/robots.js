import { crewOrders } from './interview/runtime/crew.js';

export function attach({ canvas, fire, ready, viewport, wake }) {
  const still = matchMedia('(prefers-reduced-motion: reduce)');
  const present = new Map();
  let crew = [];
  let lit = '';
  let timer;
  function send() {
    clearTimeout(timer);
    if (!ready()) {
      timer = setTimeout(send, 250);
      return;
    }
    const orders = crewOrders(present, crew);
    if (!orders.length) return;
    wake();
    fire('CityRobots', 'calm', still.matches);
    for (const order of orders) fire('CityRobots', ...order);
    if (lit) fire('CityRobots', 'light', lit);
  }
  still.addEventListener('change', () => {
    if (ready()) fire('CityRobots', 'calm', still.matches);
  });
  document.addEventListener('banana-crew', ({ detail }) => {
    crew = detail;
    send();
  });
  document.addEventListener('banana-lit', ({ detail }) => {
    lit = detail ?? '';
    if (!ready()) return;
    wake();
    fire('CityRobots', 'light', lit);
  });
  return {
    read(lines) {
      for (const line of lines) {
        const found = line.match(
          /^client Output CITY_ROBOT (\w+) (?:away|(-?\d+) (-?\d+) (-?\d+))$/,
        );
        if (!found) continue;
        const [, role, x, y, height] = found;
        let spot = null;
        if (x) {
          const box = canvas.getBoundingClientRect();
          const scale = box.width / viewport()[0];
          spot = {
            x: box.left + x * scale,
            y: box.top + y * scale,
            height: height * scale,
            left: box.left,
            right: box.right,
          };
        }
        document.dispatchEvent(new CustomEvent('banana-spot', { detail: { role, spot } }));
      }
    },
  };
}
