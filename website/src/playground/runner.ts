import type { Reply, Request, WorkerReply } from './protocol';

export const executionTimeoutMs = 10_000;

// One request per worker. Terminating it is the only reliable way to stop
// synchronous WebAssembly that is stuck in a loop. It also frees its memory.
export class Runner {
  private stopActive: (() => void) | null = null;

  private readonly createWorker: () => Worker;
  private readonly timeoutMs: number;

  constructor(createWorker: () => Worker, timeoutMs = executionTimeoutMs) {
    this.createWorker = createWorker;
    this.timeoutMs = timeoutMs;
  }

  run(request: Request): Promise<Reply> {
    this.stop();
    return new Promise((resolve) => {
      let worker: Worker;
      try {
        worker = this.createWorker();
      } catch (error) {
        resolve({ type: 'failed', message: String(error) });
        return;
      }

      let finished = false;
      const finish = (reply: Reply) => {
        if (finished) return;
        finished = true;
        clearTimeout(timer);
        this.stopActive = null;
        worker.terminate();
        resolve(reply);
      };
      const timer = setTimeout(() => finish({ type: 'timeout' }), this.timeoutMs);
      this.stopActive = () => finish({ type: 'stopped' });
      worker.onmessage = (event: MessageEvent<WorkerReply>) => finish(event.data);
      worker.onerror = (event) => {
        finish({ type: 'failed', message: event.message || 'The interpreter worker could not start.' });
      };
      worker.onmessageerror = () => finish({ type: 'failed', message: 'The interpreter response could not be decoded.' });
      try {
        worker.postMessage(request);
      } catch (error) {
        finish({ type: 'failed', message: String(error) });
      }
    });
  }

  stop() {
    this.stopActive?.();
  }
}
