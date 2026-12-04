# Abhängigkeiten

Prüfung der Abhängigkeiten nach NFA-11 der Spezifikation. Geprüft werden die in NFA-04 vorgeschlagenen Crates und, wo eine durchfällt, Alternativen.

Prüfdatum: **2026-12-04** (Q-22). Quellen: crates.io-API (Version, Lizenz, Downloads, Releases), GitHub-API (Stars, archiviert, letzter Push), RustSec Advisory Database.

## Kriterien (NFA-11, Stand der Prüfung)

| Kriterium | Grenze am Prüfdatum |
|---|---|
| Letzter Commit ≤ 6 Monate | ab 2026-06-04 |
| Letztes Release ≤ 12 Monate | ab 2025-12-04 |
| Mindestens 2 Releases in 24 Monaten | ab 2024-12-04 |
| Verbreitung | ≥ 100 Stars oder ≥ 100 000 Downloads |
| Sicherheit | keine offene RustSec-Advisory, auch nicht in transitiven Abhängigkeiten |
| MSRV | ≤ Rust-Version von Fedora 45: **1.100.0** |

Nicht automatisch geprüft: ob Issues/PRs bearbeitet werden, Qualität von Dokumentation, Tests und CI sowie der vollständige Baum der transitiven Abhängigkeiten. Diese Punkte prüft `cargo deny` in CI, sobald der Workspace existiert (M1).

## Ergebnis

Legende: ✓ erfüllt, ✗ nicht erfüllt, ⚠ erfüllt, aber knapp oder mit Vorbehalt.

