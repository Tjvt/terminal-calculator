//! Zahlen und Rechenkern.
//!
//! Warum nicht einfach `f64`? `f64` hat nur etwa 16 gültige Dezimalstellen:
//! `99999999999999999999 * 99999999999999999999` würde falsch gerundet. Wir
//! verwenden deshalb zwei Darstellungen (`Value`):
//!
//! * `Value::Int(BigInt)`   – exakte Ganzzahl beliebiger Größe (`num-bigint`).
//! * `Value::Float(BigFloat)` – Gleitkommazahl mit einstellbarer Genauigkeit
//!   (`astro-float`), nötig für Brüche und irrationale Zahlen (`sqrt(2)`, `pi`, ...).
//!
//! Ganzzahl-Operationen (`+ - * %`, Potenzen, Fakultät, exakte Wurzeln) bleiben
//! exakt. Sobald ein Ergebnis keine Ganzzahl mehr sein kann (`1/3`, `sin(1)`),
//! wird mit `Float` weitergerechnet.
//!
//! ## Genauigkeit
//! `Context::digits()` legt fest, wie viele *signifikante Dezimalstellen* angezeigt
//! werden. Intern rechnen wir mit `GUARD_DIGITS` zusätzlichen Stellen
//! ("Schutzstellen"). Beim Anzeigen wird gerundet, dadurch erscheint z. B.
//! `sin(pi/2)` als `1` statt `0.99999...9`.
//!
//! Grenzen: Irrationale Zahlen sind immer Näherungen. Rundungsfehler von etwa
//! `10^-(digits + GUARD_DIGITS)` bleiben in Zwischenergebnissen erhalten und
//! können sich bei Differenzen fast gleicher Zahlen bemerkbar machen
//! (`sqrt(2)^2 - 2` ergibt keinen exakten 0, sondern einen winzigen Rest).

use astro_float::{BigFloat, Consts, Radix, RoundingMode};
use num_bigint::BigInt;
use num_traits::{Signed, ToPrimitive, Zero};
use std::cmp::Ordering;

use crate::error::{CalcError, Result};

/// Zusätzliche interne Stellen gegenüber der angezeigten Genauigkeit.
const GUARD_DIGITS: usize = 20;
/// Voreingestellte Anzahl signifikanter Stellen.
pub const DEFAULT_DIGITS: usize = 50;
pub const MAX_DIGITS: usize = 5000;
/// Größte Fakultät, die berechnet wird (Zeit/Speicher).
const MAX_FACTORIAL: u64 = 50_000;
/// Potenzen von Ganzzahlen werden exakt berechnet, solange das Ergebnis höchstens
/// so viele Bits hat. Darüber wird mit Gleitkomma (Näherung) weitergerechnet.
const MAX_EXACT_POW_BITS: u64 = 1_000_000;
/// Größte Zehnerpotenz, die beim Umwandeln von Dezimalzahlen exakt gebildet wird.
const MAX_POW10: i64 = 1_000_000;
const ROUNDING: RoundingMode = RoundingMode::ToEven;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Int(BigInt),
    Float(BigFloat),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AngleMode {
    Degrees,
    Radians,
}

/// Rechenumgebung: Genauigkeit, Winkelmodus und Cache für `pi`, `e`, ...
pub struct Context {
    digits: usize,
    pub angle: AngleMode,
    consts: Consts,
}

/// Rundungsart für `floor`, `ceil`, `round`.
#[derive(Clone, Copy)]
pub enum RoundMode {
    Floor,
    Ceil,
    /// Kaufmännisch: 0.5 wird von null weg gerundet.
    HalfAway,
}

/// Dezimalzahl `coeff * 10^exp` – exakt, Grundlage für Runden und Ganzzahltests.
struct Decimal {
    coeff: BigInt,
    exp: i64,
}

/// Wissenschaftliche Darstellung `d.ddd * 10^exp` als Ziffernliste (nur zum Anzeigen/Runden).
struct Sci {
    negative: bool,
    digits: Vec<u8>,
    exp: i64,
}

impl Context {
    pub fn new() -> Self {
        Context {
            digits: DEFAULT_DIGITS,
            angle: AngleMode::Radians,
            consts: Consts::new().expect("Konstanten-Cache konnte nicht angelegt werden"),
        }
    }

    pub fn digits(&self) -> usize {
        self.digits
    }

