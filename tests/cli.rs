//! Integrationstests: starten das echte Programm, füttern es über stdin und
//! prüfen die Ausgabe. (Ohne Terminal liest rustyline einfach Zeile für Zeile.)

use std::io::Write;
use std::process::{Command, Stdio};

/// Startet den Rechner, sendet `input` und liefert die Ausgabe-Zeilen ohne Prompt.
fn run(input: &str) -> Vec<String> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_Calc"))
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
    let output = child.wait_with_output().unwrap();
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
