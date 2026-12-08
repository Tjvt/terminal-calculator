//! Integrationstests: starten das echte Programm, füttern es über stdin und
//! prüfen die Ausgabe. (Ohne Terminal liest rustyline einfach Zeile für Zeile.)

use std::io::Write;
use std::process::{Command, Output, Stdio};

fn invoke(args: &[&str], input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_calc"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("Programm konnte nicht gestartet werden");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

/// Liefert die Ausgabezeilen des interaktiven Modus ohne Prompt.
fn run(input: &str) -> Vec<String> {
    let output = invoke(&[], input);
    assert!(
        output.status.success(),
        "Programm ist abgestürzt: {output:?}"
    );
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .skip(1) // Begrüßungszeile
        .filter(|line| *line != "> ") // Alleinstehender Prompt beim Beenden
        .map(|line| line.trim_start_matches("> ").to_string())
        .collect()
}

#[test]
fn examples_from_the_specification() {
    let input = "\
1 + 4 * 2059
(1 + 4) * 2059
2^2^3
sqrt(144) + 5!
2(4+5)^2
99999999999999999999 * 99999999999999999999
sin(pi / 2)
x = 25
x * 4
ans / 2
10 / 0
exit
";
    assert_eq!(
        run(input),
        [
            "= 8237",
            "= 10295",
            "= 256",
            "= 132",
            "= 162",
            "= 9999999999999999999800000000000000000001",
            "= 1",
            "= 25",
            "= 100",
            "= 50",
            "Fehler: Division durch null",
        ]
    );
}

#[test]
fn invalid_input_does_not_stop_the_loop() {
    let out = run("2 +\n)(\n$$$\nsqrt(-4)\nfoo(\n1 + 1\n");
    assert_eq!(out.last().map(String::as_str), Some("Auf Wiedersehen!"));
    assert!(out.iter().filter(|l| l.starts_with("Fehler:")).count() >= 5);
    assert!(out.contains(&"= 2".to_string()));
}

#[test]
fn ctrl_d_exits_cleanly() {
    // Ende der Eingabe (wie Strg+D) beendet das Programm mit Erfolgscode.
    let out = run("1+1\n");
    assert_eq!(out, ["= 2", "Auf Wiedersehen!"]);
}

#[test]
fn exit_command_stops_processing() {
    let out = run("1+1\nexit\n2+2\n");
    assert_eq!(out, ["= 2"]);
}

#[test]
fn history_help_and_angle_commands() {
    let out = run("1+1\n2*3\nhistory\ndeg\nsin(30)\nrad\nhelp\n");
    assert!(out.iter().any(|l| l.contains("1+1  →  2")));
    assert!(out.iter().any(|l| l.contains("2*3  →  6")));
    assert!(out.contains(&"Winkelmodus: Grad".to_string()));
    assert!(out.contains(&"= 0.5".to_string()));
    assert!(out.iter().any(|l| l.contains("sqrt(x)")));
}

#[test]
fn precision_command_changes_output() {
    let out = run("precision 5\npi\nprecision 30\npi\n");
    assert!(out.contains(&"= 3.1416".to_string()));
    assert!(out.contains(&"= 3.14159265358979323846264338328".to_string()));
}

#[test]
fn single_expression_outputs_only_the_number() {
    for (args, expected) in [
        (&["2^10"][..], &b"1024\n"[..]),
        (&["--", "-2^2"][..], &b"-4\n"[..]),
        (
            &["2^200"][..],
            &b"1606938044258990275541962092341162602522202993782792835301376\n"[..],
        ),
    ] {
        let output = invoke(args, "");
        assert_eq!(output.status.code(), Some(0));
        assert_eq!(output.stdout, expected);
        assert!(output.stderr.is_empty());
    }
}

#[test]
fn expression_errors_use_stderr() {
    for expression in ["10 / 0", "2 +", "", "exit", "history", "clear"] {
        let output = invoke(&[expression], "");
        assert_eq!(output.status.code(), Some(1), "{expression}");
        assert!(output.stdout.is_empty());
        assert!(output.stderr.starts_with(b"Fehler: "));
    }
}

#[test]
fn invalid_arguments_use_exit_code_two() {
    for args in [
        &["--unknown"][..],
        &["--"][..],
        &["2+2", "3+3"][..],
        &["--stdin", "2+2"][..],
    ] {
        let output = invoke(args, "");
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        assert!(
            output
                .stderr
                .windows(b"Aufruf: calc".len())
                .any(|part| part == b"Aufruf: calc")
        );
    }
}

#[test]
fn stdin_keeps_variables_and_ans_and_skips_blank_lines() {
    let output = invoke(&["--stdin"], "x = 5\n  \r\nx^2\r\nans + 1");
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(output.stdout, b"5\n25\n26\n");
    assert!(output.stderr.is_empty());
}

#[test]
fn stdin_stops_at_first_error_and_reports_its_line() {
    let output = invoke(&["--stdin"], "2+2\n\n1/0\n9+9\n");
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(output.stdout, b"4\n");
    assert_eq!(
        output.stderr,
        "Fehler: Zeile 3: Division durch null\n".as_bytes()
    );
}

#[test]
fn help_and_version_are_successful() {
    let help = invoke(&["--help"], "");
    assert_eq!(help.status.code(), Some(0));
    assert!(help.stdout.starts_with(b"Aufruf: calc"));
    assert!(String::from_utf8(help.stdout).unwrap().contains("--stdin"));
    assert!(help.stderr.is_empty());

    let version = invoke(&["--version"], "");
    assert_eq!(version.status.code(), Some(0));
    assert_eq!(
        version.stdout,
        concat!("calc ", env!("CARGO_PKG_VERSION"), "\n").as_bytes()
    );
    assert!(version.stderr.is_empty());
}
