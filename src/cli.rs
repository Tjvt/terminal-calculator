use crate::calculator::Calculator;
use std::ffi::OsString;
use std::io::{self, BufRead, Write};

pub const USAGE: &str = "Aufruf: calc [--stdin | --help | --version | [--] AUSDRUCK]";

const HELP: &str = "\
Ohne Argumente startet der interaktive Rechner.
AUSDRUCK    Einen Ausdruck berechnen (z. B. calc '2^10').
--stdin     Je einen Ausdruck pro Zeile von der Standardeingabe lesen.
--help      Diese Hilfe anzeigen.
--version   Die Programmversion anzeigen.
--          Optionen beenden (z. B. calc -- '-2^2').

Exit-Codes: 0 Erfolg, 1 Rechen- oder E/A-Fehler, 2 Aufruffehler.";

pub enum Mode {
    Interactive,
    Expression(String),
    Stdin,
    Help,
    Version,
}

impl Mode {
    pub fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Self, &'static str> {
        let args = args
            .into_iter()
            .map(|arg| {
                arg.into_string()
                    .map_err(|_| "Argument ist kein gültiges UTF-8")
            })
            .collect::<Result<Vec<_>, _>>()?;
        let args: Vec<_> = args.iter().map(String::as_str).collect();

        match args.as_slice() {
            [] => Ok(Self::Interactive),
            ["--stdin"] => Ok(Self::Stdin),
            ["--help"] => Ok(Self::Help),
            ["--version"] => Ok(Self::Version),
            ["--", expr] => Ok(Self::Expression((*expr).into())),
            ["--"] => Err("Nach -- fehlt der Ausdruck"),
            [expr] if !expr.starts_with('-') => Ok(Self::Expression((*expr).into())),
            [_] => Err("Unbekannte Option"),
            _ => Err("Genau einen Ausdruck oder eine Option angeben"),
        }
    }
}

pub fn run(mode: Mode) -> Result<(), String> {
    let mut out = io::stdout().lock();
    match mode {
        Mode::Interactive => unreachable!("Interaktiver Modus wird in main gestartet"),
        Mode::Help => writeln!(out, "{USAGE}\n\n{HELP}"),
        Mode::Version => writeln!(out, "calc {}", env!("CARGO_PKG_VERSION")),
        Mode::Expression(expr) => {
            let result = evaluate(&mut Calculator::new(), &expr)?;
            writeln!(out, "{result}")
        }
        Mode::Stdin => {
            let mut calculator = Calculator::new();
            for (index, line) in io::stdin().lock().lines().enumerate() {
                let line_number = index + 1;
                let line = line.map_err(|error| format!("Zeile {line_number}: {error}"))?;
                if !line.trim().is_empty() {
                    let result = evaluate(&mut calculator, &line)
                        .map_err(|error| format!("Zeile {line_number}: {error}"))?;
                    writeln!(out, "{result}").map_err(|error| error.to_string())?;
                }
            }
            Ok(())
        }
    }
    .and_then(|()| out.flush())
    .map_err(|error| error.to_string())
}

fn evaluate(calculator: &mut Calculator, expr: &str) -> Result<String, String> {
    let value = calculator
        .evaluate(expr.trim())
        .map_err(|error| error.to_string())?;
    Ok(calculator.ctx.format(&value))
}
