import { example, exampleFiles } from '../lib/examples';
import type { Project } from './project';

export const programs = exampleFiles.filter((file) => file.endsWith('.qx')).sort();

const sampleInput: Record<string, string> = {
  'input.qx': 'Ada\n',
  'permit.qx': 'Ada\n3\nPERHAPS\n',
};

export function loadExample(file: string | null): Project {
  const main = file && programs.includes(file) ? file : 'hello.qx';
  // This example depends on both files. They are editable in the playground
  // rather than being loaded magically from the documentation server.
  const files: Record<string, string> = main === 'modules.qx'
    ? { 'Math.qxh': example('Math.qxh'), 'Math.qxm': example('Math.qxm') }
    : {};
  return { main, source: example(main), files, input: sampleInput[main] ?? '' };
}
