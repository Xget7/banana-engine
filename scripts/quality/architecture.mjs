import { lstatSync, readFileSync } from 'node:fs';
import { posix as path } from 'node:path';
import rust from '@ast-grep/lang-rust';
import { parse, registerDynamicLanguage } from '@ast-grep/napi';
import { files, git, owner } from './files.mjs';
import { allowed, layer } from './layers.mjs';

registerDynamicLanguage({ rust });
const nodes = (root, kind) => root.findAll({ rule: { kind } });
const named = (node) =>
  node.children().filter((child) => child.isNamed() && child.kind() !== 'comment');
const literal = (node) =>
  node && ['string', 'template_string'].includes(node.kind()) && !node.text().includes('${')
    ? node.text().slice(1, -1)
    : undefined;

// A host selects the optional control adapter at runtime. The editor cannot
// load the backend from a source path, even through a non-module file read.
function backend(spec) {
  return (
    /(?:^|\/)(?:banana-harness|@banana\/harness)(?:\/|$)/.test(spec) ||
    /^(?:control|crates\/kernel(?:-cli|-wasm)?|wasm\/(?:workshop|pkg))\//.test(spec)
  );
}
function resource(file, spec, node, fail) {
  if (!spec) return;
  const name = path.normalize(spec.replaceAll('\\', '/'));
  const resolved = path.join(path.dirname(file), name);
  const target = name.replace(/^(?:\.\.\/)+/, '');
  if (resolved.startsWith('../') || backend(target)) {
    fail(node, 'cannot load external resource ' + spec);
    return;
  }
  const from = owner(file);
  const to = owner(target);
  if (from === 'engine' && to === 'editor')
    fail(node, 'engine cannot load ' + spec + ' from editor');
}

function scripts(file, text, edge, fail) {
  if (file.endsWith('.html')) {
    for (const script of nodes(parse('Html', text).root(), 'script_element')) {
      const src = script
        .child(0)
        .text()
        .match(/\bsrc=["']([^"']+)["']/)?.[1];
      if (src) edge(src, script);
      const body = nodes(script, 'raw_text')[0];
      if (body) javascript(file, body.text(), edge, fail);
    }
  } else javascript(file, text, edge, fail);
}
function javascript(file, text, edge, fail) {
  const root = parse(file.endsWith('.tsx') ? 'Tsx' : 'TypeScript', text).root();
  for (const kind of ['import_statement', 'export_statement']) {
    for (const node of nodes(root, kind)) {
      const src = node.field('source');
      if (src) edge(literal(src), node);
    }
  }
  for (const kind of ['call_expression', 'new_expression']) {
    for (const node of nodes(root, kind)) {
      const name = (node.field('function') || node.field('constructor'))?.text();
      if (
        [
          'URL',
          'readFile',
          'readFileSync',
          'fs.readFile',
          'fs.readFileSync',
          'join',
          'resolve',
          'path.join',
          'path.resolve',
        ].includes(name)
      ) {
        const args = named(node.field('arguments'));
        const parts = /(?:^|\.)(?:join|resolve)$/.test(name) ? args : args.slice(0, 1);
        let prefix = '';
        for (const arg of parts) {
          let start = arg;
          while (start?.kind() === 'binary_expression') start = start.field('left');
          const value =
            start?.kind() === 'template_string'
              ? start.text().slice(1, -1).split('${')[0]
              : literal(start);
          prefix = value ? path.join(prefix, value) : '';
          resource(file, prefix, node, fail);
        }
      }
      if (!['import', 'require', 'importScripts', 'Worker'].includes(name)) continue;
      const args = named(node.field('arguments'));
      for (const arg of name === 'importScripts' ? args : args.slice(0, 1)) {
        const spec = literal(arg);
        if (spec !== undefined) {
          edge(
            ['Worker', 'importScripts'].includes(name) && !spec.startsWith('.')
              ? './' + spec
              : spec,
            node,
          );
        } else if (
          layer(file) !== 'tests' &&
          !(
            file === 'player/server/control.mjs' &&
            name === 'import' &&
            arg.text() === 'url.href'
          ) &&
          !(file === 'web/play.js' && arg.text() === "'./' + name") &&
          !(
            file === 'web/server/addon.mjs' &&
            arg.text() === "pathToFileURL(root + sep + 'addon.mjs').href"
          )
        ) {
          fail(node, 'dynamic module target must be declared at an add-on entry point');
        }
      }
    }
  }
}

function rustModules(file, text, fail) {
  const root = parse('rust', text).root();
  for (const kind of ['string_literal', 'raw_string_literal']) {
    for (const node of nodes(root, kind)) {
      resource(file, node.text().replace(/^r?#*"|"#*$/g, ''), node, fail);
    }
  }
}

export function inspect(sources, scope) {
  const issues = new Set();
  const generated = new Set(['web/draw.js', 'web/browser.js']);
  for (const [file, text] of sources) {
    const fail = (node, message) =>
      issues.add(file + ':' + (1 + (node?.range().start.line || 0)) + ' ' + message);
    if (file.endsWith('.rs')) {
      rustModules(file, text, fail);
      continue;
    }
    if (!/^(engine|web|player)\/.+\.(?:[cm]?js|jsx|tsx?|html)$/.test(file)) continue;
    const role = layer(file);
    if (!role) {
      fail(null, 'unclassified module. Assign a layer in scripts/quality/layers.mjs');
      continue;
    }
    scripts(
      file,
      text,
      (spec, node) => {
        if (!spec || spec.includes('\\')) {
          fail(node, 'invalid import path');
          return;
        }
        if (!spec.startsWith('.') && !spec.startsWith('/')) {
          if (
            file === 'player/interview/ui.jsx' &&
            ['react', 'react-dom', 'react-dom/client', 'motion/react'].includes(spec)
          )
            return;
          if (
            ['types', 'config', 'ui', 'utils'].includes(role) ||
            (role !== 'tests' && /\.(js|html)$/.test(file)) ||
            spec.startsWith('file:') ||
            backend(spec)
          )
            fail(node, role + ' cannot import ' + spec);
          return;
        }
        const name = spec.split(/[?#]/)[0];
        const domain = file.split('/')[0];
        const relative = path.join(path.dirname(file), name);
        // The lab mounts its own modules beside the tab's renderer and perf API.
        const mounted = file.startsWith('web/render-lab/') && /\.(js|html)$/.test(file);
        const base = spec.startsWith('/')
          ? path.join(domain, name)
          : mounted && !sources.has(relative)
            ? path.join('web', name)
            : relative;
        const target =
          [base, base + '.ts', base + '.js', base + '/index.ts'].find((f) => sources.has(f)) ||
          base;
        if (
          !sources.has(target) &&
          !generated.has(target) &&
          !(scope && owner(target) !== scope && allowed(file, target))
        ) {
          fail(node, 'missing module ' + target);
        } else if (!allowed(file, target)) {
          fail(node, `${role} cannot import ${target} (${layer(target) || 'outside domain'})`);
        }
      },
      fail,
    );
  }
  return [...issues];
}

export function loadSources(staged = false, scope) {
  const sources = new Map();
  for (const file of files(staged, scope)) {
    if (!/^(engine|web|player)\/.+\.(?:[cm]?js|jsx|tsx?|html|rs)$/.test(file)) continue;
    if (staged) sources.set(file, git('show', ':' + file));
    else if (lstatSync(file, { throwIfNoEntry: false })?.isFile())
      sources.set(file, readFileSync(file, 'utf8'));
  }
  return sources;
}
