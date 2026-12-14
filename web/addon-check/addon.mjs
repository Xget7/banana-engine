// The add-on the tab's check plays (check.mjs `addon`): one of each thing an add-on can bring, each used once.
export default ({ manual }) => ({
  title: 'Add-on check',
  styles: ['check.css'],
  page: ['page.js'],
  server: ['server.luau'],
  client: ['client.luau'],
  events: ['AddonCheck'],
  files: ['note.txt'],
  pages: { note: 'note.html' },
  route(_req, res, { path }) {
    if (path !== 'addon-check/ping') return false;
    res.end(manual ? 'pong by hand' : 'pong');
    return true;
  },
});