| Crate | Zweck | Version | Lizenz | Stars | Downloads | Letztes Release | Releases 24 Mt. | Letzter Push | MSRV | Ergebnis |
|---|---|---|---|---|---|---|---|---|---|---|
| `clap` | CLI-Parsing | 4.6.10 | MIT OR Apache-2.0 | 16 990 | 1,42 Mrd. | 2026-11-24 | 50 | 2026-12-01 | 1.85 | ✓ |
| `clap_mangen` | Man-Page | 0.3.4 | MIT OR Apache-2.0 | 16 990 | 21,0 Mio. | 2026-11-16 | 14 | 2026-12-01 | 1.85 | ✓ |
| `rusb` | USB | 0.9.4 | MIT | 500 | 10,7 Mio. | 2024-04-27 | 0 | 2025-12-29 | – | ✗ Release, Releases, Commit |
| `nusb` | USB (Alternative) | 0.2.9 | Apache-2.0 OR MIT | 552 | 2,6 Mio. | 2026-10-24 | 14 | 2026-11-15 | 1.85 | ✓ |
| `bluer` | Bluetooth RFCOMM | 0.17.4 | BSD-2-Clause | 455 | 4,1 Mio. | 2025-06-06 | 1 | 2026-08-17 | 1.75 | ✗ Release, Releases |
| `shlex` | `lp`-Optionen zerlegen | 2.0.1 | MIT OR Apache-2.0 | 161 | 1,21 Mrd. | 2026-05-17 | 2 | 2026-06-12 | 1.46 | ⚠ Commit knapp (überschreitet die Grenze ab 2026-12-12) |
| `opener` | Vorschau öffnen | 0.9.0 | MIT OR Apache-2.0 | 75 | 47,7 Mio. | 2026-09-29 | 7 | 2026-11-01 | 1.77 | ✓ |
| `tempfile` | Temporäre Dateien | 3.27.0 | MIT OR Apache-2.0 | 1 479 | 1,08 Mrd. | 2026-03-11 | 15 | 2026-12-04 | 1.63 | ✓ |
| `image` | PNG lesen/schreiben | 0.25.10 | MIT OR Apache-2.0 | 5 929 | 278 Mio. | 2026-03-10 | 4 | 2026-11-11 | 1.88 | ✓ |
| `fontconfig` | Font finden (nur Linux) | 0.11.0 | MIT | 26 | 0,54 Mio. | 2026-06-17 | 5 | 2026-11-26 | 1.77 | ✓ (Verbreitung über Downloads) |
| `font-kit` | Font finden | 0.14.3 | MIT OR Apache-2.0 | 847 | 19,1 Mio. | 2025-05-26 | 1 | 2026-11-01 | 1.77 | ✗ Release, Releases |
| `fontdb` | Font finden | 0.24.0 | MIT | 182 | 53,2 Mio. | 2026-07-29 | 1 | 2026-07-29 | 1.71 | ✗ Releases; keine fontconfig-Muster |
| `ab_glyph` | Glyphen rendern | 0.2.32 | Apache-2.0 | 455 | 59,3 Mio. | 2025-09-28 | 3 | 2026-11-23 | – | ✗ Release; hängt von `ttf-parser` ab |
| `fontdue` | Glyphen rendern | 0.9.5 | MIT OR Apache-2.0 OR Zlib | 1 723 | 16,5 Mio. | 2026-10-19 | 3 | 2026-10-19 | – | ✗ hängt von `ttf-parser` ab |
| `swash` | Glyphen rendern (Alternative) | 0.2.10 | Apache-2.0 OR MIT | 887 | 22,3 Mio. | 2026-07-17 | 10 | 2026-11-13 | – | ✓ (nutzt `skrifa`, siehe unten) |
| `cosmic-text` | Text-Layout und Shaping | 0.19.0 | MIT OR Apache-2.0 | 2 200 | 14,3 Mio. | 2026-04-22 | 15 | 2026-10-27 | 1.89 | ⚠ erfüllt, aber viele transitive Abhängigkeiten |
| `comrak` | Markdown | 1.3.0 | BSD-2-Clause | 1 761 | 11,4 Mio. | 2026-12-03 | 37 | 2026-12-04 | 1.89 | ✓ |
| `toml` | Konfigurationsdatei | 1.2.3 | MIT OR Apache-2.0 | 1 094 | 1,24 Mrd. | 2026-11-25 | 38 | 2026-12-01 | 1.85 | ✓ |
| `serde` | Deserialisierung | 1.0.229 | MIT OR Apache-2.0 | 11 107 | 1,84 Mrd. | 2026-07-18 | 14 | 2026-11-24 | 1.56 | ✓ |
| `etcetera` | Konfigurationsverzeichnis | 0.11.0 | MIT OR Apache-2.0 | 155 | 156 Mio. | 2025-10-28 | 3 | 2026-11-14 | 1.87 | ✓ |
| `directories` | Konfigurationsverzeichnis | 6.0.0 | MIT OR Apache-2.0 | 836 | 87,4 Mio. | 2025-01-12 | 1 | 2025-01-12 | – | ✗ Repository archiviert |
| `thiserror` | Fehlertypen | 2.0.21 | MIT OR Apache-2.0 | 5 711 | 2,02 Mrd. | 2026-09-23 | 17 | 2026-11-23 | 1.77 | ✓ |
| `anyhow` | Fehler im Binary | 1.0.105 | MIT OR Apache-2.0 | 6 806 | 1,26 Mrd. | 2026-11-23 | 11 | 2026-11-23 | 1.68 | ✓ (RUSTSEC-2026-0190 ab 1.0.103 behoben) |
| `log` | Logging | 0.4.35 | MIT OR Apache-2.0 | 2 567 | 1,66 Mrd. | 2026-10-30 | 11 | 2026-11-30 | 1.71 | ✓ |
| `env_logger` | Logging-Ausgabe | 0.11.12 | MIT OR Apache-2.0 | 1 064 | 655 Mio. | 2026-11-20 | 7 | 2026-12-01 | 1.85 | ✓ |
| `tracing` | Logging (Alternative zu `log`) | 0.1.44 | MIT | 7 103 | 1,14 Mrd. | 2025-12-18 | 2 | 2026-11-12 | 1.65 | ⚠ Release knapp (überschreitet die Grenze ab 2026-12-18) |
| `vergen` | Version aus Git | 10.1.0 | MIT OR Apache-2.0 | 478 | 61,6 Mio. | 2026-11-25 | 17 | 2026-11-29 | 1.96 | ✓ |
| `assert_cmd` | CLI-Tests | 2.2.2 | MIT OR Apache-2.0 | 563 | 104 Mio. | 2026-05-11 | 8 | 2026-12-01 | 1.85 | ✓ |
| `predicates` | CLI-Tests | 3.1.4 | MIT OR Apache-2.0 | 213 | 271 Mio. | 2026-02-11 | 2 | 2026-12-01 | 1.74 | ✓ |
| `insta` | Snapshots | 1.49.0 | Apache-2.0 | 2 997 | 142 Mio. | 2026-10-03 | 21 | 2026-11-28 | 1.66 | ✓ |
| `proptest` | Property-Tests | 1.12.0 | MIT OR Apache-2.0 | 2 310 | 272 Mio. | 2026-10-10 | 7 | 2026-10-10 | 1.88 | ✓ |
| `serialport` | serieller Port (Kapitel 18) | 4.10.1 | MPL-2.0 | 764 | 22,6 Mio. | 2026-09-08 | 5 | 2026-11-23 | 1.59 | ✓ (erst ab Kapitel 18) |

