importScripts("/playground/csl.js");

self.onmessage = ({ data }) => {
  try {
    wasm_bindgen.initSync({ module: data.wasm });
  } catch {
    self.postMessage({ output: "", diagnostic: "The CSL runtime could not start." });
    return;
  }

  try {
    self.postMessage(JSON.parse(wasm_bindgen.run(data.source, data.events)));
  } catch {
    self.postMessage({ output: "", diagnostic: "The CSL runtime stopped unexpectedly." });
  }
};
