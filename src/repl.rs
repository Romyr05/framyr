use crate::environment::Environment;
use crate::errors::ScanError;
use crate::runner::run_source;
use crate::scanner::Tokenizer;
use crate::token_types::TokenType;
use std::io::{self, Write};

pub fn run() -> io::Result<()> {
    let stdin = io::stdin();
    let mut command = String::new();
    // created once, before the loop, so bindings survive between lines
    let mut env = Environment::default();
    // counts input lines across the session so errors say which line they came from
    let mut line = 0;
    // where the form currently being typed started, for multi-line input
    let mut form_start = 0;

    loop {
        // a pending form gets a continuation prompt instead of the primary one
        if command.is_empty() {
            print!("> "); // To look like python REPL
        } else {
            print!(".. ");
        }
        io::stdout().flush()?;

        let mut input = String::new();
        let bytes_read = stdin.read_line(&mut input)?;
        if bytes_read == 0 {
            // EOF: a form that never closed still reports its error, then the session ends
            if !command.is_empty() {
                eval_line(&command, &mut env, form_start);
            }
            break;
        }

        line += 1;
        let continuing = !command.is_empty();
        if command.is_empty() {
            form_start = line;
        }

        // A blank continuation line abandons a form that never closed, so a
        // stray '(' or '{' cannot trap the session. Inside a multi-line string
        // or block comment the blank line is content and keeps the form alive.
        if continuing && input.trim().is_empty() && !inside_multiline_literal(&command, form_start)
        {
            eval_line(&command, &mut env, form_start);
            command.clear();
            continue;
        }

        command.push_str(&input);

        if needs_more_input(&command, form_start) {
            continue;
        }

        eval_line(&command, &mut env, form_start);
        command.clear();
    }
    Ok(())
}

// evaluate the collected input and print the value, or an error, then return to the prompt
// the same scan/parse/run path as file mode (runner.rs); errors are reported, not fatal
fn eval_line(src: &str, env: &mut Environment, line: usize) {
    // True print_values since no need to use print()
    if let Err(err) = run_source(src, env, line, true) {
        eprintln!("{}", err);
    }
}

// Whether the input is still missing a closing ')' or '}' (or the rest of a
// string/block comment), so the REPL should read another line. An unbalanced
// closer is complete: the parser reports it instead of waiting for more input.
fn needs_more_input(src: &str, first_line: usize) -> bool {
    let (tokens, errors) = Tokenizer::starting_at(src, first_line).scan();

    // Strings and block comments may span lines, so hitting EOF inside one just
    // means the form continues. Any other scan error is final.
    if !errors.is_empty() {
        return errors.iter().all(|error| {
            matches!(
                error,
                ScanError::UnterminatedString { .. } | ScanError::UnterminatedComment { .. }
            )
        });
    }

    let mut depth: isize = 0;
    for token in &tokens {
        match token.token_type {
            TokenType::LeftParen | TokenType::LeftBrace | TokenType::LeftBracket => depth += 1,
            TokenType::RightParen | TokenType::RightBrace | TokenType::RightBracket => {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
            _ => {}
        }
    }
    depth > 0
}

// True when the only reason the form is still open is a string or block comment
// that has not ended yet. A blank line inside one is part of the form, not a
// signal to abandon it.
fn inside_multiline_literal(src: &str, first_line: usize) -> bool {
    let (_, errors) = Tokenizer::starting_at(src, first_line).scan();
    !errors.is_empty()
        && errors.iter().all(|error| {
            matches!(
                error,
                ScanError::UnterminatedString { .. } | ScanError::UnterminatedComment { .. }
            )
        })
}
