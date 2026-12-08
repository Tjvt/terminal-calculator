//! Evaluator: wertet den AST aus und liefert einen `Value`.
//!
//! Das Prinzip: Ein Baumknoten wird berechnet, indem erst seine Kindknoten
//! berechnet werden (Rekursion) und dann die Operation auf deren Ergebnisse
//! angewendet wird. `Number(5)` liefert einfach 5, `Binary(+, a, b)` liefert
//! `eval(a) + eval(b)`.
//!
//! Sonderfall Binäroperatoren: Ein Ausdruck wie `1+2+3+...` bildet einen sehr
//! tiefen, nach links hängenden Baum. Damit selbst Millionen Operanden keinen
//! Stack Overflow auslösen, laufen wir den linken Ast in einer Schleife ab,
//! statt ihn rekursiv zu besuchen.

use crate::constants;
use crate::error::{CalcError, Result};
use crate::functions;
use crate::number::{Context, Value};
use crate::parser::{BinaryOp, Expr};
use crate::session::Session;

pub struct Evaluator<'a> {
    ctx: &'a mut Context,
    session: &'a Session,
}

impl<'a> Evaluator<'a> {
    pub fn new(ctx: &'a mut Context, session: &'a Session) -> Self {
        Evaluator { ctx, session }
    }

    pub fn eval(&mut self, expr: &Expr) -> Result<Value> {
        match expr {
            Expr::Number(text) => self.ctx.parse_literal(text),
            Expr::Variable(name) => self.variable(name),
            Expr::Negate(inner) => {
                let v = self.eval(inner)?;
                Ok(self.ctx.neg(&v))
            }
            Expr::Factorial(inner) => {
                let v = self.eval(inner)?;
                self.ctx.factorial(&v)
            }
            Expr::Call { name, args } => {
                // Erst alle Argumente auswerten, dann die Funktion aufrufen.
                let values = args
                    .iter()
                    .map(|a| self.eval(a))
                    .collect::<Result<Vec<_>>>()?;
                functions::call(name, self.ctx, &values)
            }
            Expr::Binary { .. } => self.eval_binary_chain(expr),
        }
    }

    /// Konstanten zuerst, dann Variablen (inkl. `ans`).
    fn variable(&mut self, name: &str) -> Result<Value> {
        if let Some(v) = constants::lookup(name, self.ctx) {
            return Ok(v);
        }
        self.session
            .get(name)
            .cloned()
            .ok_or_else(|| CalcError::UnknownVariable(name.to_string()))
    }

    /// Iterative Auswertung der linken Kette von Binärknoten (siehe Moduldoku).
    fn eval_binary_chain(&mut self, expr: &Expr) -> Result<Value> {
        // 1. Den linken Ast bis zum untersten Knoten ablaufen und die rechten Seiten merken.
        let mut pending = Vec::new();
        let mut current = expr;
        while let Expr::Binary { op, lhs, rhs } = current {
            pending.push((*op, &**rhs));
            current = lhs;
        }
        // 2. Der unterste Knoten ist der erste Operand ...
        let mut acc = self.eval(current)?;
        // 3. ... und von unten nach oben wird jede Operation angewendet.
        for (op, rhs) in pending.into_iter().rev() {
            let right = self.eval(rhs)?;
            acc = self.apply(op, &acc, &right)?;
        }
        Ok(acc)
    }

    fn apply(&mut self, op: BinaryOp, a: &Value, b: &Value) -> Result<Value> {
        match op {
            BinaryOp::Add => self.ctx.add(a, b),
            BinaryOp::Sub => self.ctx.sub(a, b),
            BinaryOp::Mul => self.ctx.mul(a, b),
            BinaryOp::Div => self.ctx.div(a, b),
            BinaryOp::Mod => self.ctx.rem(a, b),
            BinaryOp::Pow => self.ctx.pow(a, b),
        }
    }
}
