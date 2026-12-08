//! Fehlertypen des Taschenrechners.
//!
//! Statt überall `String` als Fehler zu verwenden, nutzen wir ein eigenes `enum`.
//! Vorteile: Der Compiler zwingt uns, jeden Fall zu behandeln (`match`), und die
//! Tests können gezielt auf einen bestimmten Fehler prüfen.

use std::fmt;

/// Alle Fehler, die beim Tokenisieren, Parsen oder Auswerten auftreten können.
#[derive(Debug, Clone, PartialEq)]
pub enum CalcError {
    // --- Tokenizer ---
    /// Ein Zeichen, das in keinem Ausdruck vorkommen darf (Zeichen, Position).
    InvalidCharacter(char, usize),
    /// Fehlerhafte Zahl wie `1.2.3`.
    InvalidNumber(String),

    // --- Parser ---
    /// Unerwartetes Token (Beschreibung, Position).
    UnexpectedToken(String, usize),
    /// Der Ausdruck endet zu früh, z. B. `2 +`.
    UnexpectedEnd,
    /// Eine Klammer wurde nicht geschlossen.
    MissingClosingParen,
    /// Zu tief verschachtelter Ausdruck (Schutz vor Stack Overflow).
    TooDeeplyNested(usize),
    /// Zuweisung an einen geschützten Namen (Konstante oder Funktion).
    ReservedName(String),

    // --- Evaluator ---
    DivisionByZero,
    ModuloByZero,
    UnknownVariable(String),
    UnknownFunction(String),
    /// Falsche Argumentanzahl (Funktion, erwartet, erhalten).
    WrongArgumentCount(String, String, usize),
    /// Mathematisch nicht definiert, z. B. `sqrt(-1)`. Enthält die Erklärung.
    Domain(String),
    /// Ergebnis zu groß/klein für die Zahlendarstellung.
    Overflow,

    // --- Befehle ---
    /// Ungültiger Befehl oder falscher Parameter.
    Command(String),
}

impl fmt::Display for CalcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use CalcError::*;
        match self {
            InvalidCharacter(c, pos) => {
                write!(f, "Ungültiges Zeichen '{c}' an Position {}", pos + 1)
            }
            InvalidNumber(s) => write!(f, "Ungültige Zahl '{s}'"),
            UnexpectedToken(t, pos) => {
                write!(f, "Unerwartetes Element {t} an Position {}", pos + 1)
            }
            UnexpectedEnd => write!(f, "Unerwartetes Ende des Ausdrucks"),
            MissingClosingParen => write!(f, "Fehlende schließende Klammer"),
            TooDeeplyNested(max) => {
                write!(f, "Ausdruck zu tief verschachtelt (maximal {max} Ebenen)")
            }
            ReservedName(n) => write!(
                f,
                "'{n}' ist ein reservierter Name und kann nicht überschrieben werden"
            ),
            DivisionByZero => write!(f, "Division durch null"),
            ModuloByZero => write!(f, "Modulo durch null"),
            UnknownVariable(n) => write!(f, "Unbekannte Variable oder Konstante '{n}'"),
            UnknownFunction(n) => write!(f, "Unbekannte Funktion '{n}'"),
            WrongArgumentCount(name, expected, got) => {
                write!(
                    f,
                    "{name}() erwartet {expected} Argument(e), erhalten: {got}"
                )
            }
            Domain(msg) => write!(f, "{msg}"),
            Overflow => write!(f, "Ergebnis zu groß oder zu klein darstellbar"),
            Command(msg) => write!(f, "{msg}"),
        }
    }
}

impl std::error::Error for CalcError {}

/// Kurzschreibweise: `Result<T>` bedeutet überall im Projekt `Result<T, CalcError>`.
pub type Result<T> = std::result::Result<T, CalcError>;
