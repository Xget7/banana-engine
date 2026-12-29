export default function starbase() {
  return {
    title: 'Starbase',
    page: ['film.js'],
    files: [
      'depth.js',
      'exhaust.js',
      'steam.js',
      'optics.js',
      'ports.js',
      'temper.js',
      'steel.js',
      'coast.js',
    ],
    client: ['optics.luau'],
    server: ['hold.luau'],
    events: ['Launch'],
  };
}
