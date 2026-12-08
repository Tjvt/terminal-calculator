//! Tabelle aller Funktionen (`sin`, `sqrt`, `max`, ...).
//!
//! Jede Funktion ist ein Eintrag in `FUNCTIONS`: Name, erlaubte Argumentanzahl,
//! Beschreibung und die eigentliche Rechenfunktion. Eine neue Funktion
//! hinzuzufügen heißt nur: einen Eintrag ergänzen – Parser, `help` und
//! Autovervollständigung nutzen automatisch diese Tabelle.

use num_traits::ToPrimitive;

use crate::error::{CalcError, Result};
use crate::number::{Context, Hyperbolic, InverseTrig, RoundMode, Trig, Value};
use std::cmp::Ordering;

/// Typ einer Rechenfunktion: bekommt den Kontext und die ausgewerteten Argumente.
type FuncImpl = fn(&mut Context, &[Value]) -> Result<Value>;

pub struct Function {
    pub name: &'static str,
    /// Kleinste und größte Argumentanzahl (`None` = unbegrenzt).
    pub min_args: usize,
    pub max_args: Option<usize>,
    pub usage: &'static str,
    pub description: &'static str,
    pub call: FuncImpl,
}

impl Function {
    /// Textbeschreibung der Argumentanzahl für Fehlermeldungen.
    pub fn expected_args(&self) -> String {
        match self.max_args {
            Some(max) if max == self.min_args => max.to_string(),
            Some(max) => format!("{} bis {}", self.min_args, max),
            None => format!("mindestens {}", self.min_args),
        }
    }
}

const fn func(
    name: &'static str,
    min_args: usize,
    max_args: Option<usize>,
    usage: &'static str,
    description: &'static str,
    call: FuncImpl,
) -> Function {
    Function {
        name,
        min_args,
        max_args,
        usage,
        description,
        call,
    }
}

/// Schlägt eine Funktion anhand des Namens nach.
pub fn lookup(name: &str) -> Option<&'static Function> {
    FUNCTIONS.iter().find(|f| f.name == name)
}

/// Prüft die Argumentanzahl und ruft die Funktion auf.
pub fn call(name: &str, ctx: &mut Context, args: &[Value]) -> Result<Value> {
    let f = lookup(name).ok_or_else(|| CalcError::UnknownFunction(name.to_string()))?;
    let count_ok = args.len() >= f.min_args && f.max_args.is_none_or(|max| args.len() <= max);
    if !count_ok {
        return Err(CalcError::WrongArgumentCount(
            name.to_string(),
            f.expected_args(),
            args.len(),
        ));
    }
    (f.call)(ctx, args)
}

/// Hilfsfunktion für `round(x, n)`: Anzahl der Nachkommastellen als `i64`.
fn places(ctx: &mut Context, v: &Value) -> Result<i64> {
    ctx.as_integer(v)
        .and_then(|n| n.to_i64())
        .filter(|n| n.abs() <= 1_000_000)
        .ok_or_else(|| {
            CalcError::Domain(
                "Anzahl der Stellen muss eine (nicht zu große) ganze Zahl sein".into(),
            )
        })
}

/// Gemeinsame Logik von `min` und `max`: `wanted` ist die Ordnung, bei der ein
/// neuer Wert den bisherigen ersetzt.
fn extreme(ctx: &mut Context, args: &[Value], wanted: Ordering) -> Result<Value> {
    let mut best = args[0].clone();
    for v in &args[1..] {
        if ctx.compare(v, &best) == wanted {
            best = v.clone();
        }
    }
    Ok(best)
}

