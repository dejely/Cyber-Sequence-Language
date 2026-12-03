const example = document.querySelector("#example");
const source = document.querySelector("#source");
const events = document.querySelector("#events");
const run = document.querySelector("#run");
const status = document.querySelector("#run-status");
const output = document.querySelector("#output");
const diagnostics = document.querySelector("#diagnostics");

const timeoutMs = 2000;
let examples;
let runtime;

async function fetchAsset(filename, decode) {
  const response = await fetch(`/playground/${filename}`);
  if (!response.ok) throw new Error(`Could not load ${filename}.`);
  return response[decode]();
}

function loadExample() {
  const sample = examples[example.value];
  source.value = sample.source;
  events.value = sample.events;
  output.textContent = "Run a program to see its output.";
  diagnostics.textContent = "No diagnostics.";
  status.textContent = "";
}

async function loadExamples() {
  try {
    examples = await fetchAsset("examples.json", "json");
    loadExample();
    example.disabled = false;
  } catch {
    diagnostics.textContent = "The examples could not be loaded. You can paste a CSL program to run it.";
  } finally {
    source.disabled = false;
    events.disabled = false;
    run.disabled = false;
  }
}

function loadRuntime() {
  runtime ??= fetchAsset("csl_bg.wasm", "arrayBuffer").catch(() => {
    runtime = undefined;
    throw new Error("The CSL runtime could not be loaded. Try again.");
  });
  return runtime;
}

function execute(wasm, code, eventInput) {
  return new Promise((resolve, reject) => {
    const worker = new Worker("/playground/worker.js");
    const timer = setTimeout(() => {
      worker.terminate();
      reject(new Error("Execution timed out after 2 seconds."));
    }, timeoutMs);

    const cleanup = () => {
      clearTimeout(timer);
      worker.terminate();
    };
    worker.onmessage = ({ data }) => {
      cleanup();
      resolve(data);
    };
    worker.onerror = () => {
      cleanup();
      reject(new Error("The CSL worker could not start."));
    };
    worker.postMessage({ wasm, source: code, events: eventInput });
  });
}

example.addEventListener("change", loadExample);
run.addEventListener("click", async () => {
  const code = source.value;
  const eventInput = events.value;
  run.disabled = true;
  example.disabled = true;
  status.textContent = "Running…";
  output.textContent = "";
  diagnostics.textContent = "";

  try {
    const result = await execute(await loadRuntime(), code, eventInput);
    output.textContent = result.output || "No output.";
    const messages = [
      result.diagnostic,
      result.truncated ? "Output truncated to 64 KiB." : null,
    ];
    diagnostics.textContent = messages.filter(Boolean).join("\n") || "No diagnostics.";
    status.textContent = result.diagnostic ? "Execution failed." : "Run complete.";
  } catch (error) {
    output.textContent = "No output.";
    diagnostics.textContent = error.message;
    status.textContent = "Execution failed.";
  } finally {
    run.disabled = false;
    example.disabled = !examples;
  }
});

loadExamples();
