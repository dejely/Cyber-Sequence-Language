//! Interpreter shared by the command line and browser playground.

mod environment;
pub mod evaluator;
mod expr;
mod function;
pub mod parser;
pub mod repl;
pub mod scanner;
mod stmt;
mod token;
mod value;
pub mod watch;

pub mod runner;

#[cfg(target_arch = "wasm32")]
mod playground;