    pub fn set_digits(&mut self, digits: usize) -> Result<()> {
        if !(1..=MAX_DIGITS).contains(&digits) {
            return Err(CalcError::Command(format!(
                "Genauigkeit muss zwischen 1 und {MAX_DIGITS} Stellen liegen"
            )));
        }
        self.digits = digits;
        Ok(())
    }

    /// Interne Genauigkeit in Bits (ein Dezimalstelle ~ 3,33 Bit), auf Vielfache von 64 aufgerundet.
    fn bits(&self) -> usize {
        let raw = ((self.digits + GUARD_DIGITS) as f64 * std::f64::consts::LOG2_10).ceil() as usize;
        raw.div_ceil(64) * 64
    }

    // ------------------------------------------------------------------
    // Umwandlungen
    // ------------------------------------------------------------------

    /// Wandelt den Text einer Zahl (`"123"`, `"1.5e10"`) in einen `Value` um.
    pub fn parse_literal(&mut self, text: &str) -> Result<Value> {
        let invalid = || CalcError::InvalidNumber(text.to_string());
        let lower = text.to_ascii_lowercase();
        let (mantissa, exponent) = match lower.split_once('e') {
            Some((m, e)) => (m, e.parse::<i64>().map_err(|_| invalid())?),
            None => (lower.as_str(), 0),
        };
        let (int_part, frac_part) = mantissa.split_once('.').unwrap_or((mantissa, ""));
        let digits = format!("{int_part}{frac_part}");
        let mut coeff: BigInt = digits.parse().map_err(|_| invalid())?;
        let mut exp = exponent - frac_part.len() as i64;

        // Nachkomma-Nullen entfernen: "5.0" oder "2.50e1" sind Ganzzahlen.
        while exp < 0 && !coeff.is_zero() && (&coeff % 10u32).is_zero() {
            coeff /= 10u32;
            exp += 1;
        }
        if coeff.is_zero() {
            return Ok(Value::Int(coeff));
        }
        if (0..=MAX_POW10).contains(&exp) {
            return Ok(Value::Int(coeff * BigInt::from(10u32).pow(exp as u32)));
        }
        // Echte Dezimalzahl (oder gigantischer Exponent) -> Gleitkomma.
        let f = BigFloat::parse(&lower, Radix::Dec, self.bits(), ROUNDING, &mut self.consts);
        self.finish(f)
    }

    fn big_to_float(&mut self, n: &BigInt) -> BigFloat {
        // Genug Bits, damit auch große Ganzzahlen exakt bleiben.
        let bits = self.bits().max((n.bits() as usize + 64).div_ceil(64) * 64);
        BigFloat::parse(&n.to_string(), Radix::Dec, bits, ROUNDING, &mut self.consts)
    }

    fn as_float(&mut self, v: &Value) -> BigFloat {
        match v {
            Value::Int(n) => self.big_to_float(n),
            Value::Float(f) => f.clone(),
        }
    }

    /// Prüft ein Gleitkomma-Ergebnis: NaN/unendlich sind Fehler.
    fn finish(&self, f: BigFloat) -> Result<Value> {
        if f.is_nan() {
            Err(CalcError::Domain(
                "Ungültiges Ergebnis (außerhalb des Definitionsbereichs)".into(),
            ))
        } else if f.is_inf() {
            Err(CalcError::Overflow)
        } else {
            Ok(Value::Float(f))
        }
    }

    /// Wert auf `digits` signifikante Stellen gerundet (nur für Nicht-Null-Floats sinnvoll).
    fn sci_of(&mut self, f: &BigFloat) -> Sci {
        if f.is_zero() {
            return Sci {
                negative: false,
                digits: vec![0],
                exp: 0,
            };
        }
        // `format` liefert z. B. "-1.2345e+3" (Mantisse "d.ddd", Exponent zur Basis 10).
        let text = f
            .format(Radix::Dec, ROUNDING, &mut self.consts)
            .unwrap_or_default();
        let mut sci = Sci::parse(&text);
        sci.round_to(self.digits);
        sci
    }

    fn decimal_of(&mut self, v: &Value) -> Decimal {
        match v {
            Value::Int(n) => Decimal {
                coeff: n.clone(),
                exp: 0,
            },
            Value::Float(f) => {
                let sci = self.sci_of(f);
                sci.to_decimal()
            }
        }
    }

