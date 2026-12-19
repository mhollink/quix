import { defineConfig } from 'astro/config';
import starlight from '@astrojs/starlight';
import react from '@astrojs/react';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const grammar = JSON.parse(
  readFileSync(new URL('./src/grammars/quix.tmLanguage.json', import.meta.url), 'utf8'),
);

export default defineConfig({
  site: 'https://mhollink.github.io',
  base: '/quix',
  output: 'static',
  trailingSlash: 'always',
  build: { format: 'directory' },
  integrations: [
    react(),
    starlight({
      title: 'Quix;',
      description: 'The official documentation for an intentionally inconvenient programming language.',
      favicon: '/favicon.svg',
      social: [
        { icon: 'github', label: 'GitHub', href: 'https://github.com/mhollink/quix' },
      ],
      customCss: ['./src/styles/docs.css'],
      expressiveCode: {
        shiki: { langs: [grammar] },
        styleOverrides: { borderRadius: '0.375rem' },
      },
      sidebar: [
        'getting-started',
        { label: 'Playground', link: '/playground/' },
        {
          label: 'The Quix Book',
          items: [{ autogenerate: { directory: 'book' } }],
        },
        'examples',
        'reference',
        {
          label: 'Internals',
          items: ['internals', 'internals/webassembly'],
        },
        'releases',
      ],
    }),
  ],
  vite: {
    worker: { format: 'es' },
    server: {
      // Only repository sources are needed for the real, checked-in examples.
      fs: { allow: [fileURLToPath(new URL('../', import.meta.url))] },
    },
  },
});
