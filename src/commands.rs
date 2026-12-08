//! Befehle des Taschenrechners (`help`, `exit`, `history`, ...).
//!
//! Befehle sind keine mathematischen Ausdrücke; sie werden vor dem Tokenizer
//! erkannt.

use crate::constants;
use crate::error::{CalcError, Result};
use crate::functions::FUNCTIONS;
use crate::number::AngleMode;

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Exit,
    Clear,
    History,
    Help,
    Vars,
    ClearVars,
    SetAngle(AngleMode),
    /// `precision` ohne Zahl zeigt den aktuellen Wert an.
    Precision(Option<usize>),
}

/// Namen der Befehle (für Autovervollständigung).
pub const COMMAND_NAMES: &[&str] = &[
    "help",
    "history",
    "clear",
    "clearvars",
    "vars",
    "exit",
    "quit",
    "deg",
    "rad",
    "mode",
    "precision",
];

/// Versucht, die Eingabe als Befehl zu lesen.
/// * `Ok(None)`: kein Befehl – die Eingabe ist ein Ausdruck.
/// * `Ok(Some(cmd))`: gültiger Befehl.
/// * `Err(..)`: Befehl mit ungültigem Parameter.
pub fn parse(line: &str) -> Result<Option<Command>> {
    let mut words = line.split_whitespace();
    let Some(first) = words.next() else {
        return Ok(None);
    };
    let args: Vec<&str> = words.collect();

    // `mode = 5` oder `mode * 2` sind Ausdrücke mit einer Variablen, kein Befehl:
    // Befehlsparameter beginnen immer mit einem Buchstaben oder einer Ziffer.
    if args
        .first()
        .is_some_and(|a| !a.starts_with(|c: char| c.is_alphanumeric()))
    {
        return Ok(None);
    }

    let no_args = |cmd: Command| -> Result<Option<Command>> {
        if args.is_empty() {
            Ok(Some(cmd))
        } else {
            Err(CalcError::Command(format!(
                "'{first}' erwartet keine Parameter"
            )))
        }
    };

    match first.to_lowercase().as_str() {
        "exit" | "quit" => no_args(Command::Exit),
        "clear" => no_args(Command::Clear),
        "history" => no_args(Command::History),
        "help" => no_args(Command::Help),
        "vars" => no_args(Command::Vars),
        "clearvars" => no_args(Command::ClearVars),
        "deg" => no_args(Command::SetAngle(AngleMode::Degrees)),
        "rad" => no_args(Command::SetAngle(AngleMode::Radians)),
        "mode" => match args.as_slice() {
            ["deg"] | ["degrees"] | ["grad"] => Ok(Some(Command::SetAngle(AngleMode::Degrees))),
            ["rad"] | ["radians"] | ["radiant"] => Ok(Some(Command::SetAngle(AngleMode::Radians))),
            _ => Err(CalcError::Command("Verwendung: mode deg | mode rad".into())),
        },
        "precision" => match args.as_slice() {
            [] => Ok(Some(Command::Precision(None))),
            [n] => n
                .parse::<usize>()
                .map(|n| Some(Command::Precision(Some(n))))
                .map_err(|_| CalcError::Command("Verwendung: precision <Anzahl Stellen>".into())),
            _ => Err(CalcError::Command(
                "Verwendung: precision <Anzahl Stellen>".into(),
            )),
        },
        _ => Ok(None),
    }
}

/// Hilfetext – Funktionen und Konstanten kommen direkt aus ihren Tabellen.
pub fn help_text() -> String {
    let mut s = String::new();
    s.push_str("Operatoren:  +  -  *  /  %  ^ (oder **)  !  ( )\n");
    s.push_str("  Priorität: Klammern > Fakultät/Funktionen > Potenz > Vorzeichen > * / % > + -\n");
    s.push_str("  Implizite Multiplikation: 2pi, 2(3+4), (1+2)(3+4)\n");
    s.push_str("  Wissenschaftliche Notation: 1.5e10\n\n");

    s.push_str("Funktionen:\n");
    for f in FUNCTIONS {
        s.push_str(&format!("  {:<28} {}\n", f.usage, f.description));
    }

    s.push_str("\nKonstanten:\n");
    for (name, description) in constants::CONSTANTS {
        s.push_str(&format!("  {name:<28} {description}\n"));
    }

    s.push_str("\nVariablen:\n");
    s.push_str("  x = 25                       Variable setzen (danach z. B. x * 4)\n");
    s.push_str("  ans                          letztes Ergebnis\n");

    s.push_str("\nBefehle:\n");
    for (cmd, description) in [
        ("help", "diese Hilfe anzeigen"),
        ("history", "bisherige Berechnungen anzeigen"),
        ("vars", "alle Variablen anzeigen"),
        ("clearvars", "alle Variablen löschen"),
        ("clear", "Terminal leeren"),
        (
            "deg / rad",
            "Winkelmodus: Grad / Bogenmaß (auch: mode deg|rad)",
        ),
        (
            "precision [n]",
            "Anzahl signifikanter Stellen anzeigen/setzen",
        ),
        ("exit / quit", "Programm beenden (auch Strg+D)"),
    ] {
        s.push_str(&format!("  {cmd:<28} {description}\n"));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_commands() {
        assert_eq!(parse("exit").unwrap(), Some(Command::Exit));
        assert_eq!(parse("  HELP ").unwrap(), Some(Command::Help));
        assert_eq!(
            parse("deg").unwrap(),
            Some(Command::SetAngle(AngleMode::Degrees))
        );
        assert_eq!(
            parse("mode rad").unwrap(),
            Some(Command::SetAngle(AngleMode::Radians))
        );
    }

    #[test]
    fn precision_command() {
        assert_eq!(parse("precision").unwrap(), Some(Command::Precision(None)));
        assert_eq!(
            parse("precision 30").unwrap(),
            Some(Command::Precision(Some(30)))
        );
        assert!(parse("precision abc").is_err());
    }

    #[test]
    fn expressions_are_not_commands() {
        assert_eq!(parse("1 + 2").unwrap(), None);
        assert_eq!(parse("mode = 5").unwrap(), None);
        assert_eq!(parse("").unwrap(), None);
    }

    #[test]
    fn commands_reject_extra_arguments() {
        assert!(parse("exit now").is_err());
    }
}
