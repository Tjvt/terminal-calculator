//! Parser: Tokens -> Abstract Syntax Tree (AST).
//!
//! Der AST ist ein Baum, der die *Struktur* eines Ausdrucks abbildet. Aus
//! `1 + 2 * 3` wird:
//!
//! ```text
//!         Binary(+)
//!        /         \
//!   Number(1)    Binary(*)
//!                /       \
//!           Number(2)  Number(3)
//! ```
//!
//! Die Rechenregeln (Priorität!) stecken in der Form des Baums: Was tiefer
//! im Baum hängt, wird zuerst berechnet.
//!
//! Wir nutzen einen *rekursiven Abstiegsparser*: Pro Prioritätsstufe gibt es eine
//! Funktion, die die nächsthöhere Stufe aufruft. Die Grammatik (von niedriger zu
//! hoher Priorität):
//!
//! ```text
//! statement := IDENT '=' expr | expr
//! expr      := term   (('+' | '-') term)*
//! term      := unary  (('*' | '/' | '%' | <implizit>) unary)*
//! unary     := ('-' | '+') unary | power
//! power     := postfix (('^') unary)?          // rechtsassoziativ!
//! postfix   := primary '!'*
//! primary   := NUMBER | IDENT | IDENT '(' args ')' | '(' expr ')'
//! ```
//!
//! Warum ergibt das die gewünschten Regeln?
//! * `-2^2`: `unary` sieht `-` und parst danach `power` (`2^2`) -> `-(2^2)` = -4.
//! * `2^2^3`: rechts vom `^` steht wieder `unary -> power`, also `2^(2^3)` = 256.
//! * `2^-1`: rechts vom `^` ist `unary` erlaubt, daher geht ein Vorzeichen.
//! * `1 - 2 - 3`: die Schleife in `expr` baut links-assoziativ `(1-2)-3`.

use crate::error::{CalcError, Result};
use crate::functions;
use crate::tokenizer::{SpannedToken, Token};

/// Maximale Verschachtelungstiefe (Klammern, Vorzeichen, Potenzen, ...).
/// Verhindert einen Stack Overflow durch die rekursive Auswertung.
pub const MAX_DEPTH: usize = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
}

/// Ein Knoten des Syntaxbaums.
#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    /// Zahl als Text (z. B. "1.5e10"); die Umwandlung passiert erst im Evaluator.
    Number(String),
    /// Variable oder Konstante (`x`, `pi`, `ans`).
    Variable(String),
    /// Vorzeichenwechsel `-x`.
    Negate(Box<Expr>),
    /// Fakultät `x!`.
    Factorial(Box<Expr>),
    Binary {
        op: BinaryOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    Call {
        name: String,
        args: Vec<Expr>,
    },
}

/// Eine Eingabezeile ist entweder ein Ausdruck oder eine Zuweisung.
#[derive(Debug, Clone, PartialEq)]
pub enum Statement {
    Expression(Expr),
    Assignment(String, Expr),
}

// Ein Ausdruck wie `1+1+1+...+1` mit Millionen Termen ergibt einen sehr tiefen,
// nach links wachsenden Baum. Das normale (rekursive) Aufräumen von Rust würde
// dabei den Stack sprengen. Deshalb räumen wir den linken Ast iterativ ab.
impl Drop for Expr {
    fn drop(&mut self) {
        let placeholder = || Expr::Number(String::new());
        let Expr::Binary { lhs, .. } = self else {
            return;
        };
        let mut current = std::mem::replace(&mut **lhs, placeholder());
        loop {
            let next = match &mut current {
                Expr::Binary { lhs, .. } => Some(std::mem::replace(&mut **lhs, placeholder())),
                _ => None,
            };
            drop(current); // flach: der linke Ast ist jetzt leer
            match next {
                Some(n) => current = n,
                None => break,
            }
        }
    }
}

/// Parst eine komplette Eingabezeile.
pub fn parse(tokens: &[SpannedToken]) -> Result<Statement> {
    let mut parser = Parser {
        tokens,
        pos: 0,
        depth: 0,
    };

    // Zuweisung erkennen: `name = ...`
    let statement = if let (Some(Token::Ident(name)), Some(Token::Assign)) =
        (parser.peek(), tokens.get(1).map(|t| &t.token))
    {
        let name = name.clone();
        parser.pos = 2;
        Statement::Assignment(name, parser.parse_expr()?)
    } else {
        Statement::Expression(parser.parse_expr()?)
    };

    // Es darf nichts übrig bleiben (z. B. `2 3` oder `2 )`).
    match parser.tokens.get(parser.pos) {
        None => Ok(statement),
        Some(t) => Err(CalcError::UnexpectedToken(t.token.describe(), t.pos)),
    }
}

