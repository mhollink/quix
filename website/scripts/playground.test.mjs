import assert from 'node:assert/strict';
import test from 'node:test';
import { addModuleFile, characterCount, overlongLines, removeModuleFile, sourceFor, updateSource, validModuleFile } from '../src/playground/project.ts';
import { Runner } from '../src/playground/runner.ts';

const project = { main: 'hello.qx', source: 'original\n', files: {}, input: '' };

test('module names match the linker rules and names are case-sensitive', () => {
  for (const name of ['Math.qxh', 'Math.qxm', '_Foo2.qxh']) assert.ok(validModuleFile(name));
  for (const name of ['Math.qx', 'Math.QXH', '../Math.qxh', 'a/b.qxm', '2Math.qxh', 'M ath.qxm', 'Math.qxh\n']) assert.ok(!validModuleFile(name));
  const next = addModuleFile(project, 'Math.qxh');
  assert.ok(next);
  assert.equal(addModuleFile(next, 'Math.qxh'), null);
  assert.ok(addModuleFile(next, 'math.qxh'));
  const edited = updateSource(next, 'Math.qxh', '000010 HEADER-ID. Math;\n');
  assert.equal(sourceFor(edited, 'Math.qxh'), '000010 HEADER-ID. Math;\n');
  assert.equal(sourceFor(edited, 'hello.qx'), 'original\n');
  assert.deepEqual(removeModuleFile(edited, 'Math.qxh').files, {});
  assert.deepEqual(project.files, {});
});

test('column advisory counts Unicode scalars and does not change whitespace', () => {
  assert.equal(characterCount('000010 × ÷ 😀'), 12);
  assert.equal(overlongLines('x'.repeat(72) + '\n' + 'x'.repeat(73) + '\n'), 1);
  assert.equal(overlongLines('😀'.repeat(72) + '\n'), 0);
  assert.equal(updateSource(project, project.main, '000010\n\t').source, '000010\n\t');
});

function fakeWorker() {
  return {
    onmessage: null, onerror: null, onmessageerror: null, terminated: false, request: null,
    postMessage(request) { this.request = request; },
    terminate() { this.terminated = true; },
  };
}

const request = { action: 'run', source: 'source', input: 'Ada\n', files: {} };
const success = { type: 'executed', result: { ok: true, output: 'Hello\n', exitCode: 0, error: null } };

test('a worker result terminates the worker and preserves the exact request and result', async () => {
  const worker = fakeWorker();
  const runner = new Runner(() => worker);
  const pending = runner.run(request);
  assert.deepEqual(worker.request, request);
  worker.onmessage({ data: success });
  assert.deepEqual(await pending, success);
  assert.equal(worker.terminated, true);
});

test('stop resolves the pending invocation and the next invocation uses a fresh worker', async () => {
  const workers = [];
  const runner = new Runner(() => { const worker = fakeWorker(); workers.push(worker); return worker; });
  const first = runner.run(request);
  runner.stop();
  assert.deepEqual(await first, { type: 'stopped' });
  assert.equal(workers[0].terminated, true);
  const second = runner.run(request);
  // A queued reply from the terminated worker cannot affect the new one.
  workers[0].onmessage({ data: success });
  assert.equal(workers[1].terminated, false);
  workers[1].onmessage({ data: success });
  assert.deepEqual(await second, success);
  assert.equal(workers[1].terminated, true);
});

test('an infinite worker is stopped by the deadline', async () => {
  const worker = fakeWorker();
  assert.deepEqual(await new Runner(() => worker, 10).run(request), { type: 'timeout' });
  assert.equal(worker.terminated, true);
});

test('worker creation and messaging failures resolve as host errors', async () => {
  const failed = new Runner(() => { throw new Error('unavailable'); });
  assert.equal((await failed.run(request)).type, 'failed');
  const worker = fakeWorker();
  const runner = new Runner(() => worker);
  const pending = runner.run(request);
  worker.onerror({ message: 'load failed' });
  assert.deepEqual(await pending, { type: 'failed', message: 'load failed' });
  assert.equal(worker.terminated, true);
});