    /// Ganzzahl-Wert von `v`, falls `v` (auf die Anzeigegenauigkeit gerundet) ganzzahlig ist.
    pub fn as_integer(&mut self, v: &Value) -> Option<BigInt> {
        match v {
            Value::Int(n) => Some(n.clone()),
            Value::Float(_) => {
                let dec = self.decimal_of(v);
                if dec.exp >= 0 && dec.exp <= MAX_POW10 {
                    Some(dec.coeff * BigInt::from(10u32).pow(dec.exp as u32))
                } else if dec.coeff.is_zero() {
                    Some(BigInt::zero())
                } else {
                    None
                }
            }
        }
    }

    fn value_from_decimal(&mut self, mut coeff: BigInt, mut exp: i64) -> Result<Value> {
        while exp < 0 && !coeff.is_zero() && (&coeff % 10u32).is_zero() {
            coeff /= 10u32;
            exp += 1;
        }
        if exp >= 0 {
            if exp > MAX_POW10 {
                return Err(CalcError::Overflow);
            }
            Ok(Value::Int(coeff * BigInt::from(10u32).pow(exp as u32)))
        } else {
            self.parse_literal(&format!("{coeff}e{exp}"))
        }
    }

    // ------------------------------------------------------------------
    // Ausgabe
    // ------------------------------------------------------------------

    /// Formatiert einen Wert für die Ausgabe. Ganzzahlen werden vollständig
    /// ausgegeben, Dezimalzahlen auf `digits` signifikante Stellen gerundet.
    pub fn format(&mut self, v: &Value) -> String {
        match v {
            Value::Int(n) => n.to_string(),
            Value::Float(f) => self.sci_of(f).render(),
        }
    }

    // ------------------------------------------------------------------
    // Grundrechenarten
    // ------------------------------------------------------------------

    pub fn add(&mut self, a: &Value, b: &Value) -> Result<Value> {
        if let (Value::Int(x), Value::Int(y)) = (a, b) {
            return Ok(Value::Int(x + y));
        }
        let (x, y) = (self.as_float(a), self.as_float(b));
        let r = x.add(&y, self.bits(), ROUNDING);
        self.finish(r)
    }

    pub fn sub(&mut self, a: &Value, b: &Value) -> Result<Value> {
        if let (Value::Int(x), Value::Int(y)) = (a, b) {
            return Ok(Value::Int(x - y));
        }
        let (x, y) = (self.as_float(a), self.as_float(b));
        let r = x.sub(&y, self.bits(), ROUNDING);
        self.finish(r)
    }

    pub fn mul(&mut self, a: &Value, b: &Value) -> Result<Value> {
        if let (Value::Int(x), Value::Int(y)) = (a, b) {
            return Ok(Value::Int(x * y));
        }
        let (x, y) = (self.as_float(a), self.as_float(b));
        let r = x.mul(&y, self.bits(), ROUNDING);
        self.finish(r)
    }

    pub fn div(&mut self, a: &Value, b: &Value) -> Result<Value> {
        if b.is_zero() {
            return Err(CalcError::DivisionByZero);
        }
        if let (Value::Int(x), Value::Int(y)) = (a, b)
            && (x % y).is_zero()
        {
            return Ok(Value::Int(x / y));
        }
        let (x, y) = (self.as_float(a), self.as_float(b));
        let r = x.div(&y, self.bits(), ROUNDING);
        self.finish(r)
    }

    /// Rest der Division; das Vorzeichen folgt dem Dividenden (`-7 % 3 = -1`).
    pub fn rem(&mut self, a: &Value, b: &Value) -> Result<Value> {
        if b.is_zero() {
            return Err(CalcError::ModuloByZero);
        }
        if let (Value::Int(x), Value::Int(y)) = (a, b) {
            return Ok(Value::Int(x % y));
        }
        let (x, y) = (self.as_float(a), self.as_float(b));
        self.finish(x.rem(&y))
    }

    pub fn neg(&mut self, a: &Value) -> Value {
        match a {
            Value::Int(n) => Value::Int(-n),
            Value::Float(f) => Value::Float(f.neg()),
        }
    }

    pub fn abs(&mut self, a: &Value) -> Value {
        match a {
            Value::Int(n) => Value::Int(n.abs()),
            Value::Float(f) => Value::Float(f.abs()),
        }
    }