struct Parser<'a> {
    tokens: &'a [SpannedToken],
    pos: usize,
    depth: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos).map(|t| &t.token)
    }

    fn advance(&mut self) {
        self.pos += 1;
    }

    /// Erhöht die Tiefe; Fehler, wenn zu tief.
    fn enter(&mut self) -> Result<()> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            Err(CalcError::TooDeeplyNested(MAX_DEPTH))
        } else {
            Ok(())
        }
    }

    fn leave(&mut self) {
        self.depth -= 1;
    }

    /// expr := term (('+' | '-') term)*
    fn parse_expr(&mut self) -> Result<Expr> {
        self.enter()?;
        let mut lhs = self.parse_term()?;
        while let Some(op) = match self.peek() {
            Some(Token::Plus) => Some(BinaryOp::Add),
            Some(Token::Minus) => Some(BinaryOp::Sub),
            _ => None,
        } {
            self.advance();
            let rhs = self.parse_term()?;
            lhs = binary(op, lhs, rhs);
        }
        self.leave();
        Ok(lhs)
    }

    /// term := unary (('*' | '/' | '%' | implizit) unary)*
    fn parse_term(&mut self) -> Result<Expr> {
        let mut lhs = self.parse_unary()?;
        loop {
            let op = match self.peek() {
                Some(Token::Star) => BinaryOp::Mul,
                Some(Token::Slash) => BinaryOp::Div,
                Some(Token::Percent) => BinaryOp::Mod,
                // Implizite Multiplikation: `2pi`, `2(3+4)`, `(1+2)(3+4)`, `3x`.
                // Ein direkt folgender Name oder eine Klammer startet einen neuen Faktor.
                Some(Token::Ident(_)) | Some(Token::LParen) => {
                    let rhs = self.parse_unary()?;
                    lhs = binary(BinaryOp::Mul, lhs, rhs);
                    continue;
                }
                _ => break,
            };
            self.advance();
            let rhs = self.parse_unary()?;
            lhs = binary(op, lhs, rhs);
        }
        Ok(lhs)
    }

    /// unary := ('-' | '+') unary | power
    fn parse_unary(&mut self) -> Result<Expr> {
        match self.peek() {
            Some(Token::Minus) => {
                self.advance();
                self.enter()?;
                let operand = self.parse_unary()?;
                self.leave();
                Ok(Expr::Negate(Box::new(operand)))
            }
            Some(Token::Plus) => {
                self.advance();
                self.enter()?;
                let operand = self.parse_unary()?;
                self.leave();
                Ok(operand)
            }
            _ => self.parse_power(),
        }
    }

    /// power := postfix ('^' unary)?
    fn parse_power(&mut self) -> Result<Expr> {
        let base = self.parse_postfix()?;
        if self.peek() == Some(&Token::Caret) {
            self.advance();
            // Rekursion über `parse_unary` macht die Potenz rechtsassoziativ.
            self.enter()?;
            let exponent = self.parse_unary()?;
            self.leave();
            return Ok(binary(BinaryOp::Pow, base, exponent));
        }
        Ok(base)
    }

    /// postfix := primary '!'*
    fn parse_postfix(&mut self) -> Result<Expr> {
        let mut expr = self.parse_primary()?;
        let mut bangs = 0;
        while self.peek() == Some(&Token::Bang) {
            self.advance();
            bangs += 1;
            self.depth += 1;
            if self.depth > MAX_DEPTH {
                return Err(CalcError::TooDeeplyNested(MAX_DEPTH));
            }
            expr = Expr::Factorial(Box::new(expr));
        }
        self.depth -= bangs;
        Ok(expr)
    }

    /// primary := NUMBER | IDENT | IDENT '(' args ')' | '(' expr ')'
    fn parse_primary(&mut self) -> Result<Expr> {
        let Some(spanned) = self.tokens.get(self.pos) else {
            return Err(CalcError::UnexpectedEnd);
        };
        let (token, pos) = (spanned.token.clone(), spanned.pos);
        self.advance();

        match token {
            Token::Number(text) => Ok(Expr::Number(text)),
            Token::Ident(name) => {
                // `sin(...)` ist ein Funktionsaufruf. Steht dagegen hinter einem
                // Variablennamen eine Klammer (`x(3+1)`), ist das Multiplikation.
                if self.peek() == Some(&Token::LParen) && functions::lookup(&name).is_some() {
                    self.advance();
                    let args = self.parse_args()?;
                    Ok(Expr::Call { name, args })
                } else {
                    Ok(Expr::Variable(name))
                }
            }
            Token::LParen => {
                let inner = self.parse_expr()?;
                self.expect_rparen()?;
                Ok(inner)
            }
            other => Err(CalcError::UnexpectedToken(other.describe(), pos)),
        }
    }

    /// Argumentliste einer Funktion; die öffnende Klammer ist schon gelesen.
    fn parse_args(&mut self) -> Result<Vec<Expr>> {
        let mut args = Vec::new();
        if self.peek() == Some(&Token::RParen) {
            self.advance();
            return Ok(args);
        }
        loop {
            args.push(self.parse_expr()?);
            match self.peek() {
                Some(Token::Comma) => self.advance(),
                _ => break,
            }
        }
        self.expect_rparen()?;
        Ok(args)
    }

    fn expect_rparen(&mut self) -> Result<()> {
        match self.tokens.get(self.pos) {
            Some(t) if t.token == Token::RParen => {
                self.advance();
                Ok(())
            }
            Some(t) => Err(CalcError::UnexpectedToken(t.token.describe(), t.pos)),
            None => Err(CalcError::MissingClosingParen),
        }
    }
}

