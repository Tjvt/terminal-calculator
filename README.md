# Wissenschaftlicher Taschenrechner fürs Terminal

Ein interaktiver Rechner in Rust mit exakten großen Ganzzahlen und einstellbarer
Gleitkommagenauigkeit. Er versteht mathematische Ausdrücke wie `2pi` und
`2(4+5)^2` und merkt sich Variablen und Ergebnisse für die laufende Sitzung.

## Start

Mit einer aktuellen stabilen Rust-Toolchain im Projektverzeichnis ausführen.

```bash
cargo run --release --locked
```

```text
> 2(4+5)^2
= 162
> radius = 5
= 5
> pi * radius^2
= 78.539816339744830961566084581987572104929234984378
> round(ans, 2)
= 78.54
```

Mit `help` siehst du die verfügbaren Funktionen und Befehle. Mit `exit` oder
Strg+D beendest du den Rechner.

## In Skripten verwenden

Mit einer aktuellen stabilen Rust-Toolchain lässt sich `calc` direkt aus diesem
Repository installieren.

```bash
cargo install --locked --git https://github.com/Tjvt/terminal-calculator --bin calc
```

```bash
calc                          # Interaktive Sitzung
calc '2^10'                   # 1024
calc -- '-2^2'                # -4
printf '%s\n' 'x = 5' 'x^2' 'ans + 1' | calc --stdin
# 5
# 25
# 26
```

In Skripten steht auf der Standardausgabe pro erfolgreichem Ausdruck genau eine
Zahl. Fehlermeldungen gehen an die Standardfehlerausgabe. Die Skriptmodi rechnen
im Bogenmaß mit 50 signifikanten Stellen. Ausdrücke und Zuweisungen sind erlaubt.
Befehle wie `history` gehören zur interaktiven Sitzung.

`--stdin` überspringt Leerzeilen und verwendet für alle Berechnungen dieselbe
Sitzung. Beim ersten Fehler nennt der Rechner die Eingabezeile und bricht ab.
Bereits ausgegebene Ergebnisse bleiben erhalten.

| Exit-Code | Bedeutung |
|---|---|
| `0` | Erfolg |
| `1` | Fehler im Ausdruck, bei der Berechnung oder bei Ein-/Ausgabe |
| `2` | Ungültige Aufrufargumente |

`calc --help` zeigt die Aufrufsyntax an. `calc --version` gibt die Programmversion aus.

## Operatoren

| Operator | Bedeutung | Beispiel |
|---|---|---|
| `+` `-` `*` `/` | Grundrechenarten | `7 / 2` → `3.5` |
| `%` | Rest (Vorzeichen folgt dem Dividenden) | `-7 % 3` → `-1` |
| `^` oder `**` | Potenz, rechtsassoziativ | `2^2^3` → `256` |
| `!` | Fakultät (nur ganze Zahlen ≥ 0, bis 50000) | `5!` → `120` |
| `-x`, `+x` | Vorzeichen | `-2^2` → `-4`, `(-2)^2` → `4` |
| `( )` | Klammern (bis 1000 Ebenen) | `(1+2)*(3+4)` |
| `1.5e10` | Wissenschaftliche Notation | `1.5e10` → `15000000000` |

Implizite Multiplikation: `2pi`, `2(4+5)`, `(2+3)(4+5)`, `3x`, `2sqrt(16)`.

**Priorität** (hoch → niedrig): Klammern → Fakultät und Funktionen → Potenz →
Vorzeichen → `*` `/` `%` (und implizite Multiplikation) → `+` `-`.

Hinweis: `2e3` ist `2000` (Exponent), `2e` dagegen `2·e`. `2e-3` ist `0.002`;
für `2·e − 3` bitte `2*e-3` oder `2e - 3` schreiben.

## Funktionen

