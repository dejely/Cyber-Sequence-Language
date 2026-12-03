#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")"
toolchain=1.98.0
target=wasm32-unknown-unknown
bindgen_version=0.2.114
output=public/playground

if ! command -v rustup >/dev/null; then
    curl --proto '=https' --tlsv1.2 -fsSL https://sh.rustup.rs |
        sh -s -- -y --profile minimal --default-toolchain none --no-modify-path
fi
export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"

rustup toolchain install "$toolchain" --profile minimal --target "$target" --no-self-update
if [[ "$(wasm-bindgen --version 2>/dev/null || true)" != "wasm-bindgen $bindgen_version" ]]; then
    cargo "+$toolchain" install --locked --version "$bindgen_version" wasm-bindgen-cli
fi

# Limit a playground instance to 64 MiB of linear memory.
CARGO_TARGET_DIR=../target cargo "+$toolchain" rustc --manifest-path ../Cargo.toml \
    --locked --release --lib --target "$target" -- -C link-arg=--max-memory=67108864
wasm-bindgen "../target/$target/release/cmsc124_interpreter.wasm" \
    --target no-modules --no-typescript --out-dir "$output" --out-name csl

node --input-type=module - <<'JS' > "$output/examples.json"
import { readFileSync } from "node:fs";

const readExample = (file) => readFileSync(`../examples/${file}`, "utf8");
process.stdout.write(JSON.stringify({
  script: { source: readExample("lab4/week1.csl"), events: "" },
  watch: { source: readExample("failed-signins.csl"), events: readExample("signins.jsonl") },
}));
JS
