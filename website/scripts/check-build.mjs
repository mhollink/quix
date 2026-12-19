import assert from 'node:assert/strict';
import { readFile, readdir, stat } from 'node:fs/promises';
import { join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';

// Smoke-test the actual generated static files exactly as GitHub Pages serves
// them (the /quix/ URL prefix does not exist inside the deployment artifact).
const dist = fileURLToPath(new URL('../dist/', import.meta.url));
const origin = 'https://mhollink.github.io';
const prefix = '/quix/';
const expected = [
  '', 'playground/', 'getting-started/', 'book/', 'book/source-format/', 'book/program-structure/',
  'book/variables/', 'book/expressions/', 'book/control-flow/', 'book/functions/',
  'book/collections/', 'book/pattern-matching/', 'book/modules/', 'book/pointers/',
  'book/parameters/', 'book/exceptions/', 'book/io/', 'book/diagnostics/',
  'examples/', 'reference/', 'internals/', 'internals/webassembly/', 'releases/',
];

async function isFile(path) {
  try { return (await stat(path)).isFile(); }
  catch (error) {
    if (error.code === 'ENOENT' || error.code === 'ENOTDIR') return false;
    throw error;
  }
}

for (const route of expected) {
  assert.ok(await isFile(join(dist, route, 'index.html')), `Missing route: ${prefix}${route}`);
}

async function htmlFiles(directory) {
  const entries = await readdir(directory, { withFileTypes: true });
  const result = await Promise.all(entries.map(async (entry) => {
    const path = join(directory, entry.name);
    return entry.isDirectory() ? htmlFiles(path) : entry.name.endsWith('.html') ? [path] : [];
  }));
  return result.flat();
}

for (const file of await htmlFiles(dist)) {
  const name = relative(dist, file);
  const html = await readFile(file, 'utf8');
  const page = new URL(prefix + name.replace(/index\.html$/, ''), origin);
  // Inspect generated navigation and asset URLs, not code samples or external
  // destinations. The special 404 canonical path is framework-generated.
  for (const match of html.matchAll(/<(a|img|script|link)\b[^>]*?\s(?:href|src)="([^"]+)"/g)) {
    const url = new URL(match[2], page);
    if (url.origin !== origin || (name === '404.html' && url.pathname === prefix + '404/')) continue;
    assert.ok(url.pathname.startsWith(prefix), `Wrong deployment base: ${name} -> ${url.href}`);
    const path = join(dist, decodeURIComponent(url.pathname.slice(prefix.length)));
    assert.ok(await isFile(path) || await isFile(join(path, 'index.html')),
      `Broken internal URL: ${name} -> ${url.pathname}`);
  }
}

const home = await readFile(join(dist, 'index.html'), 'utf8');
const examples = await readFile(join(dist, 'examples/index.html'), 'utf8');
assert.match(home, /href="\/quix\/playground\/"[^>]*>Try Quix online/);
assert.match(examples, /href="\/quix\/playground\/\?example=hello\.qx"[^>]*>Try in Playground/);
const assets = await readdir(join(dist, '_astro'));
const worker = assets.find((file) => file.startsWith('quix.worker') && file.endsWith('.js'));
const wasm = assets.find((file) => file.endsWith('.wasm'));
assert.ok(worker, 'Missing bundled interpreter worker');
assert.ok(wasm, 'Missing bundled WebAssembly module');
assert.deepEqual((await readFile(join(dist, '_astro', wasm))).subarray(0, 4), Buffer.from([0, 97, 115, 109]));
assert.match(await readFile(join(dist, '_astro', worker), 'utf8'), /quix_wasm_bg[^"'\s]*\.wasm/);

assert.ok(await isFile(join(dist, 'pagefind/pagefind.js')), 'Missing documentation search index');

console.log(`Verified ${expected.length} static routes, internal links/assets, search, playground links, and compiled worker/Wasm assets.`);

// Downloadable files must preserve all significant spacing and the final LF.
const examplesDir = fileURLToPath(new URL('../../examples/', import.meta.url));
for (const file of await readdir(examplesDir)) {
  const original = await readFile(join(examplesDir, file));
  const download = await readFile(join(dist, 'sources', file));
  assert.deepEqual(download, original, `Source download changed: ${file}`);
}
console.log('Verified byte-for-byte source downloads.');
