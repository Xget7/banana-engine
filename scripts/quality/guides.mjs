import { readFileSync } from 'node:fs';
import { posix as path } from 'node:path';
import GithubSlugger from 'github-slugger';
import { marked } from 'marked';
import { git, source } from './files.mjs';

const index = 'docs/README.md';
const headingText = (tokens) =>
  tokens.map((t) => (t.tokens ? headingText(t.tokens) : t.text)).join('');

function parseGuide(text) {
  const slugger = new GithubSlugger();
  const headings = new Set();
  const links = [];
  marked.walkTokens(marked.lexer(text), (token) => {
    if (token.type === 'heading') headings.add(slugger.slug(headingText(token.tokens)));
    if (token.type === 'link' || token.type === 'image') links.push(token.href);
  });
  return { headings, links };
}

export function checkGuides(paths, read, tracked = paths) {
  const errors = [];
  const guides = new Map();
  function guide(file) {
    if (!guides.has(file)) guides.set(file, parseGuide(read(file)));
    return guides.get(file);
  }

  function visit(file) {
    const next = new Set();
    if (!paths.has(file)) {
      errors.push(file + ' is missing');
      return next;
    }
    for (const href of guide(file).links) {
      if (/^(?:[a-z][\w+.-]*:|\/\/)/i.test(href)) continue;
      let name, anchor;
      try {
        const [url, fragment = ''] = href.split('#');
        name = decodeURIComponent(url.split('?')[0]);
        anchor = decodeURIComponent(fragment);
      } catch {
        errors.push(file + ' invalid link ' + href);
        continue;
      }
      const target = name ? path.join(path.dirname(file), name) : file;
      if (!paths.has(target)) {
        const dir = target.replace(/\/$/, '') + '/';
        if (![...paths].some((p) => p.startsWith(dir)))
          errors.push(file + ' missing target ' + href);
      } else if (target.endsWith('.md') && source(target)) {
        next.add(target);
        if (anchor && !guide(target).headings.has(anchor))
          errors.push(file + ' missing heading ' + href);
      }
    }
    return next;
  }

  for (const entry of ['README.md', 'AGENTS.md']) {
    if (!visit(entry).has(index)) errors.push(entry + ' must link to ' + index);
  }
  // Start at the index so a group of guides linking only to one another fails.
  const reached = new Set([index]);
  for (const file of reached) {
    for (const target of visit(file)) reached.add(target);
  }
  for (const file of tracked) {
    if (file.startsWith('docs/') && file.endsWith('.md') && !reached.has(file))
      errors.push(file + ' is unreachable from ' + index);
  }
  return errors;
}

if (import.meta.main) {
  const staged = process.argv.includes('--staged');
  const list = (...args) =>
    git('ls-files', '-z', ...args)
      .split('\0')
      .filter(Boolean);
  const tracked = new Set(list('--cached'));
  const paths = new Set(tracked);
  if (!staged) {
    // Follow new links while working, but leave unrelated untracked drafts alone.
    for (const file of list('--others', '--exclude-standard')) paths.add(file);
    for (const file of list('--deleted')) paths.delete(file);
  }
  const read = (file) => (staged ? git('show', ':' + file) : readFileSync(file, 'utf8'));
  const errors = checkGuides(paths, read, tracked);
  for (const issue of errors) console.error(issue);
  if (errors.length) process.exitCode = 1;
  else console.log('Documentation links and task index passed.');
}
