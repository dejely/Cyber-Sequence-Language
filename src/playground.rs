//! WebAssembly entry point for the browser playground.

use std::io::{self, Write};

use serde::Serialize;
use wasm_bindgen::prelude::*;

use crate::{runner, watch};

const MAX_INPUT_BYTES: usize = 256 * 1024;
const MAX_OUTPUT_BYTES: usize = 64 * 1024;

#[derive(Default)]
struct Output {
    bytes: Vec<u8>,
    truncated: bool,
}

impl Write for Output {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let length = bytes.len().min(MAX_OUTPUT_BYTES - self.bytes.len());
        self.bytes.extend_from_slice(&bytes[..length]);
        self.truncated |= length < bytes.len();
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[derive(Serialize)]
struct RunResult<'a> {
    output: &'a str,
    diagnostic: Option<String>,
    truncated: bool,
}

#[wasm_bindgen]
pub fn run(source: String, events: &str) -> Result<String, JsError> {
    let mut output = Output::default();
    let diagnostic = if source.len() > MAX_INPUT_BYTES || events.len() > MAX_INPUT_BYTES {
        Some("CSL source and event input are each limited to 256 KiB.".into())
    } else {
        runner::execute(
            source,
            watch::Options::default(),
            events.as_bytes(),
            &mut output,
        )
        .err()
        .map(|error| error.to_string())
    };
    let text = match std::str::from_utf8(&output.bytes) {
        Ok(text) => text,
        // Truncation can split the final UTF-8 character.
        Err(error) => std::str::from_utf8(&output.bytes[..error.valid_up_to()])?,
    };
    Ok(serde_json::to_string(&RunResult {
        output: text,
        diagnostic,
        truncated: output.truncated,
    })?)
}
