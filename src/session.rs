//! Sitzungszustand: Variablen, letztes Ergebnis (`ans`) und Berechnungsverlauf.

use std::collections::BTreeMap;

use crate::constants;
use crate::error::{CalcError, Result};
use crate::functions;
use crate::number::Value;

/// Ein Eintrag im Verlauf: Eingabe und formatiertes Ergebnis.
pub struct HistoryEntry {
    pub input: String,
    pub result: String,
}

#[derive(Default)]
pub struct Session {
    /// `BTreeMap` sortiert nach Namen – praktisch für die Ausgabe von `vars`.
    variables: BTreeMap<String, Value>,
    ans: Option<Value>,
    history: Vec<HistoryEntry>,
}

impl Session {
    pub fn new() -> Self {
        Self::default()
    }

    /// Variable oder `ans` nachschlagen.
    pub fn get(&self, name: &str) -> Option<&Value> {
        if name == "ans" {
            return self.ans.as_ref();
        }
        self.variables.get(name)
    }

    /// Variable setzen. Namen von Konstanten, Funktionen und `ans` sind geschützt.
    pub fn set(&mut self, name: &str, value: Value) -> Result<()> {
        if name == "ans" || constants::is_constant(name) || functions::lookup(name).is_some() {
            return Err(CalcError::ReservedName(name.to_string()));
        }
        self.variables.insert(name.to_string(), value);
        Ok(())
    }

    pub fn set_ans(&mut self, value: Value) {
        self.ans = Some(value);
    }

    pub fn variables(&self) -> impl Iterator<Item = (&String, &Value)> {
        self.variables.iter()
    }

    pub fn variable_names(&self) -> impl Iterator<Item = &String> {
        self.variables.keys()
    }

    pub fn clear_variables(&mut self) {
        self.variables.clear();
    }

    pub fn push_history(&mut self, input: &str, result: &str) {
        self.history.push(HistoryEntry {
            input: input.to_string(),
            result: result.to_string(),
        });
    }

    pub fn history(&self) -> &[HistoryEntry] {
        &self.history
    }
}
