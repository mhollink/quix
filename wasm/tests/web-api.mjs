// Exercise the actual browser-target JS glue and compiled WebAssembly.
// Node supplies the .wasm bytes directly so no HTTP server or browser is
// necessary. This checks the same exports that the playground will import.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { test } from "node:test";
import init, { check, execute, version } from "../pkg/quix_wasm.js";

const readText = (path) => readFile(new URL(path, import.meta.url), "utf8");

const wasmBytes = await readFile(new URL("../pkg/quix_wasm_bg.wasm", import.meta.url));
await init({ module_or_path: wasmBytes });

const hello = await readText("../../examples/hello.qx");
const greeting = await readText("../../examples/input.qx");
const permit = await readText("../../examples/permit.qx");
const modules = await readText("../../examples/modules.qx");
const header = await readText("../../examples/Math.qxh");
const implementation = await readText("../../examples/Math.qxm");
const exceptions = await readText("../../examples/exceptions.qx");

const files = {
  "Math.qxh": header,
  "Math.qxm": implementation,
};

test("exports a version matching the native package", async () => {
  const cargo = await readText("../../Cargo.toml");
  const expected = cargo.match(/^version = "([^"]+)"$/m)?.[1];
  assert.ok(expected);
  assert.equal(version(), expected);
});

test("generated TypeScript declarations include the structured API", async () => {
  const declarations = await readText("../pkg/quix_wasm.d.ts");
  assert.match(declarations, /export type ModuleFiles/);
  assert.match(declarations, /export interface Diagnostic/);
  assert.match(declarations, /export function execute\([^)]*\): ExecutionResult;/);
  assert.match(declarations, /export function check\([^)]*\): CheckResult;/);
});

test("standalone check and execution return stable plain objects", () => {
  assert.deepEqual(check(hello), { ok: true, error: null });
  assert.deepEqual(execute(hello, ""), {
    ok: true,
    output: "Hello World!\n",
    exitCode: 0,
    error: null,
  });
});

test("validation does not require input and execution accepts Unicode", () => {
  assert.deepEqual(check(greeting), { ok: true, error: null });
  assert.deepEqual(execute(greeting, "Marcel\n"), {
    ok: true,
    output: "What is your name?\nHello, Marcel!\n",
    exitCode: 0,
    error: null,
  });
  assert.equal(execute(greeting, "Zoë\n").output, "What is your name?\nHello, Zoë!\n");
});

test("runtime errors preserve earlier output and expose diagnostic coordinates", () => {
  const result = execute(greeting, "");
  assert.equal(result.ok, false);
  assert.equal(result.exitCode, null);
  assert.equal(result.output, "What is your name?\n");
  assert.deepEqual(result.error, {
    phase: "Runtime",
    message: "ACCEPT INPUT reached end of input",
    physicalLine: 6,
    lineNumber: 60,
    hexadecimalLineNumber: "0x3C",
    sourceFile: null,
    formatted: "Error at 0x3C: ACCEPT INPUT reached end of input",
  });
});

test("a handled exception is a successful execution", () => {
  assert.deepEqual(execute(exceptions, ""), {
    ok: true,
    output: "RUNTIME: division by zero\nPaperwork complete.\n",
    exitCode: 0,
    error: null,
  });
  const result = execute(permit, "Marcel\n3\nPERHAPS\n");
  assert.equal(result.ok, true);
  assert.match(result.output, /Pages to file: 6\nPaperwork complete\.\n$/);
});

test("a nonzero EXIT PROGRAM status is not a language error", () => {
  const source = hello.replace("EXIT PROGRAM WITH 0;", "EXIT PROGRAM WITH 17;");
  assert.deepEqual(execute(source, ""), {
    ok: true,
    output: "Hello World!\n",
    exitCode: 17,
    error: null,
  });
});

test("module files can be supplied as an ordinary JavaScript object", () => {
  assert.deepEqual(check(modules, files), { ok: true, error: null });
  assert.deepEqual(execute(modules, "", files), {
    ok: true,
    output: "42\n",
    exitCode: 0,
    error: null,
  });
});

test("missing and faulty modules retain useful diagnostics", () => {
  const missing = check(modules, { "Math.qxh": header });
  assert.equal(missing.ok, false);
  assert.equal(missing.error.phase, "Link");
  assert.match(missing.error.message, /Math\.qxm/);

  const faulty = execute(modules, "", {
    ...files,
    "Math.qxm": implementation.replace("$value × 2", "$value ÷ 0"),
  });
  assert.equal(faulty.ok, false);
  assert.equal(faulty.error.phase, "Runtime");
  assert.equal(faulty.error.sourceFile, "Math.qxm");
  assert.equal(faulty.error.lineNumber, 30);
  assert.equal(faulty.error.formatted, "Error at 0x1E: division by zero");
});

test("parser and layout failures return diagnostics rather than throwing", () => {
  const source = hello.replace("EXIT PROGRAM WITH 0;", "EXIT PROGRAM WITH;");
  const checked = check(source);
  const executed = execute(source, "");
  assert.equal(checked.ok, false);
  assert.equal(checked.error.phase, "Parser");
  assert.deepEqual(executed.error, checked.error);
  assert.equal(executed.output, "");

  const invalid = check("not a numbered line\n");
  assert.equal(invalid.error.phase, "Layout");
  assert.equal(invalid.error.physicalLine, 1);
  assert.equal(invalid.error.lineNumber, null);
  assert.equal(invalid.error.hexadecimalLineNumber, null);
  assert.equal(invalid.error.formatted, "Error: expected six decimal line-number digits");
});

test("incorrect JavaScript arguments fail at the binding boundary", () => {
  assert.throws(
    () => check(modules, { "Math.qxh": 42 }),
    (error) => String(error).includes("Invalid module files:"),
  );

  // A malformed call must not affect the next invocation.
  assert.equal(execute(hello, "").output, "Hello World!\n");
});
