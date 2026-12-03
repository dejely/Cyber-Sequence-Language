//! Executes a complete CSL program with caller-provided event input and output.

use std::fmt;
use std::io::{BufRead, Write};

use crate::evaluator::Interpreter;
use crate::parser::Parser;
use crate::scanner::Scanner;
use crate::watch;

#[derive(Debug)]
pub enum RunError {
    Static(String),
    Runtime(String),
}

impl RunError {
    pub fn exit_code(&self) -> i32 {
        match self {
            Self::Static(_) => 65,
            Self::Runtime(_) => 70,
        }
    }
}

impl fmt::Display for RunError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Static(message) | Self::Runtime(message) => formatter.write_str(message),
        }
    }
}

pub fn execute(
    source: String,
    options: watch::Options,
    input: impl BufRead,
    output: impl Write,
) -> Result<(), RunError> {
    let tokens = Scanner::new(source)
        .scan_tokens()
        .map_err(RunError::Static)?;
    let program = Parser::new(tokens)
        .parse_program()
        .map_err(RunError::Static)?;

    if !program.watches.is_empty() || !program.abilities.is_empty() {
        if !program.statements.is_empty() {
            return Err(RunError::Static(
                "A watch file accepts only watch and ability declarations.".into(),
            ));
        }
        return watch::replay(&program.watches, &program.abilities, options, input, output)
            .map_err(|error| RunError::Runtime(error.to_string()));
    }

    let mut interpreter = Interpreter::with_output(output);
    for statement in &program.statements {
        let _ = interpreter
            .execute(statement)
            .map_err(|error| RunError::Runtime(error.to_string()))?;
    }
    Ok(())
}
