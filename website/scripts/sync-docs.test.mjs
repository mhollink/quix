import assert from 'node:assert/strict';
import test from 'node:test';
import { renderDocument } from './sync-docs.mjs';

test('renderDocument adds metadata, removes the original H1, and maps known links', () => {
  const source = '# Specification\n\n**Revision:** 0.10.0\n\n[Adapter](wasm/README.md)\n\n[Other](https://example.com/)\n';
  const page = renderDocument(source, {
    title: 'Reference',
    description: 'Formal grammar',
    links: { 'wasm/README.md': '../internals/webassembly/' },
  });
  assert.match(page, /^---\ntitle: "Reference"\ndescription: "Formal grammar"\n---/);
  assert.ok(!page.includes('# Specification'));
  assert.ok(page.includes('**Revision:** 0.10.0'));
  assert.ok(page.includes('[Adapter](../internals/webassembly/)'));
  assert.ok(page.includes('[Other](https://example.com/)'));
});

test('unsupported grammar fence becomes plaintext without changing its code', () => {
  const source = '# Grammar\n\n```ebnf\nprogram = "END";\n```\n';
  const page = renderDocument(source, { title: 'Reference', description: 'Grammar' });
  assert.ok(page.includes('```text\nprogram = "END";\n```'));
});