    pub fn pow(&mut self, base: &Value, exp: &Value) -> Result<Value> {
        let int_exp = self.as_integer(exp);

        if let Some(n) = &int_exp {
            // Exakter Weg: Ganzzahl hoch nichtnegative Ganzzahl.
            if let (Value::Int(b), Some(e)) = (base, n.to_u32())
                && b.bits().saturating_mul(e as u64) <= MAX_EXACT_POW_BITS
            {
                return Ok(Value::Int(b.pow(e)));
            }
        }
        if base.is_zero() && exp.is_negative() {
            return Err(CalcError::DivisionByZero);
        }
        if base.is_negative() && int_exp.is_none() {
            return Err(CalcError::Domain(
                "Potenz einer negativen Zahl mit nicht-ganzzahligem Exponenten ist nicht reell"
                    .into(),
            ));
        }
        // Hinweis: `BigFloat::pow` kann bei exakt darstellbaren Ergebnissen (z. B. 1.5^2)
        // endlos rechnen. Wir bauen die Potenz deshalb selbst aus einfacheren Schritten.
        match int_exp {
            Some(n) => self.pow_integer(base, &n),
            None => {
                // x^y = e^(y * ln x) für x > 0
                if base.is_zero() {
                    return Ok(Value::Int(BigInt::zero()));
                }
                let ln = self.ln(base)?;
                let scaled = self.mul(exp, &ln)?;
                self.exp(&scaled)
            }
        }
    }

    /// Potenz mit ganzzahligem Exponenten durch wiederholtes Quadrieren
    /// ("square and multiply"): `x^13 = x^8 * x^4 * x^1` braucht nur ~log2(n) Multiplikationen.
    fn pow_integer(&mut self, base: &Value, n: &BigInt) -> Result<Value> {
        let bits = self.bits();
        let mut square = self.as_float(base);
        let mut result = BigFloat::from_i32(1, bits);
        for i in 0..n.magnitude().bits() {
            if n.magnitude().bit(i) {
                result = result.mul(&square, bits, ROUNDING);
            }
            square = square.mul(&square, bits, ROUNDING);
            if result.is_inf() || result.is_nan() {
                break;
            }
        }
        if n.is_negative() {
            result = BigFloat::from_i32(1, bits).div(&result, bits, ROUNDING);
        }
        self.finish(result)
    }

    pub fn factorial(&mut self, a: &Value) -> Result<Value> {
        let n = self
            .as_integer(a)
            .filter(|n| !n.is_negative())
            .ok_or_else(|| {
                CalcError::Domain("Fakultät ist nur für ganze Zahlen ≥ 0 definiert".into())
            })?;
        let n = n.to_u64().filter(|&n| n <= MAX_FACTORIAL).ok_or_else(|| {
            CalcError::Domain(format!(
                "Fakultät ist auf höchstens {MAX_FACTORIAL}! begrenzt"
            ))
        })?;
        let mut result = BigInt::from(1u32);
        for i in 2..=n {
            result *= i;
        }
        Ok(Value::Int(result))
    }

    // ------------------------------------------------------------------
    // Wurzeln, Exponentialfunktion, Logarithmen
    // ------------------------------------------------------------------

    pub fn sqrt(&mut self, a: &Value) -> Result<Value> {
        if a.is_negative() {
            return Err(CalcError::Domain(
                "Wurzel aus einer negativen Zahl ist nicht reell".into(),
            ));
        }
        if let Value::Int(n) = a {
            let r = n.sqrt();
            if &(&r * &r) == n {
                return Ok(Value::Int(r));
            }
        }
        let x = self.as_float(a);
        let r = x.sqrt(self.bits(), ROUNDING);
        self.finish(r)
    }

    pub fn cbrt(&mut self, a: &Value) -> Result<Value> {
        self.root(a, &Value::Int(BigInt::from(3u32)))
    }

