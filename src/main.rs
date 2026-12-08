mod calculator;
mod commands;
mod constants;
mod error;
mod evaluator;
mod functions;
mod number;
mod parser;
mod session;
mod tokenizer;

use calculator::{Calculator, Outcome};
use rustyline::completion::{Completer, Pair};
use rustyline::error::ReadlineError;
use rustyline::highlight::Highlighter;
use rustyline::hint::Hinter;
use rustyline::history::DefaultHistory;
use rustyline::validate::Validator;
use rustyline::{CompletionType, Config, Context, Editor, Helper};

/// Hilfsobjekt für rustyline: liefert Vorschläge für die Tab-Taste.
#[derive(Default)]
struct CalcHelper {
    /// Namen der aktuell definierten Variablen (wird vor jeder Eingabe aktualisiert).
    variables: Vec<String>,
}

impl Completer for CalcHelper {
    type Candidate = Pair;

    fn complete(
        &self,
        line: &str,
        pos: usize,
        _ctx: &Context<'_>,
    ) -> rustyline::Result<(usize, Vec<Pair>)> {
        // Das Wort vor dem Cursor bestimmen (Buchstaben, Ziffern, `_`).
        let before = &line[..pos];
        let start = before
            .char_indices()
            .rev()
            .take_while(|(_, c)| c.is_alphanumeric() || *c == '_')
            .last()
            .map_or(pos, |(i, _)| i);
        let prefix = &before[start..];
        if prefix.is_empty() || prefix.chars().next().is_some_and(|c| c.is_ascii_digit()) {
            return Ok((pos, Vec::new()));
        }

        let mut candidates = Vec::new();
        let mut add = |name: &str, replacement: String| {
            if name.starts_with(prefix) {
                candidates.push(Pair {
                    display: name.to_string(),
                    replacement,
                });
            }
        };
        for f in functions::FUNCTIONS {
            add(f.name, format!("{}(", f.name));
        }
        for (name, _) in constants::CONSTANTS {
            add(name, name.to_string());
        }
        add("ans", "ans".to_string());
        for v in &self.variables {
            add(v, v.clone());
        }
        // Befehle nur am Zeilenanfang vorschlagen.
        if before[..start].trim().is_empty() {
            for c in commands::COMMAND_NAMES {
                add(c, c.to_string());
            }
        }
        candidates.sort_by(|a, b| a.display.cmp(&b.display));
        Ok((start, candidates))
    }
}

impl Hinter for CalcHelper {
    type Hint = String;
}
impl Highlighter for CalcHelper {}
impl Validator for CalcHelper {}
impl Helper for CalcHelper {}

fn run() -> rustyline::Result<()> {
    let config = Config::builder()
        .completion_type(CompletionType::List)
        .build();
    let mut editor: Editor<CalcHelper, DefaultHistory> = Editor::with_config(config)?;
    editor.set_helper(Some(CalcHelper::default()));

    let mut calculator = Calculator::new();
    println!("Wissenschaftlicher Taschenrechner – 'help' zeigt alle Funktionen, 'exit' beendet.");

    loop {
        // Variablen für die Autovervollständigung aktuell halten.
        if let Some(helper) = editor.helper_mut() {
            helper.variables = calculator.session.variable_names().cloned().collect();
        }

        match editor.readline("> ") {
            Ok(line) => {
                if !line.trim().is_empty() {
                    let _ = editor.add_history_entry(line.as_str());
                }
                match calculator.process(&line) {
                    Ok(Outcome::Output(text)) => println!("{text}"),
                    Ok(Outcome::Nothing) => {}
                    Ok(Outcome::Clear) => editor.clear_screen()?,
                    Ok(Outcome::Exit) => break,
                    Err(error) => println!("Fehler: {error}"),
                }
            }
            // Strg+C: aktuelle Zeile verwerfen, Programm läuft weiter.
            Err(ReadlineError::Interrupted) => {
                println!("(Strg+C – zum Beenden 'exit' eingeben oder Strg+D drücken)");
            }
            // Strg+D: sauber beenden.
            Err(ReadlineError::Eof) => {
                println!("Auf Wiedersehen!");
                break;
            }
            Err(error) => {
                println!("Eingabefehler: {error}");
                break;
            }
        }
    }
    Ok(())
}

fn main() {
    let handle = std::thread::Builder::new()
        .stack_size(256 * 1024 * 1024)
        .spawn(run)
        .expect("Thread konnte nicht gestartet werden");

    match handle.join() {
        Ok(Ok(())) => {}
        Ok(Err(error)) => eprintln!("Fehler: {error}"),
        Err(_) => eprintln!("Interner Fehler im Taschenrechner"),
    }
}
