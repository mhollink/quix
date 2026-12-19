import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

// Keep the formal reference and the internals in their existing repository
// Markdown files. Generate frontmatter and website-relative links at build time.
export function renderDocument(source, { title, description, links = {} }) {
  // A single Markdown H1 becomes the Starlight page title instead.
  const body = source.replace(/^# [^\n]+\r?\n+/, '')
    // EBNF is not bundled by the syntax highlighter. Preserve the grammar
    // verbatim and use a plain text code fence in the generated page.
    .replace(/^```ebnf(?=\r?$)/gm, '```text')
    .replace(/\]\(([^)]+)\)/g, (original, href) =>
      Object.hasOwn(links, href) ? `](${links[href]})` : original,
    );
  return [
    '---',
    `title: ${JSON.stringify(title)}`,
    `description: ${JSON.stringify(description)}`,
    '---',
    '<!-- Generated from repository Markdown. Edit the original, not this file. -->',
    '',
    body,
  ].join('\n');
}

const docs = [
  {
    source: 'SPEC.md',
    output: 'reference/index.md',
    title: 'Language reference',
    description: 'The formal Quix language specification.',
    links: { 'wasm/README.md': '../internals/webassembly/' },
  },
  {
    source: 'ARCHITECTURE.md',
    output: 'internals/index.md',
    title: 'Interpreter architecture',
    description: 'How the Rust interpreter works, and why.',
  },
  {
    source: 'wasm/README.md',
    output: 'internals/webassembly.md',
    title: 'WebAssembly adapter',
    description: 'Build instructions, host API and execution model for Quix in the browser.',
  },
];

export async function syncDocs() {
  for (const { source, output, ...metadata } of docs) {
    const input = new URL(`../../${source}`, import.meta.url);
    const destination = fileURLToPath(new URL(`../src/content/docs/${output}`, import.meta.url));
    await mkdir(dirname(destination), { recursive: true });
    await writeFile(destination, renderDocument(await readFile(input, 'utf8'), metadata), 'utf8');
  }
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) await syncDocs();