    /// n-te Wurzel. Für ungerade `n` sind auch negative Radikanden erlaubt.
    pub fn root(&mut self, a: &Value, n: &Value) -> Result<Value> {
        let n = self
            .as_integer(n)
            .filter(|n| n.is_positive())
            .ok_or_else(|| {
                CalcError::Domain("Wurzelexponent muss eine positive ganze Zahl sein".into())
            })?;
        let odd = (&n % 2u32) == BigInt::from(1u32);
        if a.is_negative() && !odd {
            return Err(CalcError::Domain(
                "Gerade Wurzel einer negativen Zahl ist nicht reell".into(),
            ));
        }
        // Wurzel aus dem Betrag ziehen und das Vorzeichen später wieder anbringen.
        let magnitude = self.abs(a);

        let mut result = None;
        if let (Value::Int(m), Some(k)) = (&magnitude, n.to_u32()) {
            let r = m.nth_root(k);
            if r.pow(k) == *m {
                result = Some(Value::Int(r)); // exakte Wurzel, z. B. cbrt(27) = 3
            }
        }
        let result = match result {
            Some(r) => r,
            None => {
                let inverse = self.div(&Value::Int(BigInt::from(1u32)), &Value::Int(n))?;
                self.pow(&magnitude, &inverse)?
            }
        };
        Ok(if a.is_negative() {
            self.neg(&result)
        } else {
            result
        })
    }

    pub fn exp(&mut self, a: &Value) -> Result<Value> {
        let x = self.as_float(a);
        let r = x.exp(self.bits(), ROUNDING, &mut self.consts);
        self.finish(r)
    }

    fn check_positive(&self, a: &Value) -> Result<()> {
        if a.is_zero() || a.is_negative() {
            Err(CalcError::Domain(
                "Logarithmus ist nur für Zahlen > 0 definiert".into(),
            ))
        } else {
            Ok(())
        }
    }

    pub fn ln(&mut self, a: &Value) -> Result<Value> {
        self.check_positive(a)?;
        let x = self.as_float(a);
        let r = x.ln(self.bits(), ROUNDING, &mut self.consts);
        self.finish(r)
    }

    pub fn log2(&mut self, a: &Value) -> Result<Value> {
        self.check_positive(a)?;
        let x = self.as_float(a);
        let r = x.log2(self.bits(), ROUNDING, &mut self.consts);
        self.finish(r)
    }

    pub fn log10(&mut self, a: &Value) -> Result<Value> {
        self.check_positive(a)?;
        let x = self.as_float(a);
        let r = x.log10(self.bits(), ROUNDING, &mut self.consts);
        self.finish(r)
    }

    /// Logarithmus zu beliebiger Basis: `log(x, b) = ln(x) / ln(b)`.
    pub fn log_base(&mut self, a: &Value, base: &Value) -> Result<Value> {
        self.check_positive(base)?;
        if *base == Value::Int(BigInt::from(1u32)) {
            return Err(CalcError::Domain(
                "Logarithmus zur Basis 1 ist nicht definiert".into(),
            ));
        }
        let (num, den) = (self.ln(a)?, self.ln(base)?);
        self.div(&num, &den)
    }

    // ------------------------------------------------------------------
    // Trigonometrie
    // ------------------------------------------------------------------

    pub fn pi(&mut self) -> Value {
        Value::Float(self.consts.pi(self.bits(), ROUNDING))
    }

    pub fn e(&mut self) -> Value {
        Value::Float(self.consts.e(self.bits(), ROUNDING))
    }

    /// Winkel -> Bogenmaß (je nach Modus).
    fn angle_to_radians(&mut self, a: &Value) -> Result<Value> {
        match self.angle {
            AngleMode::Radians => Ok(a.clone()),
            AngleMode::Degrees => {
                let pi = self.pi();
                let scaled = self.mul(a, &pi)?;
                self.div(&scaled, &Value::Int(BigInt::from(180u32)))
            }
        }
    }

    /// Bogenmaß -> Winkel (je nach Modus).
    fn radians_to_angle(&mut self, a: &Value) -> Result<Value> {
        match self.angle {
            AngleMode::Radians => Ok(a.clone()),
            AngleMode::Degrees => {
                let pi = self.pi();
                let scaled = self.mul(a, &Value::Int(BigInt::from(180u32)))?;
                self.div(&scaled, &pi)
            }
        }
    }

    /// `sin`, `cos`, `tan`. `kind` wählt die Funktion.
    pub fn trig(&mut self, kind: Trig, a: &Value) -> Result<Value> {
        if kind == Trig::Tan
            && self.angle == AngleMode::Degrees
            && let Some(n) = self.as_integer(a)
            && (&n % 180u32).abs() == BigInt::from(90u32)
        {
            return Err(CalcError::Domain(
                "tan ist an dieser Stelle nicht definiert".into(),
            ));
        }
        let rad = self.angle_to_radians(a)?;
        let x = self.as_float(&rad);
        let (p, cc) = (self.bits(), &mut self.consts);
        let r = match kind {
            Trig::Sin => x.sin(p, ROUNDING, cc),
            Trig::Cos => x.cos(p, ROUNDING, cc),
            Trig::Tan => x.tan(p, ROUNDING, cc),
        };
        let result = self.finish(r)?;
        self.clean_trig_result(kind, &x, result)
    }