pub static FUNCTIONS: &[Function] = &[
    // --- Wurzeln, Potenzen, Beträge ---
    func("sqrt", 1, Some(1), "sqrt(x)", "Quadratwurzel", |c, a| {
        c.sqrt(&a[0])
    }),
    func("cbrt", 1, Some(1), "cbrt(x)", "Kubikwurzel", |c, a| {
        c.cbrt(&a[0])
    }),
    func(
        "root",
        2,
        Some(2),
        "root(x, n)",
        "n-te Wurzel von x",
        |c, a| c.root(&a[0], &a[1]),
    ),
    func("abs", 1, Some(1), "abs(x)", "Absolutbetrag", |c, a| {
        Ok(c.abs(&a[0]))
    }),
    func("exp", 1, Some(1), "exp(x)", "e hoch x", |c, a| c.exp(&a[0])),
    func(
        "percent",
        2,
        Some(2),
        "percent(x, p)",
        "p Prozent von x (x·p/100)",
        |c, a| {
            let product = c.mul(&a[0], &a[1])?;
            c.div(&product, &Value::Int(100.into()))
        },
    ),
    // --- Trigonometrie (Grad/Radiant je nach Modus) ---
    func("sin", 1, Some(1), "sin(x)", "Sinus", |c, a| {
        c.trig(Trig::Sin, &a[0])
    }),
    func("cos", 1, Some(1), "cos(x)", "Kosinus", |c, a| {
        c.trig(Trig::Cos, &a[0])
    }),
    func("tan", 1, Some(1), "tan(x)", "Tangens", |c, a| {
        c.trig(Trig::Tan, &a[0])
    }),
    func("asin", 1, Some(1), "asin(x)", "Arkussinus", |c, a| {
        c.inverse_trig(InverseTrig::Asin, &a[0])
    }),
    func("acos", 1, Some(1), "acos(x)", "Arkuskosinus", |c, a| {
        c.inverse_trig(InverseTrig::Acos, &a[0])
    }),
    func("atan", 1, Some(1), "atan(x)", "Arkustangens", |c, a| {
        c.inverse_trig(InverseTrig::Atan, &a[0])
    }),
    func(
        "sinh",
        1,
        Some(1),
        "sinh(x)",
        "Sinus hyperbolicus",
        |c, a| c.hyperbolic(Hyperbolic::Sinh, &a[0]),
    ),
    func(
        "cosh",
        1,
        Some(1),
        "cosh(x)",
        "Kosinus hyperbolicus",
        |c, a| c.hyperbolic(Hyperbolic::Cosh, &a[0]),
    ),
    func(
        "tanh",
        1,
        Some(1),
        "tanh(x)",
        "Tangens hyperbolicus",
        |c, a| c.hyperbolic(Hyperbolic::Tanh, &a[0]),
    ),
    func(
        "asinh",
        1,
        Some(1),
        "asinh(x)",
        "Areasinus hyperbolicus",
        |c, a| c.hyperbolic(Hyperbolic::Asinh, &a[0]),
    ),
    func(
        "acosh",
        1,
        Some(1),
        "acosh(x)",
        "Areakosinus hyperbolicus",
        |c, a| c.hyperbolic(Hyperbolic::Acosh, &a[0]),
    ),
    func(
        "atanh",
        1,
        Some(1),
        "atanh(x)",
        "Areatangens hyperbolicus",
        |c, a| c.hyperbolic(Hyperbolic::Atanh, &a[0]),
    ),
    // --- Logarithmen ---
    func(
        "log",
        1,
        Some(2),
        "log(x) oder log(x, basis)",
        "Logarithmus (ohne Basis: Basis 10)",
        |c, a| match a.get(1) {
            Some(base) => c.log_base(&a[0], base),
            None => c.log10(&a[0]),
        },
    ),
    func(
        "log2",
        1,
        Some(1),
        "log2(x)",
        "Logarithmus zur Basis 2",
        |c, a| c.log2(&a[0]),
    ),
    func(
        "log10",
        1,
        Some(1),
        "log10(x)",
        "Logarithmus zur Basis 10",
        |c, a| c.log10(&a[0]),
    ),
    func(
        "ln",
        1,
        Some(1),
        "ln(x)",
        "Natürlicher Logarithmus",
        |c, a| c.ln(&a[0]),
    ),
    // --- Runden ---
    func(
        "round",
        1,
        Some(2),
        "round(x) oder round(x, stellen)",
        "Kaufmännisch runden",
        |c, a| {
            let n = match a.get(1) {
                Some(v) => places(c, v)?,
                None => 0,
            };
            c.round_places(&a[0], n, RoundMode::HalfAway)
        },
    ),
    func("floor", 1, Some(1), "floor(x)", "Abrunden", |c, a| {
        c.round_places(&a[0], 0, RoundMode::Floor)
    }),
    func("ceil", 1, Some(1), "ceil(x)", "Aufrunden", |c, a| {
        c.round_places(&a[0], 0, RoundMode::Ceil)
    }),
    // --- Mehrere Argumente ---
    func(
        "min",
        1,
        None,
        "min(a, b, ...)",
        "Kleinster Wert",
        |c, a| extreme(c, a, Ordering::Less),
    ),
    func(
        "max",
        1,
        None,
        "max(a, b, ...)",
        "Größter Wert",
        |c, a| extreme(c, a, Ordering::Greater),
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_unique() {
        for (i, f) in FUNCTIONS.iter().enumerate() {
            assert!(
                FUNCTIONS[i + 1..].iter().all(|g| g.name != f.name),
                "doppelt: {}",
                f.name
            );
        }
    }
}
