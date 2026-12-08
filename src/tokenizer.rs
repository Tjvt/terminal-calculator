//! Tokenizer (auch "Lexer" genannt).
//!
//! Aufgabe: Den Eingabetext in eine Liste kleiner, bedeutungstragender Stücke
//! (*Tokens*) zerlegen. Aus `2*(3+4)` wird:
//!
//! ```text
//! Number("2"), Star, LParen, Number("3"), Plus, Number("4"), RParen
//! ```
//!
//! Der Tokenizer weiß nichts über Rechenregeln – er erkennt nur Zeichenfolgen.
//! Zahlen bleiben als Text erhalten, weil ihre Genauigkeit erst bei der
//! Auswertung feststeht (siehe `number.rs`).

use crate::error::{CalcError, Result};

#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    Number(String),
    Ident(String),
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Caret,
    Bang,
    LParen,
    RParen,
    Comma,
    Assign,
}

impl Token {
    /// Lesbare Darstellung für Fehlermeldungen.
    pub fn describe(&self) -> String {
        match self {
            Token::Number(s) | Token::Ident(s) => format!("'{s}'"),
            Token::Plus => "'+'".into(),
            Token::Minus => "'-'".into(),
            Token::Star => "'*'".into(),
            Token::Slash => "'/'".into(),
            Token::Percent => "'%'".into(),
            Token::Caret => "'^'".into(),
            Token::Bang => "'!'".into(),
            Token::LParen => "'('".into(),
            Token::RParen => "')'".into(),
            Token::Comma => "','".into(),
            Token::Assign => "'='".into(),
        }
    }
}

/// Ein Token zusammen mit seiner Position in der Eingabe (für Fehlermeldungen).
#[derive(Debug, Clone, PartialEq)]
pub struct SpannedToken {
    pub token: Token,
    pub pos: usize,
}

/// Zerlegt `input` in Tokens.
pub fn tokenize(input: &str) -> Result<Vec<SpannedToken>> {
    // Wir arbeiten mit einem Vec<char>, damit wir per Index vor- und zurückschauen
    // können (Rust-Strings lassen sich nicht direkt per Index lesen).
    let chars: Vec<char> = input.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];
        let start = i;

        let token = match c {
            _ if c.is_whitespace() => {
                i += 1;
                continue;
            }
            '+' => Token::Plus,
            '-' | '−' => Token::Minus,
            '×' => Token::Star,
            '÷' => Token::Slash,
            '/' => Token::Slash,
            '%' => Token::Percent,
            '^' => Token::Caret,
            '!' => Token::Bang,
            '(' => Token::LParen,
            ')' => Token::RParen,
            ',' => Token::Comma,
            '=' => Token::Assign,
            '*' => {
                // `**` ist eine Schreibweise für die Potenz.
                if chars.get(i + 1) == Some(&'*') {
                    i += 1;
                    Token::Caret
                } else {
                    Token::Star
                }
            }
            _ if c.is_ascii_digit() || c == '.' => {
                let (text, next) = read_number(&chars, i)?;
                i = next - 1; // unten wird noch 1 addiert
                Token::Number(text)
            }
            _ if c.is_alphabetic() || c == '_' => {
                let mut end = i;
                while end < chars.len() && (chars[end].is_alphanumeric() || chars[end] == '_') {
                    end += 1;
                }
                i = end - 1;
                Token::Ident(chars[start..end].iter().collect())
            }
            _ => return Err(CalcError::InvalidCharacter(c, i)),
        };

        tokens.push(SpannedToken { token, pos: start });
        i += 1;
    }

    Ok(tokens)
}

/// Liest eine Zahl ab Position `start`: `123`, `1.5`, `.5`, `1.5e10`, `2E-3`.
/// Gibt den Text und die Position hinter der Zahl zurück.
fn read_number(chars: &[char], start: usize) -> Result<(String, usize)> {
    let mut i = start;
    let mut seen_dot = false;
    let mut seen_digit = false;

    while i < chars.len() {
        match chars[i] {
            d if d.is_ascii_digit() => seen_digit = true,
            '.' if !seen_dot => seen_dot = true,
            _ => break,
        }
        i += 1;
    }

    // Exponent nur, wenn nach `e` wirklich Ziffern folgen. So bleibt `2e` = 2 * e
    // (Eulersche Zahl) möglich, während `2e3` = 2000 ist.
    if seen_digit && matches!(chars.get(i), Some('e' | 'E')) {
        let mut j = i + 1;
        if matches!(chars.get(j), Some('+' | '-')) {
            j += 1;
        }
        if chars.get(j).is_some_and(|c| c.is_ascii_digit()) {
            while chars.get(j).is_some_and(|c| c.is_ascii_digit()) {
                j += 1;
            }
            i = j;
        }
    }

    let text: String = chars[start..i].iter().collect();
    // Ein einzelner Punkt oder `1.2.3` ist keine gültige Zahl.
    if !seen_digit || chars.get(i) == Some(&'.') {
        let bad: String = chars[start..(i + 1).min(chars.len())].iter().collect();
        return Err(CalcError::InvalidNumber(bad));
    }
    Ok((text, i))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(input: &str) -> Vec<Token> {
        tokenize(input)
            .unwrap()
            .into_iter()
            .map(|t| t.token)
            .collect()
    }

    #[test]
    fn simple_expression() {
        assert_eq!(
            kinds("2*(3+4)"),
            vec![
                Token::Number("2".into()),
                Token::Star,
                Token::LParen,
                Token::Number("3".into()),
                Token::Plus,
                Token::Number("4".into()),
                Token::RParen
            ]
        );
    }

    #[test]
    fn double_star_is_power() {
        assert_eq!(kinds("2**8")[1], Token::Caret);
        assert_eq!(kinds("2^8")[1], Token::Caret);
    }

    #[test]
    fn scientific_notation() {
        assert_eq!(kinds("1.5e10"), vec![Token::Number("1.5e10".into())]);
        assert_eq!(kinds("2E-3"), vec![Token::Number("2E-3".into())]);
        assert_eq!(kinds(".5"), vec![Token::Number(".5".into())]);
    }

    #[test]
    fn number_followed_by_e_constant() {
        assert_eq!(
            kinds("2e"),
            vec![Token::Number("2".into()), Token::Ident("e".into())]
        );
    }

    #[test]
    fn implicit_multiplication_tokens() {
        assert_eq!(
            kinds("2pi"),
            vec![Token::Number("2".into()), Token::Ident("pi".into())]
        );
    }

    #[test]
    fn invalid_numbers_and_characters() {
        assert!(matches!(
            tokenize("1.2.3"),
            Err(CalcError::InvalidNumber(_))
        ));
        assert!(matches!(tokenize("."), Err(CalcError::InvalidNumber(_))));
        assert!(matches!(
            tokenize("2 $ 3"),
            Err(CalcError::InvalidCharacter('$', 2))
        ));
    }

    #[test]
    fn unicode_identifiers() {
        assert_eq!(
            kinds("2π"),
            vec![Token::Number("2".into()), Token::Ident("π".into())]
        );
    }
}
