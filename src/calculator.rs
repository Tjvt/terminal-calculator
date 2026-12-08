//! Der Taschenrechner als Ganzes: verbindet Tokenizer, Parser und Evaluator
//! mit Befehlen und Sitzungszustand.
//!
//! Ablauf einer Eingabe:
//! ```text
//! Text --tokenize--> Tokens --parse--> AST --eval--> Value --format--> Text
//! ```

use crate::commands::{self, Command};
use crate::error::Result;
use crate::evaluator::Evaluator;
use crate::number::{AngleMode, Context, Value};
use crate::parser::{self, Statement};
use crate::session::Session;
use crate::tokenizer;

/// Was `main` nach einer Eingabe tun soll.
#[derive(Debug, PartialEq)]
pub enum Outcome {
    /// Text ausgeben.
    Output(String),
    /// Nichts tun (leere Eingabe).
    Nothing,
    /// Terminal leeren.
    Clear,
    /// Programm beenden.
    Exit,
}

pub struct Calculator {
    pub ctx: Context,
    pub session: Session,
}

impl Calculator {
    pub fn new() -> Self {
        Calculator {
            ctx: Context::new(),
            session: Session::new(),
        }
    }

    /// Verarbeitet eine Eingabezeile (Befehl, Zuweisung oder Ausdruck).
    pub fn process(&mut self, line: &str) -> Result<Outcome> {
        let line = line.trim();
        if line.is_empty() {
            return Ok(Outcome::Nothing);
        }
        if let Some(command) = commands::parse(line)? {
            return self.run_command(command);
        }

        let value = self.evaluate(line)?;
        let text = self.ctx.format(&value);
        self.session.push_history(line, &text);
        Ok(Outcome::Output(format!("= {text}")))
    }

    /// Wertet einen Ausdruck oder eine Zuweisung aus und merkt sich das Ergebnis als `ans`.
    pub fn evaluate(&mut self, input: &str) -> Result<Value> {
        let tokens = tokenizer::tokenize(input)?;
        let statement = parser::parse(&tokens)?;

        let value = match statement {
            Statement::Expression(expr) => {
                Evaluator::new(&mut self.ctx, &self.session).eval(&expr)?
            }
            Statement::Assignment(name, expr) => {
                let value = Evaluator::new(&mut self.ctx, &self.session).eval(&expr)?;
                self.session.set(&name, value.clone())?;
                value
            }
        };
        self.session.set_ans(value.clone());
        Ok(value)
    }

    fn run_command(&mut self, command: Command) -> Result<Outcome> {
        Ok(match command {
            Command::Exit => Outcome::Exit,
            Command::Clear => Outcome::Clear,
            Command::Help => Outcome::Output(commands::help_text()),
            Command::History => Outcome::Output(self.history_text()),
            Command::Vars => Outcome::Output(self.vars_text()),
            Command::ClearVars => {
                self.session.clear_variables();
                Outcome::Output("Alle Variablen gelöscht".into())
            }
            Command::SetAngle(mode) => {
                self.ctx.angle = mode;
                Outcome::Output(match mode {
                    AngleMode::Degrees => "Winkelmodus: Grad".into(),
                    AngleMode::Radians => "Winkelmodus: Bogenmaß (Radiant)".into(),
                })
            }
            Command::Precision(None) => Outcome::Output(format!(
                "Genauigkeit: {} signifikante Stellen",
                self.ctx.digits()
            )),
            Command::Precision(Some(n)) => {
                self.ctx.set_digits(n)?;
                Outcome::Output(format!("Genauigkeit: {n} signifikante Stellen"))
            }
        })
    }

