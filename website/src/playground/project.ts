// The UI's project model is independent of React, CodeMirror and the worker.
export type Project = {
  main: string;
  source: string;
  files: Record<string, string>;
  input: string;
};

export function validModuleFile(name: string): boolean {
  return /^[A-Za-z_][A-Za-z0-9_]*\.qx[hm]$(?![\s\S])/.test(name);
}

export function sourceFor(project: Project, file: string): string {
  return file === project.main ? project.source : project.files[file] ?? '';
}

export function updateSource(project: Project, file: string, source: string): Project {
  return file === project.main
    ? { ...project, source }
    : { ...project, files: { ...project.files, [file]: source } };
}

// Module/header names are exact and case-sensitive. No paths or arbitrary
// files are accepted; the linker is responsible for matching declarations.
export function addModuleFile(project: Project, name: string): Project | null {
  if (!validModuleFile(name) || Object.hasOwn(project.files, name)) return null;
  return { ...project, files: { ...project.files, [name]: '' } };
}

export function removeModuleFile(project: Project, name: string): Project {
  const files = { ...project.files };
  delete files[name];
  return { ...project, files };
}

export const lineLimit = 72;
export function characterCount(line: string): number {
  // CodeMirror offsets are UTF-16 code units; the interpreter counts Unicode
  // scalar values. A supplementary character counts as one, not two.
  return Array.from(line).length;
}

export function overlongLines(source: string): number {
  return source.split('\n').filter((line) => characterCount(line) > lineLimit).length;
}