    /// Rundungsrauschen entfernen: `sin(pi)` ist mathematisch 0, numerisch aber
    /// ~1e-70. Ein so winziges Ergebnis bei großem Argument wird zu 0.
    /// Bei `tan` ist ein riesiges Ergebnis (`tan(pi/2)`) ein Polstelle.
    fn clean_trig_result(&mut self, kind: Trig, arg: &BigFloat, result: Value) -> Result<Value> {
        let Value::Float(r) = &result else {
            return Ok(result);
        };
        let tiny = self.pow10_float(-((self.digits + GUARD_DIGITS / 2) as i64));
        let big = self.pow10_float((self.digits + GUARD_DIGITS / 2) as i64);
        let arg_is_large = arg.abs().cmp(&self.half()).is_some_and(|c| c > 0);
        let magnitude = r.abs();
        if arg_is_large && magnitude.cmp(&tiny).is_some_and(|c| c < 0) {
            return Ok(Value::Int(BigInt::zero()));
        }
        if kind == Trig::Tan && magnitude.cmp(&big).is_some_and(|c| c > 0) {
            return Err(CalcError::Domain(
                "tan ist an dieser Stelle nicht definiert".into(),
            ));
        }
        Ok(result)
    }

    fn half(&mut self) -> BigFloat {
        BigFloat::parse("0.5", Radix::Dec, 64, ROUNDING, &mut self.consts)
    }

    fn pow10_float(&mut self, exp: i64) -> BigFloat {
        BigFloat::parse(
            &format!("1e{exp}"),
            Radix::Dec,
            128,
            ROUNDING,
            &mut self.consts,
        )
    }

    /// `asin`, `acos`, `atan` – das Ergebnis wird je nach Modus in Grad umgerechnet.
    pub fn inverse_trig(&mut self, kind: InverseTrig, a: &Value) -> Result<Value> {
        let x = self.as_float(a);
        let (p, cc) = (self.bits(), &mut self.consts);
        let r = match kind {
            InverseTrig::Asin => x.asin(p, ROUNDING, cc),
            InverseTrig::Acos => x.acos(p, ROUNDING, cc),
            InverseTrig::Atan => x.atan(p, ROUNDING, cc),
        };
        let rad = self.finish(r)?;
        self.radians_to_angle(&rad)
    }

    /// Hyperbelfunktionen (`sinh`, `cosh`, `tanh`, `asinh`, ...): unabhängig vom Winkelmodus.
    pub fn hyperbolic(&mut self, kind: Hyperbolic, a: &Value) -> Result<Value> {
        let x = self.as_float(a);
        let (p, cc) = (self.bits(), &mut self.consts);
        let r = match kind {
            Hyperbolic::Sinh => x.sinh(p, ROUNDING, cc),
            Hyperbolic::Cosh => x.cosh(p, ROUNDING, cc),
            Hyperbolic::Tanh => x.tanh(p, ROUNDING, cc),
            Hyperbolic::Asinh => x.asinh(p, ROUNDING, cc),
            Hyperbolic::Acosh => x.acosh(p, ROUNDING, cc),
            Hyperbolic::Atanh => x.atanh(p, ROUNDING, cc),
        };
        self.finish(r)
    }

    // ------------------------------------------------------------------
    // Runden, Vergleichen
    // ------------------------------------------------------------------

    /// Rundet `a` auf `places` Nachkommastellen (negativ = Zehner, Hunderter, ...).
    pub fn round_places(&mut self, a: &Value, places: i64, mode: RoundMode) -> Result<Value> {
        if let Value::Int(_) = a
            && places >= 0
        {
            return Ok(a.clone());
        }
        let dec = self.decimal_of(a);
        let k = dec.round_at(places, mode)?;
        self.value_from_decimal(k, -places)
    }