Alle Lizenzen sind OSI-anerkannt und mit GPL-3.0 vereinbar. Alle Crates kommen von crates.io.

### Advisories

| Crate | Advisory | Stand |
|---|---|---|
| `ttf-parser` (transitiv über `ab_glyph`/`owned_ttf_parser` und `fontdue`) | RUSTSEC-2026-0192 "unmaintained" | offen, keine gepatchte Version |
| `anyhow` | RUSTSEC-2026-0190 (unsound) | behoben ab 1.0.103 |
| `rusb` | RUSTSEC-2020-0098 (unsound) | behoben ab 0.7.0 |
| `comrak` | RUSTSEC-2021-0026, RUSTSEC-2021-0063 | behoben in alten Versionen |
| `image` | RUSTSEC-2019-0014, RUSTSEC-2020-0073 | behoben in alten Versionen |
| `shlex` | RUSTSEC-2024-0006 | behoben ab 1.3.0 |
| `tracing` | RUSTSEC-2023-0078 | behoben ab 0.1.40 |
| `directories` | RUSTSEC-2020-0054 | zurückgezogen |

## Durchgefallene Crates und Entscheidungen (Q-46)

Die Entscheidungen werden per ADR festgehalten.

| Crate | Problem | Entscheidung |
|---|---|---|
| `rusb` | Seit 2024-04 kein Release, letzter Commit 2025-12 | **Entschieden**: Ersatz durch **`nusb`** (reines Rust ohne libusb, aktiv gepflegt). Im ADR prüfen: Kernel-Treiber lösen, Bulk-Transfers mit Timeout, Aufzählung nach VID/PID (FA-USB-01). |
| `bluer` | Letztes Release 2025-06, nur 1 Release in 24 Monaten; Commits und Issues laufen weiter | **Entschieden**: Ausnahme per ADR (offizielles Binding des BlueZ-Projekts, keine gleichwertige Alternative für RFCOMM ohne `unsafe` oder eigenen D-Bus-Code). Bei jedem Meilenstein neu prüfen. |
| `ab_glyph`, `fontdue` | Hängen vom als unmaintained gemeldeten `ttf-parser` ab | **Entschieden**: Ersatz durch **`swash`** (nutzt `skrifa` aus Google fontations). Rendern ohne Antialiasing über einen Schwellwert auf die Graustufen-Maske; im ADR mit einem Golden-Image prüfen. |
| `font-kit`, `fontdb` | Zu wenige Releases | **Entschieden**: Ersatz durch **`fontique`**, siehe unten |
| `directories` | Repository archiviert | **Entschieden**: **`etcetera`** |

## Font-Suche plattformunabhängig (Neubewertung 2026-12-04)

Ziel: dieselbe Syntax für `--font` auf Linux, Windows und macOS (Kapitel 18). Stile wie `:bold` parst das Programm selbst (FA-TXT-03); die Bibliothek muss nur Familien der Systemschriften auflisten und zu Familie, Gewicht und Lage den passenden Schnitt liefern.

| Crate | Plattformen | Version | Lizenz | Stars | Downloads | Letztes Release | Releases 24 Mt. | MSRV | NFA-11 | Bemerkung |
|---|---|---|---|---|---|---|---|---|---|---|
| **`fontique`** (linebender/parley) | Linux (fontconfig), Windows (DirectWrite), macOS (Core Text), Android | 0.14.0 | Apache-2.0 OR MIT | 854 | 8,5 Mio. | 2026-12-02 | 13 | 1.96 | ✓ | Nutzt die Font-Suche des Systems, also dieselben Fonts wie andere Programme. Abfrage nach Familie und Attributen (Gewicht, Lage, Breite) nach CSS-Regeln. Parser `read-fonts` aus Google fontations. Auf Linux fontconfig wahlweise per `dlopen`. |
| `fontdb` | Linux (liest fontconfig-Konfigurationsdateien selbst), Windows, macOS: feste Verzeichnisse | 0.24.0 | MIT | 182 | 53,2 Mio. | 2026-07-29 | 1 | 1.71 | ✗ Releases | Reines Rust. Abfrage nach Familie, Gewicht, Lage, Breite. Findet nur Fonts in bekannten Verzeichnissen, ohne Aliase und Regeln aus fontconfig. Nur mit ADR-Ausnahme. |
| `font-kit` | Linux (fontconfig), Windows, macOS | 0.14.3 | MIT OR Apache-2.0 | 847 | 19,1 Mio. | 2025-05-26 | 1 | 1.77 | ✗ Release, Releases | Viele C-Abhängigkeiten (FreeType, fontconfig). Verworfen. |
| `fontconfig` (yeslogic) | nur Linux/Unix | 0.11.0 | MIT | 26 | 0,54 Mio. | 2026-06-17 | 5 | 1.77 | ✓ | Nicht plattformunabhängig. Verworfen. |
| `font-enumeration` | Linux, Windows, macOS | 0.9.0 | MIT OR Apache-2.0 | – | 0,08 Mio. | 2024-07-26 | 0 | – | ✗ | Verworfen. |

