// The checked-in Quix examples are the single source of truth for both
// the website and the CLI. Vite imports them as text at build time.
const sources = import.meta.glob('../../../examples/*.{qx,qxh,qxm}', {
  eager: true,
  query: '?raw',
  import: 'default',
}) as Record<string, string>;

export function example(file: string): string {
  const source = sources[`../../../examples/${file}`];
  if (source === undefined) throw new Error(`Unknown Quix example: ${file}`);
  return source;
}

export const exampleFiles = Object.keys(sources).map((path) => path.split('/').at(-1)!);
