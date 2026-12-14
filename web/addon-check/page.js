// The add-on check's page side: once the game takes input, it fires the add-on's event with every kind of value,
// fires one the add-on does not name, asks the add-on's own route, and keeps K from the game while J goes through.
export function attach({ fire, ready }) {
  let started = false;
  return {
    read() {
      if (started || !ready()) return;
      started = true;
      const styled = getComputedStyle(document.documentElement)
        .getPropertyValue('--addon-check')
        .trim();
      fire('AddonCheck', 'values', 7, -2.5, true, 'quote " bracket ]] slash \\ accent é', styled);
      fire('Nope', 'never');
      fetch('addon-check/ping')
        .then((answer) => answer.text())
        .then((text) => fire('AddonCheck', 'route', text));
    },
    key(e) {
      if (e.code !== 'KeyK') return false;
      fire('AddonCheck', 'key', e.code);
      return true;
    },
  };
}
