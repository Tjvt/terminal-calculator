//! Mathematische Konstanten.
//!
//! Die Werte hängen von der eingestellten Genauigkeit ab und werden deshalb
//! bei jeder Verwendung vom `Context` berechnet (der `pi`/`e` zwischenspeichert).

use crate::number::{Context, Value};

/// (Name, Beschreibung) für `help` und die Autovervollständigung.
pub const CONSTANTS: &[(&str, &str)] = &[
    ("pi", "Kreiszahl π = 3,14159…"),
    ("e", "Eulersche Zahl e = 2,71828…"),
    ("tau", "τ = 2π = 6,28318…"),
];

/// Liefert den Wert der Konstanten `name` (oder `None`, falls es keine ist).
pub fn lookup(name: &str, ctx: &mut Context) -> Option<Value> {
    match name {
        "pi" | "π" => Some(ctx.pi()),
        "e" => Some(ctx.e()),
        "tau" | "τ" => {
            let pi = ctx.pi();
            ctx.add(&pi, &pi).ok()
        }
        _ => None,
    }
}

pub fn is_constant(name: &str) -> bool {
    matches!(name, "pi" | "π" | "e" | "tau" | "τ")
}
