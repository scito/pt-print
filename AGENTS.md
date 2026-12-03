# AGENTS.md

Anweisungen für KI-Agenten in diesem Repository. Gepflegt nach NFA-08 der Spezifikation: Ändern sich Befehle, Struktur, Konventionen oder Regeln, wird diese Datei im selben Commit/PR angepasst.

## Projekt

`pt-print` druckt Labels auf Brother-P-Touch-Druckern über USB, Bluetooth (RFCOMM) oder `lp` (CUPS) bzw. schreibt sie als PNG. Es ist eine Neuimplementierung in Rust von `ptouch-print` (C) und `pt-p710bt-label-maker` (Python). Die Kommandozeile von `ptouch-print` bleibt erhalten.

**Stand:** Nur die Spezifikation existiert. Sie ist noch nicht gechallenged; mit der Umsetzung wird erst begonnen, wenn zum jeweiligen Meilenstein keine Frage mehr offen ist (NFA-09).

Priorität: Der **PT-P710BT** ist das einzige Testgerät. Funktionen werden zuerst für ihn umgesetzt und an ihm verifiziert.

## Dokumente

| Dokument | Inhalt |
|---|---|
| `docs/spezifikation.md` | Fachliche Quelle der Wahrheit: Anforderungen (`FA-…`, `NFA-…`), offene Fragen (Kapitel 16) |
| `docs/architektur.md` | Architektur nach arc42 (geplant, NFA-06) |
| `docs/adr/` | Architekturentscheidungen im MADR-Format (geplant) |
| `docs/code-style.md` | Geltende Regeln für Code, Tests, Git (geplant, NFA-10) |
| `docs/abhaengigkeiten.md` | Prüfung aller Abhängigkeiten (geplant, NFA-11) |
| `docs/erweiterungen.md` | Notizen des Projektinhabers zu gewünschten Änderungen |

Regeln stehen in diesen Dokumenten; hier werden sie nicht dupliziert. Bei Widerspruch gilt die Spezifikation.

## Sprache

- Projekt-Dokumente unter `docs/` und diese Datei: Deutsch (Schweiz, de-CH): «ss» statt «ß», Anführungszeichen «…».
- `README.md`, Code, Code-Kommentare, Commit-Messages, Hilfetexte und Programmmeldungen: Englisch. Es gibt keine Übersetzung.

## Workspace-Struktur (geplant, NFA-12)

Cargo-Workspace mit einem Crate pro Schicht; Abhängigkeiten nur von oben nach unten:

| Crate | Verantwortung |
|---|---|
| `pt-print` | CLI: Parsen (`clap`), Konfigurationsdatei lesen, Meldungen, Exit-Codes, Vorschau |
| `pt-print-gui` | GUI (später, Kapitel 17) |
| `pt-print-core` | Anwendungsfälle, `LabelRequest`, alle Validierungen, Zusammenführen der Konfiguration |
| `pt-print-render` | Text, Markdown, Bilder, Markierungen, Zusammensetzen zu 1-Bit-Bild |
| `pt-print-protocol` | Brother-Raster-Protokoll, Geräte- und Bandtabelle, Status |
| `pt-print-transport` | USB, Bluetooth, `MockTransport` (Feature `testing`) |

- Logik nie in der CLI. Bibliotheks-Crates geben nichts auf stdout/stderr aus, rufen kein `exit` auf und lesen weder Argumente noch Umgebungsvariablen.
- Render und Protokoll kennen sich nicht. `clap` nur in der CLI, `rusb`/`bluer` nur im Transport.
- Hardware nur über die Traits `Transport` und `DeviceDiscovery` (NFA-14).

## Befehle (geplant)

```sh
cargo build                                  # bauen
cargo test                                   # alle Tests ohne Hardware
cargo test -p pt-print-protocol <name>       # einzelner Test
cargo test -- --ignored                      # Hardware-Tests (nur nach Rückfrage, Drucker nötig)
cargo fmt --check                            # Formatierung
cargo clippy --all-targets -- -D warnings    # Lints
cargo llvm-cov                               # Coverage
cargo insta review                           # Snapshots prüfen und annehmen
cargo deny check                             # Lizenzen, Advisories, Quellen
```

## Konventionen

- Kein `unsafe`; kein `unwrap`/`expect`/`panic!` ausserhalb von Tests.
- Fehler als Typen mit `thiserror` in Bibliotheken, `anyhow` nur im Binary.
- Nutzermeldungen exakt wie in der Spezifikation (Text, stderr/stdout, Exit-Code).
- Testnamen oder Kommentare referenzieren die FA-ID; jede FA-ID braucht mindestens einen Test.
- Bibliothek vor Eigenbau. Neue Abhängigkeiten nur nach Prüfung gemäss NFA-11, mit Eintrag in `docs/abhaengigkeiten.md` und ADR.
- Protokolldetails (Befehlsbytes, Parameter, Grenzwerte, Statusfelder) nur aus der Brother-Referenz mit Abschnittsverweis (z. B. `Ref. 4 «ESC i z»`), nie aus dem Gedächtnis oder aus den Vorlagen (NFA-13). Das PDF liegt lokal unter `docs/` und wird nicht eingecheckt.

## Vorgehen bei Änderungen

1. Verhaltensänderung: zuerst Spezifikation anpassen, dann Tests, dann Code.
2. Architektur, README, Man-Page und diese Datei im selben Schritt nachziehen.
3. Offene Punkte als Frage `Q-nn` in Kapitel 16 der Spezifikation erfassen statt sie stillschweigend zu entscheiden.
4. Commits nach Conventional Commits, kleine PRs.

## Ohne Hardware testen

- PNG-Ausgabe mit `--force-tape-width <px> -w <datei>`.
- `MockTransport` mit Status-Fixtures aus `pt-print-protocol` (Feature `testing`).
- `CliRunner` für in-process CLI-Tests (NFA-14).
