export default function starbase() {
  return {
    title: 'Starbase',
    page: ['film.js'],
    files: [
      'chapters.js',
      'combustion.js',
      'depth.js',
      'exhaust.js',
      'steam.js',
      'optics.js',
      'planet.js',
      'ports.js',
      'rays.js',
      'temper.js',
      'steel.js',
      'coast.js',
    ],
    client: ['optics.luau'],
    server: ['hold.luau'],
    events: ['Launch'],
  };
}