**Entschieden: `fontique`** (Q-46). Es ist das einzige Crate, das die Kriterien erfüllt und auf allen drei Plattformen die Font-Suche des Systems nutzt.

Für das ADR:
- Familienvergleich ohne Leerzeichen und ohne Gross-/Kleinschreibung (FA-TXT-03) über die Liste der Familiennamen von `fontique` selbst umsetzen.
- Doppelte Version von `read-fonts`: `swash` 0.2.10 verlangt `skrifa` ≤ 0.44, `fontique` 0.14 verlangt `read-fonts` ^0.47. Damit sind zwei Versionen von `read-fonts` im Build (mehr Bauzeit und Binärgrösse, sonst kein Problem). **Entschieden**: Ausnahme in `deny.toml` (`bans.skip` für die ältere `read-fonts`-Version) mit Begründung, bis `swash` nachzieht. Bei jeder Prüfung nach NFA-11 kontrollieren, ob die Ausnahme noch nötig ist.
- MSRV 1.96 liegt unter der Rust-Version von Fedora 45 (1.100).

## Weitere Beobachtungen

Knapp erfüllt, bei der nächsten Prüfung beobachten:
- `shlex`: letzter Commit 2026-06-12; ohne neuen Commit ist die Grenze ab 2026-12-12 überschritten. Ersatz kaum nötig: die Funktion ist klein und stabil; sonst Ausnahme per ADR.
- `tracing`: letztes Release 2025-12-18; ohne neues Release ist die Grenze ab 2026-12-18 überschritten. Da NFA-03 `log` + `env_logger` vorsieht, wird `tracing` nicht gebraucht (keine zwei Crates für denselben Zweck, NFA-11).
- `cosmic-text`: erfüllt die Kriterien, bringt aber viele transitive Abhängigkeiten mit. Nur nötig, wenn Shaping (Ligaturen, Kerning über HarfBuzz-Regeln) gefordert wird; für Version 1 nicht vorgesehen.

## Erkennung in CI (`cargo deny`)

Getestet am 2026-12-04 mit `cargo-deny` 0.22.3 an einem Test-Projekt mit `ab_glyph` und `rusb`:

| Prüfung | `ttf-parser` (transitiv, unmaintained) | `rusb` (veraltet, ohne Advisory) |
|---|---|---|
| `cargo build` | keine Meldung | keine Meldung |
| `cargo deny check advisories` ohne `deny.toml` | nicht gemeldet ("advisories ok") | nicht gemeldet |
| mit `unmaintained = "all"` in `deny.toml` | **Fehler** RUSTSEC-2026-0192, Exit 1 | nicht gemeldet |

Folgerungen (in NFA-11 übernommen):
- `deny.toml` setzt `unmaintained = "all"`, `unsound = "all"` und `yanked = "deny"`.
- CI prüft bei jedem Push und täglich zeitgesteuert, weil neue Advisories ohne Codeänderung erscheinen.
- Crates ohne Advisory findet nur die regelmässige Prüfung nach NFA-11 (dieses Dokument).

## Verworfene Kandidaten

| Crate | Grund |
|---|---|
| `pulldown-cmark` | Kein `++` (Einfügung), siehe NFA-04 |
| `directories` | Archiviert |
| `font-kit` | Releases; C-Abhängigkeiten |
| `fontdb` | Releases; nur mit ADR-Ausnahme, `fontique` bevorzugt |
| `fontconfig` | Nicht plattformunabhängig |
| `font-enumeration` | Nicht gepflegt |
| `ab_glyph`, `fontdue` | Abhängigkeit `ttf-parser` unmaintained |
| `rusb` | Nicht mehr gepflegt |