| Funktion | Beschreibung |
|---|---|
| `sqrt(x)` `cbrt(x)` `root(x, n)` | Quadrat-, Kubik-, n-te Wurzel (`cbrt`/ungerade `root` auch für negative Zahlen) |
| `abs(x)` | Absolutbetrag |
| `exp(x)` | e hoch x |
| `percent(x, p)` | p Prozent von x: `percent(200, 15)` → `30` |
| `sin` `cos` `tan` | Trigonometrie (Grad oder Bogenmaß, siehe `deg`/`rad`) |
| `asin` `acos` `atan` | Umkehrfunktionen (Ergebnis in Grad bzw. Bogenmaß) |
| `sinh` `cosh` `tanh` `asinh` `acosh` `atanh` | Hyperbelfunktionen |
| `log(x)` / `log(x, basis)` | Logarithmus; ohne Basis: **Basis 10** (wie auf Taschenrechnern) |
| `log2(x)` `log10(x)` `ln(x)` | Logarithmen zur Basis 2, 10, e |
| `round(x)` / `round(x, n)` | Kaufmännisch runden (0,5 von null weg), `n` Nachkommastellen (auch negativ) |
| `floor(x)` `ceil(x)` | Ab-/Aufrunden |
| `min(a, b, …)` `max(a, b, …)` | Kleinster/größter Wert, beliebig viele Argumente |

Konstanten: `pi` (π), `e`, `tau` (2π). Auch `π` und `τ` werden erkannt.

## Variablen und Befehle

| Eingabe | Wirkung |
|---|---|
| `x = 25` | Variable setzen (Namen beginnen mit einem Buchstaben oder `_`). `pi`, `e`, `tau`, `ans` und Funktionsnamen sind geschützt |
| `ans` | letztes Ergebnis (auch nach einer Zuweisung) |
| `vars` / `clearvars` | Variablen anzeigen / löschen |
| `history` | bisherige Berechnungen dieser Sitzung |
| `help` | alle Funktionen und Befehle |
| `clear` | Terminal leeren |
| `deg` / `rad` (oder `mode deg`, `mode rad`) | Winkelmodus Grad / Bogenmaß (Standard: Bogenmaß) |
| `precision` / `precision 30` | Genauigkeit anzeigen / auf 30 signifikante Stellen setzen (1–5000, Standard 50) |
| `exit` / `quit` | beenden |

* **Strg+C** verwirft die aktuelle Eingabe, das Programm läuft weiter.
* **Strg+D** beendet das Programm sauber.
* **Tab** vervollständigt Funktionen, Konstanten, Variablen und Befehle.
* **Pfeil hoch/runter** blättert durch frühere Eingaben (rustyline).

## Zahlen, Genauigkeit und Grenzen

Ganzzahlige Ergebnisse bleiben bei den Grundrechenarten exakt, sofern die Division
aufgeht. Der Rechner verwendet außerdem exakte Ganzzahlen für Fakultäten und
für ganzzahlige Potenzen innerhalb seiner Größengrenze. Nicht ganzzahlige Ergebnisse
werden mit binärer Gleitkommaarithmetik berechnet. `precision` steuert die Ausgabe
in signifikanten Stellen und die Arbeitsgenauigkeit nachfolgender Berechnungen.

- Irrationale Ergebnisse sind Näherungen. Bei der Differenz fast gleicher Werte
  können Rundungsreste sichtbar werden.
- Der Rechner arbeitet mit reellen Zahlen. Eingaben wie `sqrt(-1)` oder `ln(-1)`
  lösen einen Fehler aus.
- Ganzzahlige Potenzen mit einem geschätzten Ergebnis von mehr als einer Million
  Bit werden angenähert. Fakultäten sind bis `50000!` möglich. Ausdrücke können
  bis zu 1000 Ebenen tief verschachtelt sein.

## Entwicklung

`src/tokenizer.rs`, `src/parser.rs` und `src/evaluator.rs` verarbeiten die
Ausdrücke. `src/number.rs` enthält die Zahlenarithmetik und Ausgabeformatierung.
Die mathematischen Funktionen stehen in `src/functions.rs`. Die Tests unter
`tests/cli.rs` starten das Programm und prüfen die Terminalausgabe.

```bash
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```
