//! CLI entry point for scripts, the earlier expression modes, and the REPL.

use cmsc124_interpreter::evaluator::Interpreter;
use cmsc124_interpreter::parser::Parser;
use cmsc124_interpreter::scanner::Scanner;
use cmsc124_interpreter::{repl, runner, watch};

enum FileMode {
    Tokenize,
    Parse,
    Evaluate,
    Execute,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();

    let (filename, mode) = match &args[1..] {
        [] => {
            repl::run_prompt(repl::PromptMode::Program)?;
            return Ok(());
        }
        [flag] if flag == "--repl" => {
            repl::run_prompt(repl::PromptMode::Program)?;
            return Ok(());
        }
        [flag] if flag == "--parse" => {
            repl::run_prompt(repl::PromptMode::Parse)?;
            return Ok(());
        }
        [flag] if flag == "--eval" || flag == "--evaluate" => {
            repl::run_prompt(repl::PromptMode::Evaluate)?;
            return Ok(());
        }
        [flag, filename] if flag == "--eval" || flag == "--evaluate" => {
            (filename, FileMode::Evaluate)
        }
        [flag, filename] if flag == "--tokenize" => (filename, FileMode::Tokenize),
        [flag, filename] if flag == "--parse" => (filename, FileMode::Parse),
        [filename, options @ ..]
            if !filename.starts_with('-')
                && options.first().is_none_or(|option| {
                    matches!(option.as_str(), "--grant" | "--rank" | "--policy")
                }) =>
        {
            (filename, FileMode::Execute)
        }
        _ => {
            return Err(
                "Usage: ./run [--repl | --parse [file] | --eval [file] | --tokenize <file> | <file> [--grant <target> <capability>]... [--rank <0..9>] [--policy <file>]]".into(),
            );
        }
    };
    if matches!(mode, FileMode::Execute) {
        let options = watch::Options::parse(&args[2..])?;
        let source = std::fs::read_to_string(filename)?;
        let input = std::io::stdin().lock();
        if let Err(error) = runner::execute(source, options, input, std::io::stdout()) {
            eprintln!("{error}");
            std::process::exit(error.exit_code());
        }
        return Ok(());
    }

    let source = std::fs::read_to_string(filename)?;

    // Finish scanning before printing, so an error leaves stdout empty.
    let tokens = match Scanner::new(source).scan_tokens() {
        Ok(tokens) => tokens,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(65);
        }
    };
    if matches!(mode, FileMode::Parse | FileMode::Evaluate) {
        let mut interpreter = Interpreter::default();
        // Parse the whole file before printing, keeping syntax failures silent.
        match Parser::new(tokens).parse_all() {
            Ok(expressions) => {
                for expression in expressions {
                    if matches!(mode, FileMode::Evaluate) {
                        match interpreter.evaluate(&expression) {
                            Ok(value) => println!("{value}"),
                            Err(message) => {
                                eprintln!("{message}");
                                std::process::exit(70);
                            }
                        }
                    } else {
                        println!("{expression}");
                    }
                }
            }
            Err(message) => {
                eprintln!("{message}");
                std::process::exit(65);
            }
        }
    } else {
        for token in tokens {
            println!("{token}");
        }
    }

    Ok(())
}
