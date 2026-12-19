import type { CheckResult, ExecutionResult, ModuleFiles } from '../../../wasm/pkg/quix_wasm.js';

type Program = { source: string; files: ModuleFiles };

export type Request =
  | (Program & { action: 'check' })
  | (Program & { action: 'run'; input: string });

export type WorkerReply =
  | { type: 'checked'; result: CheckResult }
  | { type: 'executed'; result: ExecutionResult }
  | { type: 'failed'; message: string };

export type Reply = WorkerReply
  | { type: 'stopped' }
  | { type: 'timeout' };
