import type { APIRoute, GetStaticPaths } from 'astro';
import { example, exampleFiles } from '../../lib/examples';

// Generate exact .qx/.qxh/.qxm files. Code block copy controls may omit
// the final newline, which Quix requires, so offer unmodified downloads.
export const getStaticPaths: GetStaticPaths = () =>
  exampleFiles.map((file) => ({ params: { file }, props: { source: example(file) } }));

export const GET: APIRoute = ({ props }) =>
  new Response(props.source, {
    headers: { 'Content-Type': 'text/plain; charset=utf-8' },
  });
