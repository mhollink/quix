/// <reference lib="webworker" />
import init, { check, execute } from '../../../wasm/pkg/quix_wasm.js';
import type { Request, WorkerReply } from './protocol';

const scope = self as unknown as DedicatedWorkerGlobalScope;

// The synchronous Rust API runs here, not on the browser's UI thread. A
// fresh worker executes one request and is then discarded by the controller.
scope.onmessage = async (event: MessageEvent<Request>) => {
  const request = event.data;
  let reply: WorkerReply;
  try {
    await init();
    reply = request.action === 'check'
      ? { type: 'checked', result: check(request.source, request.files) }
      : { type: 'executed', result: execute(request.source, request.input, request.files) };
  } catch (error) {
    // Infrastructure/binding errors are not Quix language diagnostics.
    reply = { type: 'failed', message: error instanceof Error ? error.message : String(error) };
  }
  scope.postMessage(reply);
};
