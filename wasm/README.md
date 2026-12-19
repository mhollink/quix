# Quix WebAssembly

This crate exposes the same Quix interpreter used by the native CLI to web
applications. It is an adapter, not an alternative language implementation.
The root crate remains standard-library-only and can be built independently.

## Build

From the repository root, install the WebAssembly target and build tool:

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-pack --locked
```

Build for the browser:

```sh
wasm-pack build wasm --target web --release --out-name quix_wasm
```

The generated package lives in wasm/pkg/ and includes quix_wasm.js,
quix_wasm.d.ts, quix_wasm_bg.wasm and package.json. Generated code and the
target directory are build artifacts, not source files.

The adapter is an independent Cargo crate. Its first build will create
wasm/Cargo.lock; commit that lockfile to pin the WebAssembly dependencies for
CI and future releases. The root Cargo.lock is independent.

## JavaScript and TypeScript

An application can import the generated JavaScript module and its matching
TypeScript declarations. The default export initializes the WebAssembly
module once; named exports can then be called repeatedly.

```typescript
import init, { check, execute, version } from "./wasm/pkg/quix_wasm.js";
import type { ModuleFiles, ExecutionResult } from "./wasm/pkg/quix_wasm.js";

await init();

const source = [
  "000010 IDENTIFICATION DIVISION;",
  "000020 PROGRAM-ID. Hello;",
  "000030 PROCEDURE DIVISION;",
  "000040     LET $name : STRING = \"\";",
  "000050     ACCEPT INPUT INTO $name;",
  "000060     DISPLAY \"Hello, \" . $name . \"!\";",
  "000070     EXIT PROGRAM WITH 0;",
  "000080 END PROGRAM Hello;",
  "",
].join("\n");

const modules: ModuleFiles = {};
console.log(version());
console.log(check(source, modules));

const result: ExecutionResult = execute(source, "Marcel\n", modules);

if (result.ok) {
  console.log(result.output, result.exitCode);
} else {
  console.error(result.error.formatted);
  console.log(result.output); // output before the error is still available
}
```

The relative import path assumes the importing file is at the repository root.
The playground in `website/` consumes the generated package with Astro
and Vite. Applications must serve the generated JavaScript and Wasm assets
together, using HTTP rather than opening a local HTML file directly.

### API

| Function | Description |
| --- | --- |
| version() | Version of the Quix WebAssembly package |
| check(source, files?) | Validate source and resolve modules without running any code |
| execute(source, input, files?) | Run a fresh program with string input and collect its output |

The optional files argument is an object keyed by exact header and module
filenames, as used in INCLUDE statements. It is not a map of URLs or paths.

```typescript
const files = {
  "Math.qxh": headerSource,
  "Math.qxm": moduleSource,
};

const validation = check(mainSource, files);
const execution = execute(mainSource, "", files);
```

Files must be provided as complete numbered Quix source strings. Only the
files requested by the existing linker are read; nothing is fetched from the
network or filesystem by the adapter. Missing files and invalid module
definitions result in ordinary Quix diagnostics.

A successful check returns { ok: true, error: null }. A successful
execution returns an object such as:

```json
{
  "ok": true,
  "output": "Hello, Marcel!\n",
  "exitCode": 0,
  "error": null
}
```

A language error does not throw a JavaScript exception. It is returned as
a structured diagnostic:

```json
{
  "ok": false,
  "output": "What is your name?\n",
  "exitCode": null,
  "error": {
    "phase": "Runtime",
    "message": "ACCEPT INPUT reached end of input",
    "physicalLine": 6,
    "lineNumber": 60,
    "hexadecimalLineNumber": "0x3C",
    "sourceFile": null,
    "formatted": "Error at 0x3C: ACCEPT INPUT reached end of input"
  }
}
```

The example is the result of executing examples/input.qx with empty input.
Physical lines are one-based; numbered labels are decimal values, with the
hexadecimal representation provided separately. The sourceFile field
contains the original module filename when available. A null value or the
special label `<main>` identifies the entry-point source. The `formatted`
field is produced by Rust and matches the CLI; it intentionally omits the
physical line, phase and source filename as location annotations. When no
Quix label is available it contains `Error: <message>`. The other fields
remain available to API callers.

Failed validation has the same diagnostic shape without output or an exit
code. A nonzero Quix EXIT PROGRAM WITH value is normal completion, not a
language error. Errors in JavaScript arguments and serialization are
binding-level exceptions, distinct from Quix diagnostics.

### Execution model

Input is provided before execution. ACCEPT consumes it one line at a time,
exactly as in the native interpreter. Output is accumulated by the host
adapter and returned when execution completes, including output before an
uncaught error. Each call creates an independent Quix environment.

The exports are synchronous. There is deliberately no artificial execution
time limit in the core interpreter, so an infinite loop can block the caller.
A browser playground must run execution in a Web Worker that can be
terminated and recreated. Live terminal prompting and streaming output
can be added at the host boundary later; they are not part of this adapter.

## Verification

Run the native interpreter tests, the adapter's Rust unit tests, and the
compiled WebAssembly JavaScript smoke tests:

```sh
cargo test --all-targets
cargo test --manifest-path wasm/Cargo.toml
wasm-pack build wasm --target web --release --out-name quix_wasm
node --test wasm/tests/web-api.mjs
```

The smoke tests load the browser-target module in Node.js using its generated
JavaScript bindings and actual .wasm bytes, without requiring a browser or
web server. They cover the public result shape, generated TypeScript
declarations, module loading, diagnostics, typed input and execution output.
The GitHub CI workflow runs these checks alongside the native suite.

To format and lint the adapter independently:

```sh
cargo fmt --manifest-path wasm/Cargo.toml
cargo clippy --manifest-path wasm/Cargo.toml --all-targets
```
