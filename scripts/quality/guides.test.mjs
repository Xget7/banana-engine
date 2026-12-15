import assert from 'node:assert/strict';
import test from 'node:test';
import { checkGuides } from './guides.mjs';

function check(entries) {
  const files = new Map([
    ['AGENTS.md', '[Index](docs/README.md)'],
    ['README.md', '[Index](docs/README.md)'],
    ['docs/README.md', '[Guide](team/guide.md#run-it-1)'],
    ['docs/team/guide.md', '# Run it\n\n## Run it\n\n[Back](../README.md)'],
    ...entries,
  ]);
  return checkGuides(new Set(files.keys()), (file) => files.get(file));
}

test('guides resolve nested paths, fragments, references and images without reading code examples', () => {
  assert.deepEqual(
    check([
      [
        'docs/team/guide.md',
        [
          '# Run it',
          '## Run it',
          '[Back](../README.md)',
          '[Here](#run-it)',
          '[Code][src]',
          '![asset](pic%201.png)',
          '[External](https://example.org/)',
          '`[inline](missing)`',
          '```',
          '[example](missing)',
          '```',
          '',
          '[src]: ../../player/',
        ].join('\n'),
      ],
      ['docs/team/pic 1.png', ''],
      ['player/app.js', ''],
    ]),
    [],
  );
});

test('diagnostics name broken targets, missing headings and unreachable cycles', () => {
  const issues = check([
    ['AGENTS.md', '# Instructions'],
    ['docs/team/guide.md', '# Run it\n[Bad](absent.md) ![Missing](a.png) [Invalid](%XX)'],
    ['docs/a.md', '[B](b.md)'],
    ['docs/b.md', '[A](a.md)'],
  ]).join('\n');
  for (const detail of [
    'AGENTS.md',
    'guide.md#run-it-1',
    'absent.md',
    'a.png',
    '%XX',
    'docs/a.md',
    'docs/b.md',
  ])
    assert.ok(issues.includes(detail), detail);
});
