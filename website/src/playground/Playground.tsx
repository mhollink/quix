import { useEffect, useRef, useState, type SubmitEvent } from 'react';
import { CodeEditor, type EditorHandle } from './CodeEditor';
import { loadExample, programs } from './examples';
import { addModuleFile, overlongLines, removeModuleFile, sourceFor, updateSource } from './project';
import { executionTimeoutMs, Runner } from './runner';
import type { Reply } from './protocol';
import './playground.css';

function describe(reply: Reply | null, busy: 'run' | 'check' | null): string {
  if (busy === 'run') return 'Running…';
  if (busy === 'check') return 'Checking…';
  if (!reply) return 'Ready';
  switch (reply.type) {
    case 'checked': return reply.result.ok ? 'Check passed' : 'Check failed';
    case 'executed': return reply.result.ok ? `Exited with code ${reply.result.exitCode}` : 'Execution failed';
    case 'failed': return 'Interpreter unavailable';
    case 'stopped': return 'Stopped';
    case 'timeout': return 'Time limit reached';
  }
}

export default function Playground() {
  const [project, setProject] = useState(() => loadExample(new URLSearchParams(location.search).get('example')));
  const [activeFile, setActiveFile] = useState(project.main);
  const [generation, setGeneration] = useState(0);
  const [dirty, setDirty] = useState(false);
  const [busy, setBusy] = useState<'run' | 'check' | null>(null);
  const [reply, setReply] = useState<Reply | null>(null);
  const [position, setPosition] = useState({ line: 1, column: 1, length: 0 });
  const [filename, setFilename] = useState('');
  const [fileError, setFileError] = useState('');
  const [jump, setJump] = useState<{ file: string; line: number } | null>(null);
  const editor = useRef<EditorHandle>(null);
  const runner = useRef<Runner | null>(null);
  const running = useRef(false);

  useEffect(() => () => runner.current?.stop(), []);
  useEffect(() => {
    if (jump && jump.file === activeFile) {
      editor.current?.goToLine(jump.line);
      setJump(null);
    }
  }, [jump, activeFile]);

  const source = sourceFor(project, activeFile);
  const longLines = overlongLines(source);
  const diagnostic = reply?.type === 'checked' || reply?.type === 'executed'
    ? reply.result.error : null;
  const diagnosticFile = diagnostic?.sourceFile ?? project.main;
  const canJump = diagnostic && diagnostic.physicalLine > 0
    && (diagnosticFile === project.main || Object.hasOwn(project.files, diagnosticFile));
  const output = reply?.type === 'executed' ? reply.result.output : '';
  const failed = !!diagnostic || reply?.type === 'failed' || reply?.type === 'timeout';

  function changeSource(value: string) {
    setProject((previous) => updateSource(previous, activeFile, value));
    setDirty(true);
    setReply(null);
  }

  function chooseExample(file: string) {
    if (dirty && !window.confirm('Replace the current program and its input? Unsaved edits will be lost.')) return;
    const next = loadExample(file);
    setProject(next);
    setActiveFile(next.main);
    setGeneration((value) => value + 1);
    setDirty(false);
    setReply(null);
    setFileError('');
    const url = new URL(location.href);
    url.searchParams.set('example', next.main);
    history.replaceState(null, '', url);
  }

  function addFile(event: SubmitEvent<HTMLFormElement>) {
    event.preventDefault();
    const next = addModuleFile(project, filename);
    if (!next) {
      setFileError('Use a unique module name such as Math.qxh or Math.qxm, without directories.');
      return;
    }
    setProject(next);
    setActiveFile(filename);
    setFilename('');
    setFileError('');
    setDirty(true);
    setReply(null);
  }

  function deleteFile() {
    if (activeFile === project.main) return;
    if (source && !window.confirm(`Remove ${activeFile} from this program?`)) return;
    setProject(removeModuleFile(project, activeFile));
    setActiveFile(project.main);
    setDirty(true);
    setReply(null);
  }

  async function submit(action: 'run' | 'check') {
    if (running.current) return;
    running.current = true;
    setBusy(action);
    setReply(null);
    // Vite bundles the worker and the generated Wasm asset under Astro's base
    // path. Neither a CDN nor a remote execution API is involved.
    runner.current ??= new Runner(() => new Worker(
      new URL('./quix.worker.ts', import.meta.url), { type: 'module' },
    ));
    const request = { source: project.source, files: project.files };
    const result = await runner.current.run(action === 'run'
      ? { ...request, action, input: project.input }
      : { ...request, action });
    running.current = false;
    setBusy(null);
    setReply(result);
  }

  function download() {
    const url = URL.createObjectURL(new Blob([source], { type: 'text/plain;charset=utf-8' }));
    const anchor = document.createElement('a');
    anchor.href = url;
    anchor.download = activeFile;
    anchor.click();
    // Allow time for the browser to initiate a download before freeing it.
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  }

  return (
    <div className="quix-playground">
      <div className="workbench-toolbar">
        <div className="example-picker">
          <label htmlFor="example">Example</label>
          <select id="example" value={project.main} onChange={(event) => chooseExample(event.target.value)} disabled={!!busy}>
            {programs.map((file) => <option key={file} value={file}>{file}</option>)}
          </select>
          <button type="button" className="secondary-button" disabled={!!busy} onClick={() => chooseExample(project.main)}>Reset</button>
        </div>
        <div className="execution-actions">
          <button type="button" className="secondary-button" disabled={!!busy} onClick={() => void submit('check')}>Check syntax</button>
          <button type="button" className="run-button" disabled={!!busy} onClick={() => void submit('run')}>Run program</button>
          <button type="button" className="secondary-button" disabled={!busy} onClick={() => runner.current?.stop()}>Stop</button>
        </div>
      </div>

      <div className="workbench-grid">
        <section className="workbench-panel source-panel" aria-label="Source editor">
          <div className="panel-title">
            <h2>Source files</h2>
            <div className="small-actions">
              <button type="button" className="symbol-button" title="Insert multiplication symbol" aria-label="Insert multiplication symbol" disabled={!!busy} onClick={() => editor.current?.insert('×')}>×</button>
              <button type="button" className="symbol-button" title="Insert division symbol" aria-label="Insert division symbol" disabled={!!busy} onClick={() => editor.current?.insert('÷')}>÷</button>
              <button type="button" className="text-button" onClick={download}>Download</button>
            </div>
          </div>
          <div className="file-strip" aria-label="Open source files">
            {[project.main, ...Object.keys(project.files)].map((file) => (
              <button key={file} type="button" className="file-tab"
                aria-pressed={file === activeFile} disabled={!!busy}
                onClick={() => setActiveFile(file)}>{file}</button>
            ))}
            {activeFile !== project.main && (
              <button type="button" className="text-button remove-file" disabled={!!busy} onClick={deleteFile}>Remove file</button>
            )}
          </div>
          <CodeEditor key={generation + ':' + activeFile} ref={editor} source={source} readOnly={!!busy}
            onChange={changeSource} onPosition={(line, column, length) => setPosition({ line, column, length })} />
          <div className="editor-status">
            <span>Line {position.line}, column {position.column}</span>
            <span className={position.length > 72 ? 'warning' : ''}>{position.length}/72 characters</span>
            {longLines > 0 && <span className="warning">{longLines} overlong {longLines === 1 ? 'line' : 'lines'}</span>}
            {!source.endsWith('\n') && <span className="warning">Missing final newline</span>}
          </div>
          <details className="add-file">
            <summary>Add a header or module file</summary>
            <form onSubmit={addFile}>
              <label htmlFor="module-filename">Filename</label>
              <input id="module-filename" value={filename} placeholder="Math.qxh" disabled={!!busy}
                onChange={(event) => { setFilename(event.target.value); setFileError(''); }} />
              <button type="submit" className="secondary-button" disabled={!!busy || !filename}>Add file</button>
            </form>
            {fileError && <p role="alert" className="warning">{fileError}</p>}
          </details>
        </section>

        <div className="io-panels">
          <section className="workbench-panel input-panel" aria-labelledby="input-label">
            <div className="panel-title"><h2 id="input-label">Standard input</h2><span className="panel-caption">STDIN</span></div>
            <label className="input-label" htmlFor="program-input">Supply input before running, one value per line.</label>
            <textarea id="program-input" value={project.input} disabled={!!busy} spellCheck={false}
              placeholder="Input for ACCEPT INPUT INTO …"
              onChange={(event) => { setProject((previous) => ({ ...previous, input: event.target.value })); setDirty(true); setReply(null); }} />
          </section>
          <section className="workbench-panel output-panel" aria-labelledby="output-label">
            <div className="panel-title">
              <h2 id="output-label">Output</h2><span className="panel-caption">STDOUT</span>
            </div>
            <div className={'execution-status' + (failed ? ' warning' : '')} role="status">{describe(reply, busy)}</div>
            <pre className="program-output" aria-label="Program output" tabIndex={0}>{output || (busy ? '' : 'No output.')}</pre>
            {diagnostic && (
              <div className="diagnostic">
                <h3>{diagnostic.phase} diagnostic</h3>
                <pre>{diagnostic.formatted}</pre>
                {canJump && <button type="button" className="secondary-button" onClick={() => {
                  setActiveFile(diagnosticFile);
                  setJump({ file: diagnosticFile, line: diagnostic.physicalLine });
                }}>Go to error</button>}
              </div>
            )}
            {reply?.type === 'failed' && <p className="diagnostic" role="alert">{reply.message}</p>}
            {reply?.type === 'timeout' && <p className="diagnostic">The worker was terminated after {executionTimeoutMs / 1000} seconds. No partial output is available after termination.</p>}
            {reply?.type === 'stopped' && <p className="result-note">The worker was terminated. Run again to start a fresh execution.</p>}
            {reply?.type === 'checked' && reply.result.ok && <p className="result-note">Layout, syntax and linking passed. The program was not executed.</p>}
          </section>
        </div>
      </div>
      <p className="workbench-note">Quix rules apply exactly as written. Line numbers, indentation and the final newline are your responsibility. No autocomplete or automatic formatting. Execution stays in your browser and stops after {executionTimeoutMs / 1000} seconds.</p>
    </div>
  );
}
