import { parse } from '@ast-grep/napi';

const roles = new Set([
  'page',
  'title',
  'section',
  'item',
  'input',
  'body',
  'label',
  'meta',
  'status',
  'tag',
]);

export function checkTypography(file, css) {
  const shared = file === 'player/design.css';
  const root = parse('Css', css).root();
  const nodes = (kind) => root.findAll({ rule: { kind } });
  const issues = [];
  const seen = new Set();
  const report = (node, message) =>
    issues.push(file + ':' + (node.range().start.line + 1) + ' ' + message);
  for (const node of [...nodes('import_statement'), ...nodes('at_keyword')]) {
    if (/^@(import|font-face)\b/i.test(node.text()))
      report(node, 'Use the local system font from player/design.css');
  }
  for (const node of nodes('declaration')) {
    const prop = node.child(0).text();
    const value = node.text().split(':').slice(1).join(':').replace(/;$/, '').trim();
    if (prop.startsWith('--type-') || prop === '--font-ui') {
      const valid =
        prop === '--font-ui'
          ? value === 'system-ui, sans-serif'
          : roles.has(prop.slice(7)) && /^(400|600|700) .+var\(--font-ui\)$/.test(value);
      if (!shared || !valid || seen.has(prop))
        report(node, 'Define each shared type role once in player/design.css');
      seen.add(prop);
      continue;
    }
    if (!/^(font(-family|-size|-weight|-style)?|line-height)$/i.test(prop)) continue;
    if (
      prop === 'font' &&
      (value === 'inherit' || roles.has(/^var\(--type-(\w+)\)$/.exec(value)?.[1]))
    )
      continue;
    // This illustration uses em units as drawing coordinates and contains no text.
    if (
      file === 'player/city.css' &&
      prop === 'font-size' &&
      node.parent().parent().child(0).text() === '#joining.city .mascot'
    )
      continue;
    report(node, 'Use font: var(--type-…) or font: inherit. See DESIGN.md');
  }
  if (shared) {
    for (const prop of ['--font-ui', ...Array.from(roles, (role) => '--type-' + role)]) {
      if (!seen.has(prop)) issues.push(file + ' missing ' + prop);
    }
  }
  return issues;
}