fn binary(op: BinaryOp, lhs: Expr, rhs: Expr) -> Expr {
    Expr::Binary {
        op,
        lhs: Box::new(lhs),
        rhs: Box::new(rhs),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tokenizer::tokenize;

    fn expr(input: &str) -> Expr {
        match parse(&tokenize(input).unwrap()).unwrap() {
            Statement::Expression(e) => e,
            other => panic!("kein Ausdruck: {other:?}"),
        }
    }

    fn num(s: &str) -> Box<Expr> {
        Box::new(Expr::Number(s.into()))
    }

    #[test]
    fn precedence_mul_before_add() {
        assert_eq!(
            expr("1+2*3"),
            Expr::Binary {
                op: BinaryOp::Add,
                lhs: num("1"),
                rhs: Box::new(Expr::Binary {
                    op: BinaryOp::Mul,
                    lhs: num("2"),
                    rhs: num("3")
                })
            }
        );
    }

    #[test]
    fn power_is_right_associative() {
        assert_eq!(
            expr("2^3^4"),
            Expr::Binary {
                op: BinaryOp::Pow,
                lhs: num("2"),
                rhs: Box::new(Expr::Binary {
                    op: BinaryOp::Pow,
                    lhs: num("3"),
                    rhs: num("4")
                })
            }
        );
    }

    #[test]
    fn unary_minus_binds_weaker_than_power() {
        assert_eq!(
            expr("-2^2"),
            Expr::Negate(Box::new(Expr::Binary {
                op: BinaryOp::Pow,
                lhs: num("2"),
                rhs: num("2")
            }))
        );
    }

    #[test]
    fn subtraction_is_left_associative() {
        assert_eq!(
            expr("1-2-3"),
            Expr::Binary {
                op: BinaryOp::Sub,
                lhs: Box::new(Expr::Binary {
                    op: BinaryOp::Sub,
                    lhs: num("1"),
                    rhs: num("2")
                }),
                rhs: num("3")
            }
        );
    }

    #[test]
    fn factorial_binds_tighter_than_power() {
        assert_eq!(
            expr("2^3!"),
            Expr::Binary {
                op: BinaryOp::Pow,
                lhs: num("2"),
                rhs: Box::new(Expr::Factorial(num("3")))
            }
        );
    }

    #[test]
    fn implicit_multiplication() {
        let explicit = expr("2*(4+5)");
        assert_eq!(expr("2(4+5)"), explicit);
        assert_eq!(expr("(2+3)(4+5)"), expr("(2+3)*(4+5)"));
        assert_eq!(expr("2pi"), expr("2*pi"));
    }

    #[test]
    fn function_call_with_arguments() {
        assert_eq!(
            expr("max(1, 2, 3)"),
            Expr::Call {
                name: "max".into(),
                args: vec![*num("1"), *num("2"), *num("3")]
            }
        );
    }

    #[test]
    fn variable_followed_by_paren_is_multiplication() {
        assert_eq!(expr("x(3)"), expr("x*3"));
    }

    #[test]
    fn assignment() {
        let stmt = parse(&tokenize("x = 1+2").unwrap()).unwrap();
        assert!(matches!(stmt, Statement::Assignment(name, _) if name == "x"));
    }

    #[test]
    fn syntax_errors() {
        let err = |s: &str| parse(&tokenize(s).unwrap()).unwrap_err();
        assert_eq!(err("2 +"), CalcError::UnexpectedEnd);
        assert_eq!(err("(2+3"), CalcError::MissingClosingParen);
        assert!(matches!(err("2+3)"), CalcError::UnexpectedToken(..)));
        assert!(matches!(err("2 3"), CalcError::UnexpectedToken(..)));
        assert!(matches!(err("* 3"), CalcError::UnexpectedToken(..)));
        assert!(matches!(err("max(1,)"), CalcError::UnexpectedToken(..)));
    }

    #[test]
    fn too_deep_nesting_is_an_error_not_a_crash() {
        // Wie in `main` mit großem Stack: im Debug-Build sind Stackframes recht groß.
        std::thread::Builder::new()
            .stack_size(64 * 1024 * 1024)
            .spawn(|| {
                let input = format!("{}1{}", "(".repeat(5000), ")".repeat(5000));
                let err = parse(&tokenize(&input).unwrap()).unwrap_err();
                assert!(matches!(err, CalcError::TooDeeplyNested(_)));
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn very_long_chain_can_be_dropped() {
        // Links-tiefer Baum mit 200.000 Knoten: darf beim Aufräumen nicht abstürzen.
        let input = vec!["1"; 200_000].join("+");
        let _ = expr(&input);
    }
}