    fn history_text(&self) -> String {
        let entries = self.session.history();
        if entries.is_empty() {
            return "Noch keine Berechnungen".into();
        }
        entries
            .iter()
            .enumerate()
            .map(|(i, e)| format!("{:>3}  {}  →  {}", i + 1, e.input, e.result))
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn vars_text(&mut self) -> String {
        let vars: Vec<(String, Value)> = self
            .session
            .variables()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        if vars.is_empty() {
            return "Keine Variablen definiert".into();
        }
        vars.iter()
            .map(|(name, value)| format!("{name} = {}", self.ctx.format(value)))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

impl Default for Calculator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::CalcError;

    /// Wertet eine Eingabe mit einem frischen Rechner aus und liefert den formatierten Text.
    fn calc(input: &str) -> String {
        Calculator::new().process(input).map_or_else(
            |e| format!("Fehler: {e}"),
            |o| match o {
                Outcome::Output(s) => s.trim_start_matches("= ").to_string(),
                other => format!("{other:?}"),
            },
        )
    }

    fn calc_in_deg(input: &str) -> String {
        let mut c = Calculator::new();
        c.process("deg").unwrap();
        match c.process(input) {
            Ok(Outcome::Output(s)) => s.trim_start_matches("= ").to_string(),
            Ok(other) => format!("{other:?}"),
            Err(e) => format!("Fehler: {e}"),
        }
    }

    fn assert_all(cases: &[(&str, &str)]) {
        for (input, expected) in cases {
            assert_eq!(calc(input), *expected, "Eingabe: {input}");
        }
    }

    #[test]
    fn basic_arithmetic() {
        assert_all(&[
            ("1 + 2", "3"),
            ("5 - 8", "-3"),
            ("6 * 7", "42"),
            ("7 / 2", "3.5"),
            ("8 / 2", "4"),
            ("10 % 3", "1"),
            ("-7 % 3", "-1"),
            ("5.5 % 2", "1.5"),
            ("1 + 4 * 2059", "8237"),
            ("(1 + 4) * 2059", "10295"),
        ]);
    }

    #[test]
    fn operator_precedence() {
        assert_all(&[
            ("2 + 3 * 4", "14"),
            ("2 * 3 + 4", "10"),
            ("10 - 2 - 3", "5"),
            ("100 / 10 / 5", "2"),
            ("2^2^3", "256"),
            ("-2^2", "-4"),
            ("(-2)^2", "4"),
            ("2^-2", "0.25"),
            ("-2^-2", "-0.25"),
            ("2^3!", "64"),
            ("-3!", "-6"),
            ("2 * 3^2", "18"),
            ("--5", "5"),
            ("+5", "5"),
            ("2 * -3", "-6"),
            ("2 - -3", "5"),
            ("2**3**2", "512"),
        ]);
    }

    #[test]
    fn nested_parentheses() {
        assert_all(&[
            ("((((1+2))))", "3"),
            ("(1+(2*(3+(4*(5+6)))))", "95"),
            ("((2+3)*(4+5))^2", "2025"),
            ("sqrt(abs(-(3-12)))*2", "6"),
            ("max(min(5, 3+4), (2*3))", "6"),
        ]);
    }

    #[test]
    fn implicit_multiplication() {
        assert_all(&[
            ("2(4+5)", "18"),
            ("(2+3)(4+5)", "45"),
            ("2(4+5)^2", "162"),
            ("2sqrt(16)", "8"),
            ("3(2)(1)", "6"),
        ]);
        let mut c = Calculator::new();
        c.process("x = 5").unwrap();
        assert_eq!(c.process("2x").unwrap(), Outcome::Output("= 10".into()));
        assert_eq!(c.process("x(2+1)").unwrap(), Outcome::Output("= 15".into()));
        assert_eq!(c.process("(x)(x)").unwrap(), Outcome::Output("= 25".into()));
        assert_eq!(c.process("2x^2").unwrap(), Outcome::Output("= 50".into()));
    }

    #[test]
    fn powers_roots_factorial() {
        assert_all(&[
            ("2^8", "256"),
            ("2**8", "256"),
            ("sqrt(25)", "5"),
            ("sqrt(144) + 5!", "132"),
            ("cbrt(27)", "3"),
            ("cbrt(-8)", "-2"),
            ("root(16, 4)", "2"),
            ("root(-27, 3)", "-3"),
            ("0!", "1"),
            ("5!", "120"),
            ("abs(-42)", "42"),
            ("abs(3.5)", "3.5"),
            ("8^(1/3)", "2"),
            ("4^0.5", "2"),
            ("percent(200, 15)", "30"),
            ("percent(50, 0.5)", "0.25"),
            ("0^0", "1"),
        ]);
        assert_eq!(calc("2^0.5"), calc("sqrt(2)"));
        assert!(calc("sqrt(2)").starts_with("1.41421356237309504880168872420969807856967"));
    }

    #[test]
    fn scientific_notation() {
        assert_all(&[
            ("1.5e10", "15000000000"),
            ("1e3", "1000"),
            ("2E2", "200"),
            ("1e-3", "0.001"),
            ("2.5e-3 * 2", "0.005"),
            ("1e-10 * 3", "3e-10"),
            ("1e30 + 1", "1000000000000000000000000000001"),
        ]);
    }

    #[test]
    fn constants() {
        assert!(calc("pi").starts_with("3.14159265358979323846264338327950288"));
        assert!(calc("e").starts_with("2.71828182845904523536028747135266249"));
        assert!(calc("tau").starts_with("6.28318530717958647692528676655900576"));
        assert_eq!(calc("tau / pi"), "2");
        assert!(calc("2pi").starts_with("6.28318530717958647692"));
        assert_eq!(calc("ln(e)"), "1");
    }

    #[test]
    fn trigonometry_radians() {
        assert_all(&[
            ("sin(pi / 2)", "1"),
            ("sin(0)", "0"),
            ("sin(pi)", "0"),
            ("cos(0)", "1"),
            ("cos(pi)", "-1"),
            ("cos(pi / 2)", "0"),
            ("tan(pi / 4)", "1"),
            ("asin(1) * 2 / pi", "1"),
            ("acos(1)", "0"),
            ("atan(1) * 4 / pi", "1"),
            ("tanh(0)", "0"),
            ("cosh(0)", "1"),
            ("sinh(0)", "0"),
        ]);
        assert_eq!(calc("sin(1)^2 + cos(1)^2"), "1");
        assert!(calc("sin(1)").starts_with("0.8414709848078965066525023216302989996"));
    }

    #[test]
    fn trigonometry_degrees() {
        for (input, expected) in [
            ("sin(30)", "0.5"),
            ("sin(90)", "1"),
            ("sin(180)", "0"),
            ("cos(60)", "0.5"),
            ("cos(90)", "0"),
            ("tan(45)", "1"),
            ("asin(0.5)", "30"),
            ("acos(0)", "90"),
            ("atan(1)", "45"),
            ("sin(-30)", "-0.5"),
        ] {
            assert_eq!(calc_in_deg(input), expected, "Eingabe: {input}");
        }
        assert!(calc_in_deg("tan(90)").starts_with("Fehler"));
        assert!(calc_in_deg("tan(270)").starts_with("Fehler"));
    }

    #[test]
    fn angle_mode_switching() {
        let mut c = Calculator::new();
        c.process("deg").unwrap();
        assert_eq!(c.process("sin(90)").unwrap(), Outcome::Output("= 1".into()));
        c.process("mode rad").unwrap();
        assert_ne!(c.process("sin(90)").unwrap(), Outcome::Output("= 1".into()));
    }

    #[test]
    fn invalid_trigonometry() {
        assert!(calc("asin(2)").starts_with("Fehler"));
        assert!(calc("acos(-2)").starts_with("Fehler"));
        assert!(calc("tan(pi/2)").starts_with("Fehler"));
    }

    #[test]
    fn logarithms() {
        assert_all(&[
            ("log(1000)", "3"),
            ("log10(100)", "2"),
            ("log2(8)", "3"),
            ("log2(1024)", "10"),
            ("log(8, 2)", "3"),
            ("ln(1)", "0"),
            ("exp(0)", "1"),
            ("ln(exp(5))", "5"),
        ]);
        assert!(calc("ln(2)").starts_with("0.69314718055994530941723212145817656807"));
        for bad in [
            "ln(0)",
            "ln(-1)",
            "log(0)",
            "log2(-4)",
            "log10(0)",
            "log(5, 1)",
            "log(5, -2)",
        ] {
            assert!(calc(bad).starts_with("Fehler"), "{bad}");
        }
    }

    #[test]
    fn rounding_and_minmax() {
        assert_all(&[
            ("round(2.5)", "3"),
            ("round(-2.5)", "-3"),
            ("round(2.4)", "2"),
            ("round(3.14159, 2)", "3.14"),
            ("round(1234, -2)", "1200"),
            ("round(5)", "5"),
            ("floor(2.9)", "2"),
            ("floor(-2.1)", "-3"),
            ("floor(5)", "5"),
            ("ceil(2.1)", "3"),
            ("ceil(-2.9)", "-2"),
            ("floor(sqrt(2)^2)", "2"),
            ("min(3, 1, 2)", "1"),
            ("max(3, 1, 2)", "3"),
            ("max(5)", "5"),
            ("min(-1.5, 2)", "-1.5"),
            ("max(0.1, 0.2, 0.15)", "0.2"),
        ]);
    }

    #[test]
    fn big_integers_are_exact() {
        assert_all(&[
            (
                "99999999999999999999 * 99999999999999999999",
                "9999999999999999999800000000000000000001",
            ),
            ("2^100", "1267650600228229401496703205376"),
            (
                "2^200 + 1",
                "1606938044258990275541962092341162602522202993782792835301377",
            ),
            ("30!", "265252859812191058636308480000000"),
            (
                "123456789012345678901234567890 + 1",
                "123456789012345678901234567891",
            ),
            ("10^30 / 10^28", "100"),
            ("(10^40 + 1) % 7", "5"),
        ]);
        assert_eq!(calc("1000!").len(), 2568); // 1000! hat 2568 Stellen
    }

    #[test]
    fn decimals_and_precision() {
        assert_all(&[
            ("0.1 + 0.2", "0.3"),
            ("0.1 * 3", "0.3"),
            ("1 / 3 * 3", "1"),
            ("1.5 + 2.25", "3.75"),
            ("-0.5 * 4", "-2"),
            ("0.000001", "0.000001"),
            ("1 / 8", "0.125"),
            ("sqrt(2)^2", "2"),
        ]);
        assert_eq!(calc("1/3"), format!("0.{}", "3".repeat(50)));
    }

    #[test]
    fn configurable_precision() {
        let mut c = Calculator::new();
        c.process("precision 10").unwrap();
        assert_eq!(
            c.process("pi").unwrap(),
            Outcome::Output("= 3.141592654".into())
        );
        assert_eq!(
            c.process("1/3").unwrap(),
            Outcome::Output("= 0.3333333333".into())
        );
        c.process("precision 100").unwrap();
        let Outcome::Output(out) = c.process("pi").unwrap() else {
            panic!()
        };
        assert!(out.starts_with("= 3.14159265358979323846264338327950288419716939937510582097494459230781640628620899862803482534211706"));
        assert_eq!(out.len(), 2 + 101);
        assert!(c.process("precision 0").is_err());
        assert!(c.process("precision 100000").is_err());
        assert!(c.process("precision abc").is_err());
        assert_eq!(c.ctx.digits(), 100);
    }

    #[test]
    fn variables_and_ans() {
        let mut c = Calculator::new();
        assert_eq!(c.process("x = 25").unwrap(), Outcome::Output("= 25".into()));
        assert_eq!(c.process("x * 4").unwrap(), Outcome::Output("= 100".into()));
        assert_eq!(
            c.process("ans / 2").unwrap(),
            Outcome::Output("= 50".into())
        );
        assert_eq!(
            c.process("y = x + ans").unwrap(),
            Outcome::Output("= 75".into())
        );
        assert_eq!(
            c.process("x = x + 1").unwrap(),
            Outcome::Output("= 26".into())
        );
        assert_eq!(
            c.process("my_var2 = 2").unwrap(),
            Outcome::Output("= 2".into())
        );
        assert_eq!(
            c.process("y * my_var2").unwrap(),
            Outcome::Output("= 150".into())
        );
        assert_eq!(
            c.process("z = 1/3").unwrap(),
            Outcome::Output(format!("= 0.{}", "3".repeat(50)))
        );
        assert_eq!(c.process("z * 3").unwrap(), Outcome::Output("= 1".into()));
    }

    #[test]
    fn variables_errors() {
        let mut c = Calculator::new();
        assert!(c.process("ans").is_err()); // noch kein Ergebnis
        assert!(c.process("unknown + 1").is_err());
        for reserved in ["pi = 3", "e = 1", "sin = 2", "ans = 5", "tau = 1"] {
            assert!(
                matches!(c.process(reserved), Err(CalcError::ReservedName(_))),
                "{reserved}"
            );
        }
        // Fehlgeschlagene Berechnungen verändern ans nicht.
        c.process("7").unwrap();
        assert!(c.process("1/0").is_err());
        assert_eq!(c.process("ans").unwrap(), Outcome::Output("= 7".into()));
        assert!(c.process("x = ").is_err());
        assert!(c.process("x").is_err());
    }

    #[test]
    fn math_errors_are_reported() {
        assert_eq!(calc("10 / 0"), "Fehler: Division durch null");
        assert_eq!(calc("10 % 0"), "Fehler: Modulo durch null");
        assert_eq!(calc("1 / (2 - 2)"), "Fehler: Division durch null");
        assert_eq!(calc("1 / 0.0"), "Fehler: Division durch null");
        assert_eq!(calc("0^-1"), "Fehler: Division durch null");
        for bad in [
            "sqrt(-1)",
            "(-8)^0.5",
            "(-1)!",
            "2.5!",
            "root(16, 0)",
            "root(-16, 2)",
            "root(16, 2.5)",
            "round(1.5, 1.5)",
            "10^(10^10)",
            "1e999999999999",
        ] {
            assert!(calc(bad).starts_with("Fehler"), "{bad} -> {}", calc(bad));
        }
    }

    #[test]
    fn syntax_errors_do_not_crash() {
        for bad in [
            "2 +",
            "+",
            "*",
            "()",
            "(",
            ")",
            "2 3",
            "2 + * 3",
            "sin(",
            "sin()",
            "sin(1,2)",
            "max()",
            "max(1,)",
            "1..2",
            "1.2.3",
            "2 $ 3",
            "@",
            "x =",
            "= 5",
            "2 = 3",
            "abc(",
            ",",
            "log(1,2,3)",
            "sqrt()",
            "root(1)",
            "pi(",
            "((())",
            "3 4 5",
        ] {
            let result = Calculator::new().process(bad);
            assert!(
                result.is_err(),
                "'{bad}' sollte ein Fehler sein, war {result:?}"
            );
        }
    }

    #[test]
    fn wrong_argument_count_message() {
        assert_eq!(
            calc("sin(1, 2)"),
            "Fehler: sin() erwartet 1 Argument(e), erhalten: 2"
        );
        assert_eq!(
            calc("root(1)"),
            "Fehler: root() erwartet 2 Argument(e), erhalten: 1"
        );
    }

    #[test]
    fn commands() {
        let mut c = Calculator::new();
        assert_eq!(c.process("exit").unwrap(), Outcome::Exit);
        assert_eq!(c.process("quit").unwrap(), Outcome::Exit);
        assert_eq!(c.process("clear").unwrap(), Outcome::Clear);
        assert_eq!(c.process("   ").unwrap(), Outcome::Nothing);
        let Outcome::Output(help) = c.process("help").unwrap() else {
            panic!()
        };
        for word in ["sqrt", "sin", "percent", "tau", "history", "precision"] {
            assert!(help.contains(word), "help fehlt: {word}");
        }
    }

    #[test]
    fn history_and_vars_commands() {
        let mut c = Calculator::new();
        assert_eq!(
            c.process("history").unwrap(),
            Outcome::Output("Noch keine Berechnungen".into())
        );
        c.process("1 + 1").unwrap();
        c.process("x = 5").unwrap();
        assert!(c.process("1 / 0").is_err());
        let Outcome::Output(history) = c.process("history").unwrap() else {
            panic!()
        };
        assert!(history.contains("1 + 1  →  2"));
        assert!(history.contains("x = 5  →  5"));
        assert_eq!(history.lines().count(), 2); // Fehler und Befehle landen nicht im Verlauf
        assert_eq!(c.process("vars").unwrap(), Outcome::Output("x = 5".into()));
        c.process("clearvars").unwrap();
        assert!(c.process("x").is_err());
    }

    #[test]
    fn variable_named_like_command_prefix_is_still_usable() {
        let mut c = Calculator::new();
        assert_eq!(
            c.process("mode = 4").unwrap(),
            Outcome::Output("= 4".into())
        );
        assert_eq!(
            c.process("mode * 2").unwrap(),
            Outcome::Output("= 8".into())
        );
    }

    #[test]
    fn whitespace_is_ignored() {
        assert_eq!(calc("  1+   2 *3  "), "7");
        assert_eq!(calc("\t2\t*\t3"), "6");
    }

    /// Führt `f` in einem Thread mit großem Stack aus (wie in `main`).
    fn with_big_stack<F: FnOnce() + Send + 'static>(f: F) {
        std::thread::Builder::new()
            .stack_size(256 * 1024 * 1024)
            .spawn(f)
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn huge_number_of_operands() {
        with_big_stack(|| {
            let sum = vec!["1"; 300_000].join("+");
            assert_eq!(calc(&sum), "300000");
            let alternating = (0..100_000)
                .map(|i| if i % 2 == 0 { "3" } else { "-2" })
                .collect::<Vec<_>>()
                .join("+");
            assert_eq!(calc(&alternating), "50000");
            let product = vec!["1"; 200_000].join("*");
            assert_eq!(calc(&product), "1");
        });
    }

    #[test]
    fn deeply_nested_expressions() {
        with_big_stack(|| {
            let ok = format!("{}7{}", "(".repeat(900), ")".repeat(900));
            assert_eq!(calc(&ok), "7");
            let too_deep = format!("{}7{}", "(".repeat(100_000), ")".repeat(100_000));
            assert!(calc(&too_deep).contains("zu tief verschachtelt"));
            let unary = format!("{}1", "-".repeat(100_000));
            assert!(calc(&unary).contains("zu tief verschachtelt"));
            let powers = vec!["1"; 100_000].join("^");
            assert!(calc(&powers).contains("zu tief verschachtelt"));
            let calls = format!("{}1{}", "abs(".repeat(100_000), ")".repeat(100_000));
            assert!(calc(&calls).contains("zu tief verschachtelt"));
            let bangs = format!("1{}", "!".repeat(100_000));
            assert!(calc(&bangs).contains("zu tief verschachtelt"));
        });
    }

    #[test]
    fn enormous_results_do_not_hang_or_crash() {
        with_big_stack(|| {
            assert!(calc("2^1000000").starts_with("9.9006562292958982506979236163019"));
            assert_eq!(calc("10^100000000"), "1e100000000");
            assert!(calc("10^1000000000").starts_with("Fehler"));
            assert!(calc("100000!").starts_with("Fehler"));
        });
    }
}