    pub fn compare(&mut self, a: &Value, b: &Value) -> Ordering {
        if let (Value::Int(x), Value::Int(y)) = (a, b) {
            return x.cmp(y);
        }
        let (x, y) = (self.as_float(a), self.as_float(b));
        match x.cmp(&y) {
            Some(c) if c > 0 => Ordering::Greater,
            Some(c) if c < 0 => Ordering::Less,
            _ => Ordering::Equal,
        }
    }
}

impl Default for Context {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trig {
    Sin,
    Cos,
    Tan,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InverseTrig {
    Asin,
    Acos,
    Atan,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hyperbolic {
    Sinh,
    Cosh,
    Tanh,
    Asinh,
    Acosh,
    Atanh,
}

impl Value {
    pub fn is_zero(&self) -> bool {
        match self {
            Value::Int(n) => n.is_zero(),
            Value::Float(f) => f.is_zero(),
        }
    }

    pub fn is_negative(&self) -> bool {
        match self {
            Value::Int(n) => n.is_negative(),
            Value::Float(f) => f.is_negative() && !f.is_zero(),
        }
    }
}

impl Decimal {
    /// Rundet auf `places` Nachkommastellen und liefert die ganze Zahl `round(value * 10^places)`.
    fn round_at(&self, places: i64, mode: RoundMode) -> Result<BigInt> {
        let shift = self.exp + places;
        if shift >= 0 {
            if shift > MAX_POW10 {
                return Err(CalcError::Overflow);
            }
            return Ok(&self.coeff * BigInt::from(10u32).pow(shift as u32));
        }
        // Teilen durch 10^(-shift). Ist der Teiler größer als die Zahl selbst, ändert
        // sich das Ergebnis nicht mehr – wir begrenzen ihn, um riesige Zahlen zu vermeiden.
        let len = self.coeff.abs().to_string().len() as i64;
        let divisor = BigInt::from(10u32).pow((-shift).min(len + 1) as u32);
        let quotient = &self.coeff / &divisor; // schneidet Richtung 0 ab
        let remainder = &self.coeff % &divisor;
        let one = BigInt::from(1u32);
        Ok(match mode {
            RoundMode::Floor if remainder.is_negative() => quotient - one,
            RoundMode::Ceil if remainder.is_positive() => quotient + one,
            RoundMode::HalfAway if remainder.abs() * 2u32 >= divisor => {
                if self.coeff.is_negative() {
                    quotient - one
                } else {
                    quotient + one
                }
            }
            _ => quotient,
        })
    }
}

impl Sci {
    /// Liest die Ausgabe von `BigFloat::format`, z. B. `-1.2345e+3` oder `5.e-1`.
    fn parse(text: &str) -> Sci {
        let (negative, rest) = match text.strip_prefix('-') {
            Some(r) => (true, r),
            None => (false, text),
        };
        let (mantissa, exp) = rest.split_once('e').unwrap_or((rest, "0"));
        let digits: Vec<u8> = mantissa
            .bytes()
            .filter(u8::is_ascii_digit)
            .map(|b| b - b'0')
            .collect();
        Sci {
            negative,
            digits: if digits.is_empty() { vec![0] } else { digits },
            exp: exp.trim_start_matches('+').parse().unwrap_or(0),
        }
    }

    /// Rundet auf `n` signifikante Stellen und entfernt überflüssige Endnullen.
    fn round_to(&mut self, n: usize) {
        if self.digits.len() > n {
            let round_up = self.digits[n] >= 5;
            self.digits.truncate(n);
            if round_up {
                // +1 mit Übertrag von hinten
                let mut i = n;
                loop {
                    if i == 0 {
                        self.digits.insert(0, 1); // 999 -> 1000
                        self.digits.truncate(n);
                        self.exp += 1;
                        break;
                    }
                    i -= 1;
                    if self.digits[i] == 9 {
                        self.digits[i] = 0;
                    } else {
                        self.digits[i] += 1;
                        break;
                    }
                }
            }
        }
        while self.digits.len() > 1 && self.digits.last() == Some(&0) {
            self.digits.pop();
        }
    }

    fn is_zero(&self) -> bool {
        self.digits.iter().all(|&d| d == 0)
    }

    fn to_decimal(&self) -> Decimal {
        let text: String = self.digits.iter().map(|d| char::from(b'0' + d)).collect();
        let mut coeff: BigInt = text.parse().unwrap_or_default();
        if self.negative {
            coeff = -coeff;
        }
        Decimal {
            coeff,
            exp: self.exp - (self.digits.len() as i64 - 1),
        }
    }

    /// Dezimaldarstellung: normale Schreibweise für "gewöhnliche" Größen, sonst `1.5e-10`.
    fn render(&self) -> String {
        if self.is_zero() {
            return "0".into();
        }
        let sign = if self.negative { "-" } else { "" };
        let digits: String = self.digits.iter().map(|d| char::from(b'0' + d)).collect();
        let len = digits.len() as i64;

        if (-7..21).contains(&self.exp) {
            if self.exp < 0 {
                format!("{sign}0.{}{digits}", "0".repeat((-self.exp - 1) as usize))
            } else if len <= self.exp + 1 {
                format!(
                    "{sign}{digits}{}",
                    "0".repeat((self.exp + 1 - len) as usize)
                )
            } else {
                let (int_part, frac_part) = digits.split_at((self.exp + 1) as usize);
                format!("{sign}{int_part}.{frac_part}")
            }
        } else {
            let (first, rest) = digits.split_at(1);
            let mantissa = if rest.is_empty() {
                first.to_string()
            } else {
                format!("{first}.{rest}")
            };
            format!("{sign}{mantissa}e{}", self.exp)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sci(text: &str, digits: usize) -> String {
        let mut s = Sci::parse(text);
        s.round_to(digits);
        s.render()
    }

    #[test]
    fn sci_rounding_with_carry() {
        assert_eq!(sci("9.9999e+0", 3), "10");
        assert_eq!(sci("1.2345e+0", 3), "1.23");
        assert_eq!(sci("1.2355e+0", 3), "1.24");
        assert_eq!(sci("9.996e-3", 3), "0.01");
        assert_eq!(sci("-1.5e+0", 5), "-1.5");
    }

    #[test]
    fn sci_rendering() {
        assert_eq!(sci("1.e+0", 10), "1");
        assert_eq!(sci("5.e-1", 10), "0.5");
        assert_eq!(sci("1.2e+3", 10), "1200");
        assert_eq!(sci("1.2345e+2", 10), "123.45");
        assert_eq!(sci("1.5e-10", 10), "1.5e-10");
        assert_eq!(sci("1.5e+25", 10), "1.5e25");
        assert_eq!(sci("1.e-7", 10), "0.0000001");
        assert_eq!(sci("1.e-8", 10), "1e-8");
    }

    #[test]
    fn literals() {
        let mut ctx = Context::new();
        assert_eq!(ctx.parse_literal("42").unwrap(), Value::Int(42.into()));
        assert_eq!(ctx.parse_literal("5.0").unwrap(), Value::Int(5.into()));
        assert_eq!(ctx.parse_literal("1.5e1").unwrap(), Value::Int(15.into()));
        assert_eq!(ctx.parse_literal("0.0").unwrap(), Value::Int(0.into()));
        assert!(matches!(ctx.parse_literal("0.5").unwrap(), Value::Float(_)));
        assert!(matches!(
            ctx.parse_literal("1e-5").unwrap(),
            Value::Float(_)
        ));
    }

    #[test]
    fn integer_detection_uses_display_precision() {
        let mut ctx = Context::new();
        let two = ctx.parse_literal("2").unwrap();
        let almost = ctx.sqrt(&two).unwrap();
        let squared = ctx.mul(&almost, &almost).unwrap(); // 1.99999...
        assert_eq!(ctx.as_integer(&squared), Some(2.into()));
        assert_eq!(ctx.as_integer(&almost), None);
    }

    #[test]
    fn exact_integer_operations_stay_exact() {
        let mut ctx = Context::new();
        let big = ctx.parse_literal("123456789012345678901234567890").unwrap();
        let three = ctx.parse_literal("3").unwrap();
        let product = ctx.mul(&big, &three).unwrap();
        assert_eq!(ctx.format(&product), "370370367037037036703703703670");
        assert_eq!(ctx.div(&product, &three).unwrap(), big);
        // 123456789012345678901234567890 ist durch 3 teilbar -> bleibt exakte Ganzzahl.
        let quotient = ctx.div(&big, &three).unwrap();
        assert_eq!(ctx.format(&quotient), "41152263004115226300411522630");
        let seven = ctx.parse_literal("4").unwrap();
        assert!(matches!(ctx.div(&big, &seven).unwrap(), Value::Float(_)));
    }
}
