const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const { readFileSync } = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");
const { TextDecoder, TextEncoder } = require("node:util");

const assets = path.join(__dirname, "public/playground");
const cli = path.join(__dirname, "../target/release/cmsc124-interpreter");
const examples = require(path.join(assets, "examples.json"));
const glue = readFileSync(path.join(assets, "csl.js"), "utf8");
const worker = readFileSync(path.join(assets, "worker.js"), "utf8");
const wasm = readFileSync(path.join(assets, "csl_bg.wasm"));

function run(source, events = "") {
  // Use the deployed worker and generated glue without supplying host I/O.
  let response;
  const context = vm.createContext({ TextEncoder, TextDecoder });
  context.self = context;
  context.postMessage = (result) => { response = result; };
  context.importScripts = (url) => {
    assert.equal(url, "/playground/csl.js");
    vm.runInContext(glue, context);
  };
  vm.runInContext(worker, context);
  context.onmessage({ data: { wasm, source, events } });
  return response;
}

for (const [example, file] of [
  [examples.script, "lab4/week1.csl"],
  [examples.watch, "failed-signins.csl"],
]) {
  const native = spawnSync(cli, [path.join(__dirname, "../examples", file)], {
    input: example.events, encoding: "utf8",
  });
  assert.equal(native.status, 0, native.error?.message ?? native.stderr);
  const browser = run(example.source, example.events);
  assert.equal(browser.diagnostic, null);
  assert.equal(browser.output, native.stdout);
}

const runtimeError = run('fun say() { print "before"; } say(); print 1 / 0;');
assert.equal(runtimeError.output, "before\n");
assert.match(runtimeError.diagnostic, /Division by zero/);

const syntaxError = run('print "before"; var = ;');
assert.equal(syntaxError.output, "");
assert.match(syntaxError.diagnostic, /\[line 1\]/);

const replayError = run(examples.watch.source, examples.watch.events + "bad event\n");
assert.match(replayError.output, /"step":"alert"/);
assert.match(replayError.diagnostic, /Event input line 4/);

const limited = run('print "a" + "' + 'é'.repeat(33 * 1024) + '";');
assert.equal(limited.diagnostic, null);
assert.equal(limited.truncated, true);
assert.equal(Buffer.byteLength(limited.output), 65535);
assert.ok(limited.output.endsWith("é"));

assert.match(run(" ".repeat(256 * 1024 + 1)).diagnostic, /limited to 256 KiB/);
console.log("Playground worker and CLI parity checks passed.");
