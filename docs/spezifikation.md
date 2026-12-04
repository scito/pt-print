# Spezifikation pt-print

Stand: 2026-12-04.
Status: **Version 1 umgesetzt** (M1–M6, 2026-12-04). Geplant sind M7 (CLI unter Windows und macOS) und M8 (Erweiterungen in den Teilschritten M8.1–M8.5, NFA-09). Die Fragen zu M7 und M8 sind beantwortet; offen sind nur die Fragen zu späteren Versionen (Kapitel 5, 17, 19 und der Teil von Q-43 zu Kapitel 5).
Sprache: Nur diese Spezifikation ist in Deutsch (Schweiz, de-CH) geschrieben: "ss" statt Eszett, Anführungszeichen "…". Alle anderen Dokumente (unter `docs/` inkl. ADRs, `README.md`, `AGENTS.md`, `CLAUDE.md`, `CHANGELOG.md`, Man-Page) sowie Code, Code-Kommentare und Commit-Messages sind englisch, sowohl Inhalt als auch Datei- und Verzeichnisnamen (Q-47).

Quellen:
- `ptouch-print` (C, Branch `halfmark_1`): Kommandozeile, Rendering, Druckerprotokoll.
- `pt-p710bt-label-maker` (Python, `pt-label-maker`, `pt-barcode-label`): Bluetooth, `lp`, Layout-Modi (Flag, Rotate, Wrap), Vorschau, Barcodes.
- **Brother "Software Developer's Manual – Raster Command Reference PT-E550W/P750W/P710BT", Version 1.02** (im Folgenden "Brother-Referenz"): normative Quelle für das Druckerprotokoll der abgedeckten Modelle (NFA-13, Anhang F).
- Weitere Brother Raster Command References (abgerufen 2026-12-05, Übersicht und Analyse in `docs/brother-references.md`): PT-H500/P700/E500 Version 1.11, PT-P900/P900W/P950NW/P910BT Version 1.02, PT-E310BT/E510/E560BT Version 1.00. Sie sind nicht normativ: Ihre Modelle bleiben beim Protokoll nach Geräteflags (FA-PRN-02), die Referenzen dienen nur als Dokumentation (Q-100).

Zweck: Grundlage für eine Neuimplementierung in Rust. Das Programm heisst **`pt-print`**. Die Kommandozeile von `ptouch-print` bleibt erhalten und wird um die Funktionen des Label Makers, Positionsargumente für Text (FA-CLI-01) und eine Konfigurationsdatei (FA-CFG) ergänzt.

Versionen:
- **Version 1** (initiale Version, M1–M6): alle Anforderungen ausser Kapitel 5, 15, 17, 18 und 19 und ausser den mit M8.x gekennzeichneten. Plattform: Linux.
- **M7**: CLI auch unter Windows und macOS (Kapitel 18 ohne GUI).
- **M8**: Erweiterungen in einzeln umgesetzten Teilschritten: M8.1 automatische Suche des Bluetooth-Kanals (FA-BT-03), M8.2 vereinfachtes Markdown (FA-MD-08), M8.3 `--quiet` (FA-CLI-12), M8.4 QR-Codes (FA-QR-01), M8.5 Bilder als Positionsargumente (FA-CLI-01).
- **Später**: Layout-Modi für Textblöcke (Kapitel 5), Barcodes (FA-BC-01), grafische Oberfläche auf allen Plattformen (Kapitel 17), weitere Erweiterungen (Kapitel 19).

Priorität Drucker: Der **PT-P710BT** hat Vorrang. Er ist das einzige verfügbare Testgerät; jede Funktion wird zuerst für ihn umgesetzt und an ihm verifiziert (USB und Bluetooth). Andere Modelle werden nach Gerätetabelle (Anhang A) unterstützt, aber nicht am Gerät getestet.

Zugehörige Dokumente (NFA-06…13, alle englisch, Q-47): `README.md`, `AGENTS.md`, `CLAUDE.md`, `docs/architecture.md`, `docs/adr/`, `docs/code-style.md`, `docs/dependencies.md`, `docs/device-tests.md`, `docs/brother-references.md`.

Begriffe:
- **MUSS / SOLL / KANN** nach RFC 2119.
- **Bandbreite / `print_width`**: druckbare Höhe quer zum Band in Pixeln.
- **Länge / x-Richtung**: Richtung des Bandvorschubs. Ein Bild ist `Länge × print_width` Pixel gross; jede Bildspalte ist eine Rasterzeile des Druckers.
- **Job**: ein Druckbefehl aus der Kommandozeile (Text, Bild, Cutmark, Padding).
- **Textblock**: ein Text-Job mit seinen Zeilen (`-t` oder Positionsargument, plus folgende `-n`).
- **Konfigurationsdatei**: Datei mit Default-Werten für globale Optionen (FA-CFG).
- **Transport**: Weg zum Drucker: USB, Bluetooth (RFCOMM) oder `lp` (CUPS).
- **Render-dpi**: Auflösung für das Rendern und für Umrechnungen mm/Zoll → px. 180 bzw. Drucker-dpi (siehe E1), mit `-L` der Wert von `--lp-dpi`.

Anforderungen haben eine ID (`FA-…` funktional, `NFA-…` nicht funktional), damit Tests darauf verweisen können.

---

## 1. Überblick

`pt-print` druckt Labels auf Brother-P-Touch-Druckern direkt über USB oder Bluetooth (ohne CUPS) oder alternativ über `lp` auf einen CUPS-Drucker. Es setzt Texte, Bilder und Markierungen in der Reihenfolge der Kommandozeile zu einem Schwarzweiss-Bild zusammen und sendet es als Rasterdaten an den Drucker oder speichert es als PNG.

Ablauf:

```mermaid
flowchart TD
    A["Argumente parsen"] --> A1["Konfigurationsdatei lesen und mit den Argumenten zusammenführen"] --> A2["validieren"] --> B{"Ziel?"}
    B -->|"--force-tape-width"| D["print_width = forced"]
    B -->|"-L"| D2["print_width = --lp-width-px"]
    B -->|"USB / -U / -B"| C["Verbinden, init, Status lesen<br/>print_width = min(Band-px, Druckkopf-px)"]
    C --> E{"--cut?"}
    E -->|"ja"| F["Leerer Druck + Schnitt, Ende"]
    E -->|"nein"| G{"--info?"}
    G -->|"ja"| H["Infos ausgeben, Exit 0"]
    G -->|"nein"| I
    D --> I
    D2 --> I
    I["Jobs der Reihe nach rendern und anhängen<br/>Textblöcke je nach Layout-Modus (später, Kapitel 5)"] --> J{"--middlemark?"}
    J -->|"ja"| K["Mittenmarkierung zeichnen"]
    J -->|"nein"| P
    K --> P{"--preview?"}
    P -->|"ja"| Q{"Bestätigt?"}
    Q -->|"nein"| X["Exit 1"]
    Q -->|"ja"| L
    P -->|"nein"| L{"Ausgabe"}
    L -->|"-w"| M["PNG schreiben"]
    L -->|"-L"| O["an lp übergeben"]
    L -->|"Drucker"| N["copies x drucken, finalisieren,<br/>Druckende abwarten"]
```

---

## 2. Kommandozeile

### FA-CLI-01 Allgemeines Verhalten
- Optionen MÜSSEN in Kurz- (`-t X`, `-tX`) und Langform (`--text X`, `--text=X`) akzeptiert werden.
- Kurzoptionen ohne Argument MÜSSEN kombinierbar sein (`-cM`).
- Eindeutige Abkürzungen von Langoptionen MÜSSEN akzeptiert werden (argp-Verhalten, z. B. `--middle` für `--middlemark`).
- **Positionsargumente** sind Text: Jedes Positionsargument erzeugt einen neuen Textblock, genau wie `-t <argument>` an derselben Stelle (FA-TXT-01). Sie zählen zu den Druckbefehlen; ihre Position relativ zu den anderen Druckbefehlen bestimmt die Reihenfolge auf dem Label. Beispiel: `pt-print Hallo -c Welt` entspricht `pt-print -t Hallo -c -t Welt`.
  - Ein folgendes `-n` hängt an den Textblock eines Positionsarguments an (FA-TXT-02).
  - Texte, die mit `-` beginnen, stehen nach `--` (`pt-print -- -5V`); alles nach `--` ist Positionsargument.
  - Abweichung von der C-Version, die Positionsargumente mit `No arguments supported` (Exit 1) ablehnt (siehe NFA-01).
  - **Bilder als Positionsargumente (M8.5, Q-44, Q-73)**: Positionsargumente mit der Endung `.png` (Gross-/Kleinschreibung egal) sind Bilder und wirken wie `-I <argument>` an derselben Stelle (FA-IMG-02, Q-73): Bilder, die höher als das Band sind, werden verkleinert. Entscheidend ist nur die Endung: Fehlt die Datei, gilt der Ladefehler aus FA-IMG-03 (kein stiller Rückfall auf Text). Ein Text, der auf `.png` endet, wird mit `-t` angegeben. Ein folgendes `-n` nach einem Bild-Positionsargument verhält sich wie nach `-I` (FA-TXT-02). Bis M8.5 sind Positionsargumente immer Text.
- Unbekannte Optionen → Fehlermeldung + Hinweis auf `--help`/`--usage`, Exit 64.
- Die **Reihenfolge** der Druckbefehle (Gruppe "print commands", siehe FA-CLI-03) MUSS erhalten bleiben; sie bestimmt die Reihenfolge auf dem Label.
- Globale Optionen (alle ausser Druckbefehlen) gelten für den ganzen Ausdruck, egal wo sie stehen. Bei Mehrfachangabe gewinnt die **letzte**.

### FA-CLI-02 Allgemeine Optionen

| Kurz | Lang (Aliase) | Argument | Default | Bedeutung |
|---|---|---|---|---|
| | `--debug` | – | aus | Debug-Ausgaben |
| | `--font` | `<file>` oder `<name>` | `Roboto` | Font als Datei oder Name mit Stil (FA-TXT-03) |
| | `--code-font` | `<name>` | `Roboto Mono` | Font für Inline-Code mit `-m` (neu, FA-MD-07); ohne `-m` ohne Wirkung |
| | `--font-size` (`--fontsize`) | `<size>` | 0 = automatisch | Feste Fontgrösse in pt |
| | `--font-margin` (`--fontmargin`) | `<size>` | 0 | Rand oben/unten in px für die automatische Fontgrösse |
| `-w` | `--write-png` (`--writepng`) | `<file>` | – | PNG schreiben statt drucken |
| | `--force-tape-width` | `<px>` | 0 | Bandbreite in px vorgeben (ohne Drucker) |
| | `--copies` | `<number>` | 1 | Anzahl identischer Ausdrucke |
| | `--timeout` | `<seconds>` | 1 | Wartezeit auf Statusantwort, 0 = unendlich |
| `-q` | `--quiet` | – | aus | Keine Hinweise im Erfolgsfall (M8.3, FA-CLI-12) |

Zahlen werden streng gelesen wie in FA-CLI-10 (Q-96): nur Ziffern, ohne Vorzeichen und Leerzeichen; `--font-size`, `--font-margin` und `--timeout` ≥ 0, `--copies` und `--force-tape-width` ≥ 1. Sonst `invalid value for --<option>: '<wert>'`, Exit 1. Abweichung von der C-Version, die `strtol` verwendet (ungültige Eingaben ergeben dort still 0, `12pt` ergibt 12, `--copies 0` druckt 1 Exemplar, `--timeout -1` wartet unendlich). `-p` nimmt eine Länge an (FA-CLI-13, Q-94).

### FA-CLI-03 Druckbefehle (reihenfolgeabhängig)

| Kurz | Lang | Argument | Bedeutung | Spezifikation |
|---|---|---|---|---|
| `-t` | `--text` | `<text>` | Neuer Textblock | FA-TXT |
| | (Positionsargument) | `<text>` | Neuer Textblock, wie `-t` | FA-CLI-01, FA-TXT |
| `-n` | `--newline` | `<text>` | Zeile(n) an vorherigen Textblock anhängen | FA-TXT-02 |
| `-i` | `--image` | `<file>` | PNG-Bild, nicht skaliert | FA-IMG-01 |
| `-I` | `--image-scaled` | `<file>` | PNG-Bild, verkleinert falls höher als Band | FA-IMG-02 |
| `-c` | `--cutmark` | – | Gestrichelte Schnittmarke | FA-MRK-01 |
| `-p` | `--pad` | `<länge>` | Leerraum in mm (Default) oder px, z. B. `5`, `2,5`, `30px` (Q-94) | FA-MRK-02 |
| `-Q` | `--qrcode` | `<wert>` | QR-Code (M8.4) | FA-QR-01 |
| `-C` | `--cut` | – | Zwischen Druckbefehlen: an dieser Stelle schneiden, das Label wird in Abschnitte geteilt (Q-92); ohne Druckbefehle: sofort schneiden (Q-93) | FA-CUT |
| `-a` | `--align` | `l`/`left`, `c`/`center`, `r`/`right` | Ausrichtung der Zeilen der folgenden Textblöcke bis zum nächsten `-a` (Q-91) | FA-TXT-05 |

### FA-CLI-04 Globale Druckschalter (nicht reihenfolgeabhängig, obwohl in Gruppe "print commands")

| Kurz | Lang | Argument | Bedeutung | Spezifikation |
|---|---|---|---|---|
| `-m` | `--markdown` | – | Texte als Markdown interpretieren | FA-MD |
| `-M` | `--middlemark` | – | Mittenmarkierung oben/unten | FA-MRK-03 |
| | `--chain` | – | Kein Vorschub/Schnitt am Ende | FA-PRN-04 |
| | `--precut` | – | Schnitt vor dem Label | FA-PRN-03 |
| | `--margin` | `<länge>` | Rand vor und nach dem Label in mm (Default) oder px, 2–127 mm bzw. 14–900 px (Q-39, Q-94); ohne Angabe Default des Druckers | FA-PRN-05 |
| | `--qr-ecc` | `L`, `M`, `Q`, `H` | Fehlerkorrektur der QR-Codes, Default `M` (M8.4) | FA-QR-01 |

`-a` (Q-91) gilt ab seiner Stelle auf der Kommandozeile für alle folgenden Textblöcke (auch mit `-m`), bis zum nächsten `-a`; ein Textblock hat genau eine Ausrichtung. Vor dem ersten `-a` gilt der Konfigurationsschlüssel `align`, sonst `left`. Beispiel: `pt-print -a c 'A\nB' -a r 'C\nD'` zentriert den ersten und richtet den zweiten Block rechts aus. Ein `-a` zwischen einem Textblock und einem `-n`, das diesen Block fortsetzen würde, ist ein Fehler (V26). Abweichung von der C-Version, in der `-a` global gilt (NFA-01).

`-a` mit unbekanntem Wert: `invalid value for --align: '<wert>'`, Exit 1 (Q-96; die C-Version meldet `unknown alignment, defaulting to left` und richtet links aus).

### FA-CLI-05 Weitere Befehle

| Kurz | Lang | Bedeutung |
|---|---|---|
| `-h` | `--help` | Hilfe ausgeben, Exit 0. |
| | `--usage` | Kurzübersicht, Exit 0 |
| `-V` | `--version` | `pt-print <VERSION>` (aus `git describe`), Exit 0 |
| | `--info` | Drucker- und Bandinfos ausgeben, Exit 0 (FA-INF) |
| | `--list-supported` | Unterstützte Drucker auflisten, sofort Exit 0 (FA-INF-02) |
| | `--list-ports` | Nur Windows und macOS: serielle Ports auflisten, sofort Exit 0 (FA-PLT-02, Q-90) |

Hilfe, Usage, Version, `--list-supported` und `--list-ports` werden sofort beim Parsen ausgeführt und haben damit Vorrang vor allen Validierungen.

Hilfetext-Kopf: `pt-print is a command line tool to print labels on Brother P-Touch printers on Linux.`; ab M7 auf allen Plattformen ohne Plattformangabe: `pt-print is a command line tool to print labels on Brother P-Touch printers.` (Q-74).
Hilfe-Epilog: nennt den Pfad der Konfigurationsdatei (FA-CFG-01) und die Schreibweisen für Zeilenumbrüche (FA-TXT-01a).

### FA-CLI-07 Transport (neu)
`-U`, `-B` und `-L` schliessen sich gegenseitig aus. Ohne Angabe gilt USB (wie bisher).

| Kurz | Lang | Argument | Default | Bedeutung | Spezifikation |
|---|---|---|---|---|---|
| `-U` | `--usb` | – | (implizit) | USB-Drucker automatisch suchen | FA-USB-01 |
| `-B` | `--bluetooth-address` | `<MAC>` | – | Bluetooth (RFCOMM) zu gekoppeltem Drucker | FA-BT |
| `-N` | `--bt-channel` | `<n>` oder `auto` | 1 | RFCOMM-Kanal; `auto` sucht ihn (M8.1, FA-BT-03) | FA-BT-01 |
| | `--model` | `<name>` | `PT-P710BT` | Geräteprofil bei Bluetooth | FA-BT-02 |
| `-L` | `--lp` | – | – | Ausgabe über `lp` an einen CUPS-Drucker | FA-LP |
| | `--lp-dpi` | `<dpi>` | 203 | Render-dpi für `lp` | FA-LP-01 |
| | `--lp-width-px` | `<px>` | 203 | Bandbreite für `lp` | FA-LP-01 |
| | `--lp-options` | `<optionen>` | leer | Zusätzliche `lp`-Argumente (shell-artig zerlegt) | FA-LP-02 |

Hinweis: Der Label Maker nutzt `-C` für den Bluetooth-Kanal. Hier ist `-C` bereits `--cut`; der Kanal hat deshalb die Kurzoption `-N` (Anhang E).

### FA-CLI-08 Layout-Optionen für Textblöcke (neu, global; spätere Version, Kapitel 5)

| Kurz | Lang | Argument | Default | Bedeutung | Spezifikation |
|---|---|---|---|---|---|
| | `--maxlen-px` | `<px>` | – | Maximale/feste Label-Länge in px | FA-LAY-01 |
| | `--maxlen-mm` | `<mm>` | – | dito in mm (Dezimalzahl) | FA-LAY-01 |
| | `--maxlen-inches` | `<zoll>` | – | dito in Zoll (Dezimalzahl) | FA-LAY-01 |
| | `--max-font-size` | `<pt>` | kein Limit (Suche bis 144) | Obergrenze der automatischen Fontgrösse | FA-LAY-03 |
| | `--fixed-len-px` | `<px>` | – | Textblock in Bild fester Länge zentrieren | FA-LAY-04 |
| `-W` | `--wrap` | – | aus | Automatischer Zeilenumbruch | FA-LAY-05 |
| `-r` | `--rotate` | – | aus | Text um 90° gedreht, einmal | FA-LAY-06 |
| `-R` | `--rotate-repeat` | – | aus | Text um 90° gedreht, wiederholt | FA-LAY-07 |
| `-F` | `--flag` | – | aus | Flaggen-Label für Kabel | FA-LAY-08 |
| | `--cable-diameter-mm` | `<mm>` | – | Kabeldurchmesser für den Wickelbereich | FA-LAY-08 |
| | `--cable-diameter-inches` | `<zoll>` | – | dito in Zoll | FA-LAY-08 |
| | `--no-fold-marks` | – | Faltmarken an | Keine Faltmarken im Flag-Modus | FA-LAY-08 |

### FA-CLI-09 Vorschau (neu)

| Kurz | Lang | Bedeutung | Spezifikation |
|---|---|---|---|
| `-P` | `--preview` | Bild anzeigen und vor der Ausgabe nachfragen | FA-PRV-01 |

### FA-CLI-11 Konfiguration (neu)

| Kurz | Lang | Argument | Bedeutung | Spezifikation |
|---|---|---|---|---|
| | `--config` | `<file>` | Diese Konfigurationsdatei statt der Default-Datei lesen | FA-CFG-01 |
| | `--no-config` | – | Keine Konfigurationsdatei lesen | FA-CFG-01 |
| | `--no-markdown`, `--no-middlemark`, `--no-chain`, `--no-precut`, `--no-preview`, `--no-debug`; mit M8.3 `--no-quiet` | – | Schalter ausschalten, der in der Konfigurationsdatei eingeschaltet ist | FA-CFG-03 |

`--config` und `--no-config` zusammen → `Options --config and --no-config can't be used together`, Exit 1.

### FA-CLI-12 Ruhiger Modus `-q` / `--quiet` (M8.3)
- Mit `--quiet` schreibt das Programm im Erfolgsfall nichts auf stdout und stderr. Unterdrückt werden alle Hinweise, u. a. `<Name> found on USB bus …`, `connecting to …`, `choosing font size=…`, `image size (…)`, `printing '<file>' requires X.X mm of tape` und die Ausgabe von `lp` (Q-65, Q-71).
- Unverändert ausgegeben werden: Fehlermeldungen (stderr) mit Exit-Code nach Kapitel 10, die angeforderten Ausgaben von `--info`, `--list-supported`, `--help`, `--usage`, `--version` und die Frage der Vorschau mit den Längen davor (FA-PRV-01, Q-97).
- Warnungen ohne Abbruch (`bluetooth support for <name> is untested`, `--margin` ohne Wirkung, Warnungen der Font-Konfiguration) werden ebenfalls unterdrückt (Q-71).
- Ebenso unterdrückt werden die übrigen Meldungen ohne Abbruch auf stderr (`ptouch_init() failed`, `unknown tape width of <n>mm, please report this.`, `printer with <n> dpi not supported`): `--quiet` unterdrückt alles, was nicht Fehler mit Exit-Code ≠ 0 oder angeforderte Ausgabe ist.
- `--quiet` mit `--debug` auf der Kommandozeile → V23 (`Options --quiet and --debug can't be used together`, Q-71).
- Konfigurationsschlüssel `quiet` (Boolean), ausschalten mit `--no-quiet` (FA-CFG-03). Die Kommandozeile gewinnt (Q-85): `-q` schaltet ein `debug = true` der Datei aus, `--debug` ein `quiet = true`. Stehen in der Datei `quiet = true` und `debug = true` → `config file '<file>': 'quiet' and 'debug' can't be used together`, Exit 1 (FA-CFG-04).

### FA-CLI-10 Zahlenwerte neuer Optionen
Alle in FA-CLI-07…09 neu eingeführten Zahlenoptionen werden **streng** geparst (Ganzzahl bzw. Dezimalzahl mit `.`) und müssen > 0 sein. Sonst: `invalid value for --<option>: '<wert>'`, Exit 1. (Seit Q-96 gilt das auch für die alten Optionen aus FA-CLI-02, mit den dort genannten Bereichen.)

### FA-CLI-13 Längenangaben `--pad`, `--margin` (Q-94)
- Schreibweise: Zahl, direkt gefolgt von einer optionalen Einheit `mm` oder `px` (Gross-/Kleinschreibung egal, kein Leerzeichen), z. B. `5`, `2.5`, `2,25mm`, `30px`. Ohne Einheit gilt mm.
- mm mit bis zu 2 Dezimalstellen; Dezimalzeichen `.` oder `,`, unabhängig vom Locale. px nur ganzzahlig. Vorzeichen, Exponenten und andere Einheiten sind ungültig.
- Ungültige Schreibweise: `invalid value for --<option>: '<wert>'`, Exit 1 (wie FA-CLI-10). Die Bereiche prüfen V21 und V27.
- Umrechnung: px = `round(mm · dpi / 25.4)`. Für `--pad` die dpi des Bildes (Drucker, mit `--force-tape-width` 180 dpi, mit `-L` `--lp-dpi`), für `--margin` die dpi des Druckers. px gelten unverändert in dieser Auflösung.

### FA-CLI-06 Validierung nach dem Parsen
Alle Prüfungen laufen nach dem Einlesen aller Optionen und dem Zusammenführen mit der Konfigurationsdatei (Reihenfolge unabhängig). Verstösse → Meldung `pt-print: <Text>: <strerror>` auf stderr, Exit 1. Wie Werte aus der Konfigurationsdatei geprüft werden, regelt FA-CFG-04.

| ID | Bedingung | Meldung |
|---|---|---|
| V1 | `--force-tape-width` ohne `-w` | `Option --writepng missing` |
| V2 | `--force-tape-width` mit `--info` | `Options --force-tape-width and --info can't be used together` (Q-96; die C-Version schreibt `--force_tape_width`) |
| V3 | entfallen (Q-93): `-C` ohne Druckbefehle ist mit jeder Option kombinierbar, siehe FA-CUT | – |
| V4 | `-m` und `--font` oder `--code-font` enthält `/` oder endet (case-insensitiv) auf `.ttf`, `.otf`, `.ttc` (Dateipfad wie FA-TXT-03, Q-50) | `Option --markdown requires a font name, not a font file` |
| V5 | Ein Textblock hat mehr als 4 Textzeilen (mit `-m` zählen Trennlinien nicht mit) | `Only up to 4 lines are supported` |
| V6 | Ein Textblock hat mehr als 7 Einträge (schon beim Parsen) | wie V5 |
| V7 | Mehr als eine von `-U`, `-B`, `-L` | `Options --usb, --bluetooth-address and --lp are mutually exclusive` |
| V8 | `-N`/`--bt-channel` oder `--model` ohne Bluetooth-Transport (`-B` oder `transport = "bluetooth"` aus der Konfigurationsdatei) | `Option --<option> requires --bluetooth-address` |
| V9 | `--lp-dpi`, `--lp-width-px` oder `--lp-options` ohne `lp`-Transport (`-L` oder `transport = "lp"`) | `Option --<option> requires --lp` |
| V10 | `-L` mit `--info`, `--chain`, `--precut` oder `--timeout` | `Option --<option> can't be used with --lp` |
| V11 | `--force-tape-width` mit `-U`, `-B` oder `-L` oder mit `transport` aus der Konfigurationsdatei (Q-51) | `Option --force-tape-width can't be used with --usb, --bluetooth-address or --lp` |
| V12 | Ungültige MAC-Adresse bei `-B` (nicht `XX:XX:XX:XX:XX:XX`, hex) | `invalid bluetooth address '<wert>'` |
| V13 | `--model` nicht in der Gerätetabelle oder P-Lite/nicht unterstützt | `unknown printer model '<name>' (see --list-supported)` |
| V21 | `--margin` kleiner als 2 mm oder grösser als 127 mm bzw. kleiner als 14 px oder grösser als 900 px (Q-94) | `Option --margin must be between 2 and 127 mm or 14 and 900 px` |
| V22 | `--margin` mit `-w` oder `-L` | `Option --margin can only be used when printing via --usb or --bluetooth-address` |
| V25 | Option, die auf der Plattform ausgeblendet ist (M7, Kapitel 18) | `Option --<option> is not supported on this platform` |
| V23 | `--quiet` mit `--debug` (M8.3, Q-71) | `Options --quiet and --debug can't be used together` |
| V26 | `-a` zwischen einem Textblock und einem `-n`, das ihn fortsetzt (`-t a -a c -n b`; Q-91, schon beim Parsen) | `Option --align can't be used between --text and --newline` |
| V27 | `-p` kleiner als 0,1 mm oder grösser als 100 mm bzw. kleiner als 1 px oder grösser als 1000 px (Q-94) | `Option --pad must be between 0.1 and 100 mm or 1 and 1000 px` |
| V14 | Mehr als eine von `--maxlen-px/-mm/-inches` bzw. beide `--cable-diameter-*` | `Only one of --<a>, --<b> [and --<c>] is allowed` |
| V15 | `-r` und `-R` zusammen | `Options --rotate and --rotate-repeat are mutually exclusive` |
| V16 | `-r`, `-R`, `-F` oder `-W` ohne `--maxlen-*` | `Option --<option> requires --maxlen-px, --maxlen-mm or --maxlen-inches` |
| V17 | `-F` mit `-R` oder `--fixed-len-px` | `Option --flag can't be used with --rotate-repeat or --fixed-len-px` |
| V18 | `-W` mit `-r` oder `-R` | `Text wrap is not implemented for rotated text` |
| V19 | `--cable-diameter-*` oder `--no-fold-marks` ohne `-F` | `Option --<option> can only be used with --flag` |
| V20 | `-m` mit `-W`, `-r`, `-R` oder `-F` (Einschränkung bei Einführung von Kapitel 5) | `Option --markdown can't be combined with --wrap, --rotate, --rotate-repeat or --flag` |

V14–V20 betreffen die Layout-Optionen (FA-CLI-08, Kapitel 5) und kommen mit diesen, nicht in Version 1. V21 und V22 gehören zu Version 1, V25 zu M7, V23 zu M8.3.

### FA-CFG Konfigurationsdatei (neu)
Default-Werte für globale Optionen können in einer Konfigurationsdatei abgelegt werden. Werte auf der Kommandozeile überschreiben sie.

#### FA-CFG-01 Ort
- Default-Datei: `$XDG_CONFIG_HOME/pt-print/config.toml`, ohne `XDG_CONFIG_HOME` `~/.config/pt-print/config.toml` (Linux; andere Plattformen FA-PLT-05).
- Fehlt die Default-Datei, gelten die eingebauten Defaults, ohne Meldung.
- `--config <file>` liest stattdessen diese Datei; fehlt sie oder ist sie nicht lesbar → `could not read config file '<file>': <Grund>`, Exit 1.
- `--no-config` liest keine Datei.
- Mit `--debug`: `using config file '<file>'` bzw. `no config file found`.
- `--help`, `--usage`, `--version` und `--list-supported` lesen keine Konfigurationsdatei (FA-CLI-05).

#### FA-CFG-02 Format und Schlüssel
- TOML (UTF-8). Schlüssel sind die Langnamen der Optionen ohne `--`; Werte haben den passenden TOML-Typ (Zeichenkette, Ganzzahl, Boolean). Beispiel:

  ```toml
  font = "Roboto:bold"
  font-size = 0
  align = "center"
  markdown = true
  transport = "bluetooth"
  bluetooth-address = "EC:79:49:12:34:56"
  bt-channel = 1
  model = "PT-P710BT"
  ```

- Erlaubte Schlüssel (nur globale Optionen):

| Schlüssel | Typ | Entspricht |
|---|---|---|
| `font` | Zeichenkette | `--font` |
| `code-font` | Zeichenkette | `--code-font` |
| `font-size`, `font-margin` | Ganzzahl ≥ 0 | `--font-size`, `--font-margin` |
| `align` | `left`, `center`, `right` | `-a` vor dem ersten `-a` der Kommandozeile (Q-91) |
| `copies` | Ganzzahl ≥ 1 | `--copies` |
| `timeout` | Ganzzahl ≥ 0 | `--timeout` |
| `markdown`, `middlemark`, `chain`, `precut`, `preview`, `debug` | Boolean | `-m`, `-M`, `--chain`, `--precut`, `-P`, `--debug` |
| `transport` | `usb`, `bluetooth`, `lp` | `-U`, `-B`, `-L` (Default-Transport) |
| `bluetooth-address` | Zeichenkette (MAC) | Adresse für `-B` |
| `bt-channel` | Ganzzahl ≥ 1; ab M8.1 auch `"auto"` | `-N` |
| `margin` | Zahl in mm (bis 2 Dezimalstellen, 2–127) oder Zeichenkette mit Einheit wie `"2.5mm"`, `"20px"` (Q-94) | `--margin` |
| `model` | Zeichenkette | `--model` |
| `lp-dpi`, `lp-width-px` | Ganzzahl ≥ 1 | `--lp-dpi`, `--lp-width-px` |
| `lp-options` | Zeichenkette | `--lp-options` |
| `quiet` | Boolean | `-q` (M8.3) |
| `qr-ecc` | `L`, `M`, `Q`, `H` | `--qr-ecc` (M8.4) |

- Nicht erlaubt sind Druckbefehle (`-t`, `-n`, `-i`, `-I`, `-c`, `-p`, Positionsargumente), einmalige Befehle (`-C`, `--info`, `--help` …), `-w` und `--force-tape-width`.
- Die Layout-Optionen aus Kapitel 5 (z. B. `max-font-size`) werden mit Kapitel 5 ergänzt (Q-43).

#### FA-CFG-03 Vorrang
- Reihenfolge: eingebaute Defaults < Konfigurationsdatei < Kommandozeile. Innerhalb der Kommandozeile gewinnt wie bisher die letzte Angabe (FA-CLI-01).
- Schalter, die in der Datei eingeschaltet sind, schaltet `--no-<schalter>` aus (FA-CLI-11). `-m` und `--no-markdown` auf der Kommandozeile: die letzte Angabe gewinnt.
- Transport: `-U`, `-B` oder `-L` auf der Kommandozeile ersetzen `transport` aus der Datei. `transport = "bluetooth"` verlangt `bluetooth-address`. `-B <MAC>` auf der Kommandozeile ersetzt `bluetooth-address`.

#### FA-CFG-04 Prüfung
- Syntaxfehler → `config file '<file>': <Meldung des TOML-Parsers>`, Exit 1.
- Unbekannter Schlüssel → `config file '<file>': unknown key '<key>'`, Exit 1.
- Falscher Typ oder ungültiger Wert (inkl. ungültige MAC-Adresse und unbekanntes Modell, vgl. V12, V13) → `config file '<file>': invalid value for '<key>'`, Exit 1.
- `transport = "bluetooth"` ohne `bluetooth-address` → `config file '<file>': transport 'bluetooth' requires 'bluetooth-address'`, Exit 1.
- Die Kombinationsprüfungen V1–V13, V21, V22 (mit Kapitel 5 zusätzlich V14–V20) beziehen sich auf die Kommandozeile. Werte aus der Datei, die im gewählten Anwendungsfall nicht wirken, werden ohne Fehler ignoriert (z. B. `font` bei `--cut`, `bt-channel` und `model` ohne Bluetooth, `lp-*` ohne `lp`, `copies` mit `-w`). Ausnahme: Ein Transport aus der Datei gilt für die Prüfungen wie auf der Kommandozeile angegeben (z. B. V10 bei `transport = "lp"` und `--cut`, V11 bei `transport` und `--force-tape-width`, Q-51), solange die Kommandozeile keinen Transport angibt.

---

## 3. Text

### FA-TXT-01 Textblock
- `-t` und jedes Positionsargument erzeugen immer einen neuen Textblock (FA-CLI-01).
- Der Text wird an `\n` (zwei Zeichen Backslash + n) und an echten Zeilenumbrüchen in Zeilen zerlegt; es gilt das jeweils zuerst vorkommende Trennzeichen.

### FA-TXT-01a Zeilenumbrüche in der Shell (Dokumentation)
Hilfe (Epilog), Man-Page und README MÜSSEN die gleichwertigen Schreibweisen zeigen:

```sh
pt-print -t 'foo\nbar\nbaz'           # Programm zerlegt das literale \n
pt-print 'foo\nbar\nbaz'              # dito als Positionsargument
pt-print -t $'foo\nbar\nbaz'          # bash/zsh ANSI-C-Quoting: echte Zeilenumbrüche
pt-print -t foo -n bar -n baz         # einzelne Zeilen
pt-print foo -n bar -n baz            # dito mit Positionsargument
```

Hinweise, die mit dokumentiert werden:
- In `$'…'` wertet die Shell Backslashes selbst aus. Markdown-Escapes müssen dort verdoppelt werden (`$'a\\*b'` ergibt `a\*b`).
- In doppelten Anführungszeichen ist `!` (Bilder in Markdown) der History-Expansion von bash ausgesetzt; einfache Anführungszeichen oder `$'…'` verwenden.
- Echte Zeilenumbrüche gehen auch mit mehrzeiligen Strings in einfachen Anführungszeichen.

### FA-TXT-02 Anhängen mit `-n`
- `-n` hängt seine Zeile(n) an den letzten Job an, wenn dieser ein Textblock ist; sonst entsteht ein neuer Textblock.
- Auch `-n` zerlegt an `\n`/Zeilenumbruch.

### FA-TXT-03 Font
- `--font` ist ein **Dateipfad** oder ein **Name mit Stil** (Q-45, Q-46). Als Dateipfad gilt ein Wert, der `/` enthält oder auf `.ttf`, `.otf` oder `.ttc` endet (Gross-/Kleinschreibung egal).
- Syntax des Namens: `<Familie>[:<Stil>]…`. Die Stile werden vom Programm selbst ausgewertet (kein fontconfig-Muster), damit die Syntax auf allen Plattformen gleich ist (Kapitel 18):
  - Gewicht: `thin` (100), `extralight` (200), `light` (300), `regular` (400), `medium` (500), `semibold` (600), `bold` (700), `extrabold` (800), `black` (900).
  - Lage: `italic`, `oblique`.
  - Gross-/Kleinschreibung egal; ein unbekannter Stil → `unknown font style '<stil>' in '<font>'`, Exit 1.
- Familie: Vergleich mit den Familiennamen der Systemschriften ohne Gross-/Kleinschreibung und ohne Leerzeichen (`RobotoMono` = `Roboto Mono`, `DejaVuSans` = `DejaVu Sans`).
- Gibt es die Familie nicht: `font '<name>' not found`, Exit 1. Kein stiller Ersatz durch einen anderen Font.
- Fehlt der verlangte Stil in der Familie, wird der nächstliegende Schnitt derselben Familie gewählt (Regeln für Font-Matching nach CSS Fonts Level 4); kein künstliches Fett oder Kursiv. Mit `--debug`: `using font file '<pfad>'`.
- Die Systemschriften werden über die Schnittstelle der Plattform gesucht (Linux: fontconfig). Ist sie nicht verfügbar: Warnung `warning: font config not available`; dann funktionieren nur Dateipfade.
- Default `Roboto` (Q-45): schmaler als DejaVu Sans (etwa 14 % kürzere Labels bei gleicher Bandbreite), Lizenz Apache-2.0, unter Fedora Paket `google-roboto-fonts`. Abweichung von der C-Version (`DejaVuSans`, NFA-01).
- Gerendert wird mit der **Render-dpi** (horizontal und vertikal), ohne Antialiasing, in Schwarz. In der C-Version immer 180 dpi (siehe E1).

### FA-TXT-04 Fontgrösse
- Mit `--font-size N > 0`: Grösse N; Ausgabe `setting font size=N`. Ist zusätzlich `--font-margin` gesetzt: `ignoring setting font margin=M`.
- Sonst automatisch, für jede Zeile:
  - Zielhöhe `want = (print_width − 2·font_margin) / Zeilenanzahl` (Ganzzahldivision).
  - Messtext = Zeile + ``!"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\]^_`abcdefghijklmnoprqstuvwxyz{|}~``.
  - Beginnend bei 4 pt aufwärts: grösste Grösse, bei der die Höhe des Begrenzungsrechtecks des Messtexts ≤ `want` ist.
  - Neu (mit Kapitel 5, nicht Version 1): mit `--max-font-size` höchstens diese Grösse; mit `--maxlen-*` (ohne Layout-Modus) zusätzlich nur Grössen, bei denen die Zeilenbreite ≤ `maxlen` ist (FA-LAY-02).
  - Passt keine Grösse → `could not estimate needed font size`, Rendern scheitert.
- Verwendet wird das Minimum über alle Zeilen; Ausgabe `choosing font size=N`.

### FA-TXT-05 Layout (ohne Markdown)
- `max_height` = grösste Höhe des Begrenzungsrechtecks der Zeilen (ohne Messzusatz).
- `max_height · Zeilen > print_width` → `Font size N too large for L lines`, Rendern scheitert.
- Bildlänge = grösste Zeilenbreite (Breite des Begrenzungsrechtecks).
- `unused = print_width − max_height · Zeilen`.
- Grundlinie der Zeile i (0-basiert): `i · (print_width / Zeilen) + max_height − ofs + (unused / Zeilen) / 2`.
  - `ofs` = untere Kante des Zeilentexts minus untere Kante von `"z"` (Unterlängen-Korrektur).
- x-Start: `−brect_links + Ausrichtungsversatz`; Versatz: links 0, zentriert `(Länge − Zeilenbreite)/2`, rechts `Länge − Zeilenbreite`.
- Fehler → `could not render text`, Exit 1.

---

## 4. Markdown (`-m`)

### FA-MD-01 Geltungsbereich und Parser
- Gilt für alle Textblöcke (`-t`/`-n`), unabhängig von der Position von `-m`.
- Jede Zeile wird **für sich** geparst; Formatierungen reichen nie über Zeilen hinweg.
- Grundlage ist **CommonMark 0.31** (nur Inline-Elemente) mit den Erweiterungen Durchstreichen (`~~`, GFM) und Unterstreichen (`++`). Der Parser ist **eigener Code ohne externe Abhängigkeit** (Modul `render::markdown`, Q-48); er setzt nur den hier beschriebenen Umfang um (Inline-Elemente einer Zeile). Markdown ist bewusst **nicht** kompatibel zur C-Version (NFA-01).
- Ablauf je Zeile:
  1. Trennlinie prüfen (FA-MD-04); trifft sie zu, wird die Zeile nicht weiter geparst.
  2. Führende und abschliessende Leerzeichen entfernen.
  3. Block-Syntax am Zeilenanfang neutralisieren, damit sie als Text erscheint: vor `#`, `>`, `<` (ausser vor einem Autolink, Q-62), `|`, vor `-, `+`, `*` mit folgendem Leerzeichen und vor ` ``` ` bzw. `~~~` wird `\` eingefügt; bei einer Nummerierung (`1.`, `2)`) vor dem `.` bzw. der `)`.
  4. Zeile als Inline-Markdown parsen und in Abschnitte (Text mit Stil-Bitflags, Bild, Code) umwandeln.
- Beispiele, die Text bleiben: `# x`, `1. Lager`, `> x`, `- x`, `snake_case`, `**offen x`, `C++ und C++`.
- Links (`[a](b)`, `<https://…>`) ergeben ihren Text (`a` bzw. die URL); Inline-HTML und Entities werden als Text dargestellt bzw. aufgelöst (`&amp;` → `&`).

### FA-MD-02 Inline-Formatierungen

| Syntax | Stil |
|---|---|
| `**x**`, `__x__` | fett |
| `*x*`, `_x_` | kursiv |
| `++x++` | unterstrichen |
| `~~x~~` | durchgestrichen |
| `` `x` `` | Code (FA-MD-07) |

- Stile sind Bitflags und frei kombinierbar/verschachtelbar (`***x***`, `**_x_**`, `~~**x**~~`, `++**x**++`).
- Öffnen und Schliessen der Marker folgen den CommonMark-Regeln "Emphasis and strong emphasis" (für `~~` und `++` sinngemäss). Folge: `5*3*2` setzt `3` kursiv; als Text `5\*3\*2` schreiben.
- Ungültige Marker sind normaler Text.

### FA-MD-03 Escapes
`\` vor einem ASCII-Satzzeichen ergibt das Zeichen als Text (CommonMark). Vor anderen Zeichen bleibt der Backslash erhalten. In Code (FA-MD-07) gelten keine Escapes.

### FA-MD-04 Trennlinie
- Eine Zeile, die (Leerzeichen ignoriert) aus mindestens 3 gleichen Zeichen `-`, `*` oder `_` besteht, ist eine Trennlinie.
- Sie belegt keinen Zeilenplatz; bis zu 4 Textzeilen + 3 Trennlinien.
- Trennlinie als erster oder letzter Eintrag oder zwei direkt hintereinander → `a horizontal rule must be placed between two lines of text`, Rendern scheitert.
- Zeichnung: zwischen Textzeile i und i+1 auf `y = (i+1) · (print_width / Zeilen)`, Zeilen `y−1` und `y`, über die ganze Bildlänge.

### FA-MD-05 Bilder
- Syntax `![alt](pfad)` nach CommonMark. Enthält der Pfad Leerzeichen, wird er in spitze Klammern gesetzt: `![alt](<mein logo.png>)`. Alt-Text und ein optionaler Titel (`![a](x.png "Titel")`) werden ignoriert.
- Präfix `file://` wird entfernt. Enthält der Rest `://` → `only local image paths are supported: <pfad>`, Rendern scheitert.
- Laden wie FA-IMG-03; Fehler → `could not load image '<pfad>'`.
- Das Bild wird auf die Höhe von der Oberkante der Zeile bis zur Grundlinie skaliert, `max_height − ofs` (FA-TXT-05; mindestens 1 Pixel; auch vergrössert, Seitenverhältnis bleibt), und in Schwarzweiss umgewandelt (FA-IMG-04). Bei Zeilen ohne Unterlängen und bei Zeilen nur mit Bildern ist das `max_height` (Q-61).
- Das Bild steht mit der Unterkante auf der Grundlinie der Zeile.
- Unvollständige oder ungültige Syntax (`![a](x` ohne `)`, `![a](mein logo.png)`) ist normaler Text.

### FA-MD-06 Rendering
- Stilvarianten nach FA-TXT-03: `<font>`, `<font>:bold`, `<font>:italic`, `<font>:bold:italic`.
- Automatische Fontgrösse wie FA-TXT-04 auf Basis des reinen Texts der Zeile; enthält die Zeile fetten Text, wird mit der fetten Variante gemessen.
- `max_height` aus dem reinen Text mit der normalen Variante; enthalten alle Zeilen nur Bilder, gilt `max_height = print_width / Zeilen`.
- Abschnittsbreite = Vorschub inkl. Leerzeichen am Ende (gemessen als Breite von `text + "|"` minus Breite von `"|"`); beim letzten Abschnitt einer Zeile zählt die rechte Kante der sichtbaren Zeichen. Zeilenbreite = Summe; Bildlänge = grösste Zeilenbreite.
- Grundlinie und Ausrichtung wie FA-TXT-05 (ohne `−brect_links`-Korrektur).
- Strichstärke `t = max(1, max_height / 15)`.
  - Unterstreichen: Rechteck von `Grundlinie + t` bis `Grundlinie + 2t − 1` über die Abschnittsbreite.
  - Durchstreichen: Rechteck ab `Grundlinie − xh/2 − t/2`, Höhe t; `xh` = Höhe des Begrenzungsrechtecks von `"x"`.

### FA-MD-07 Code
- Inline-Code `` `x` `` (auch ``` ``a`b`` ```) wird mit dem Code-Font `--code-font` gesetzt (Default `Roboto Mono`, FA-CLI-02; Fedora-Paket `google-roboto-mono-fonts`); Stilvarianten wie FA-MD-06 (`<code-font>:bold` usw.), wenn der Code in einem fetten oder kursiven Abschnitt steht.
- Der Inhalt ist wörtlich: keine Formatierungen und keine Escapes darin.
- Unter- und Durchstreichen wirken auch auf Code-Abschnitte.
- Automatische Fontgrösse (FA-TXT-04) und `max_height` (FA-MD-06): Code-Abschnitte werden mit dem Code-Font gemessen; die Fontgrösse ist für Text und Code gleich.
- Code-Blöcke gibt es nicht (Zeilen werden einzeln geparst; ` ``` ` am Zeilenanfang ist Text, FA-MD-01).

### FA-MD-08 Vereinfachung (M8.2)
Ziel: nur die nötige Inline-Funktionalität, weniger und einfacherer Code. Mit M8.2 ändern sich FA-MD-01…07 wie folgt (Umfang Q-69, Marker-Regeln Q-70); danach werden FA-MD-01…07 entsprechend umgeschrieben und ADR 0004 nachgeführt.
- **Keine Block-Syntax, kein Neutralisieren**: Schritt 3 von FA-MD-01 entfällt. Der Parser kennt nur Inline-Elemente; `# x`, `> x`, `- x`, `1. Lager`, ` ``` ` usw. sind deshalb ohne Sonderbehandlung Text. Q-62 ist damit gegenstandslos.
- **Bleibt**: fett, kursiv, unterstrichen, durchgestrichen (FA-MD-02), Code (FA-MD-07), Bilder (FA-MD-05), Escapes (FA-MD-03), Trennlinie (FA-MD-04).
- **Entfällt** (Q-69): Links `[a](b)` und Autolinks `<https://…>` (bleiben wörtlicher Text), Entities (`&amp;` bleibt wörtlich; die generierte HTML5-Entity-Tabelle wird entfernt), Sonderregeln für Inline-HTML.
- **Marker-Regeln** (Q-70, bewusst nicht mehr CommonMark): Für alle Marker (`**`, `__`, `*`, `_`, `++`, `~~`) gilt dieselbe Wortgrenzen-Regel. Ein Marker öffnet nur am Wortanfang (am Zeilenanfang oder nach Leerzeichen bzw. Satzzeichen) und wenn ein Nicht-Leerzeichen folgt; er schliesst nur am Wortende (nach einem Nicht-Leerzeichen) und wenn Zeilenende, Leerzeichen oder ein Satzzeichen folgt. Öffner und Schliesser derselben Art werden mit einem einfachen Stack gepaart; Marker ohne Partner sind Text. Folgen: `snake_case`, `C++ und C++`, `**offen x`, `5*3*2` und `foo**bar**baz` bleiben Text; `***x***`, `~~**x**~~` und `**fett**.` wirken wie bisher; `*a *b*` setzt nur `b` kursiv. Der Hinweis in FA-MD-02 zu `5*3*2` entfällt.
- Bestehende Markdown-Tests und Golden-Images gelten weiter, ausser für die entfallenen Elemente.

---

## 5. Layout-Modi für Textblöcke (spätere Version, nicht Version 1; aus dem Label Maker)

Dieses Kapitel inklusive der Optionen aus FA-CLI-08 und der Validierungen V14–V20 ist nicht Teil von Version 1. Es wird vor der Umsetzung erneut gechallenged (NFA-09).

Allgemein:
- Layout-Optionen sind global und gelten für **jeden** Textblock einzeln. Jeder Textblock wird zu einem Segment gerendert; Bilder, Cutmarks und Padding sind nicht betroffen.
- Ohne Layout-Option gilt FA-TXT-04/05 unverändert.
- Text im Folgenden = alle Zeilen des Textblocks; mehrzeilige Blöcke werden mit dem Zeilenabstand des Fonts gestapelt und nach `-a` ausgerichtet, sofern nicht anders angegeben.

### FA-LAY-01 Längenangaben
- `maxlen` in px: `--maxlen-px` direkt; `--maxlen-mm`: `round(mm / 25.4 · Render-dpi)`; `--maxlen-inches`: `round(zoll · Render-dpi)`.
- Kabeldurchmesser analog in Zoll umrechnen (`mm / 25.4`).

### FA-LAY-02 Maximale Länge ohne Layout-Modus
Mit `--maxlen-*` und ohne `-r/-R/-F/-W`: Fontgrösse wie FA-TXT-04, zusätzlich muss die breiteste Zeile ≤ `maxlen` sein. Segmentlänge = tatsächliche Textbreite (nicht aufgefüllt). Passt auch 4 pt nicht → `could not estimate needed font size`.

### FA-LAY-03 `--max-font-size`
Obergrenze für jede automatische Fontgrössensuche (FA-TXT-04, FA-LAY-05…08). Kein Einfluss auf `--font-size`.

### FA-LAY-04 `--fixed-len-px`
Das fertige Textsegment wird in einem weissen Segment der Länge `fixed-len-px` horizontal und vertikal zentriert. Ist es länger, wird es beidseitig gleichmässig abgeschnitten und es erscheint die Warnung `text is longer than --fixed-len-px and will be clipped`. Gilt auch mit `-W`, `-r`, `-R`.

### FA-LAY-05 Word-Wrap `-W`
- Ziel: Text in eine Box `maxlen × print_width` umbrechen und dabei möglichst gross schreiben.
- Explizite Zeilenumbrüche bleiben harte Umbrüche; innerhalb einer Zeile wird an Leerraum umgebrochen (Mehrfach-Leerraum wird zu einem Leerzeichen).
- Fontgrösse (in px bei Render-dpi): Start `s0` = `--max-font-size` bzw. 144; Versuche `s_i = floor(s0 · 0.8^i)` für i = 0…99.
  - Ein Versuch passt, wenn jedes Wort ≤ `maxlen` breit ist, jede umbrochene Zeile ≤ `maxlen` ist und `Zeilen · (s_i + 4) ≤ print_width` (4 px Zeilenabstand).
  - Umbruch gierig: Wort an aktuelle Zeile anhängen, solange die Zeile mit Leerzeichen ≤ `maxlen` bleibt, sonst neue Zeile.
  - Passt kein Versuch: gierig mit der letzten Grösse umbrechen (Text kann abgeschnitten werden).
- Darstellung: Zeilen mit Abstand 4 px untereinander, Block vertikal zentriert, Zeilen nach `-a`. Das 4-Zeilen-Limit (V5) gilt für umgebrochene Zeilen nicht. Segmentlänge = breiteste Zeile.

### FA-LAY-06 Rotate `-r`
- Der Text wird so gross wie möglich in eine Box mit Breite `print_width` und Höhe `maxlen` gesetzt (Suche 4 … `--max-font-size`/144, grösste passende Grösse), Block in der Box horizontal zentriert.
- Das Textbild wird um 90° **gegen den Uhrzeigersinn** gedreht (Text liest von unten nach oben) und am Anfang eines Segments der Länge `ceil(maxlen)` platziert; der Rest ist weiss.

### FA-LAY-07 Rotate-Repeat `-R`
Wie `-r`, das gedrehte Textbild wird aber ab x = 0 wiederholt im Abstand `Textblockhöhe + Zeilenabstand des Fonts` (mind. 0) eingefügt, solange x < `maxlen`. Die letzte Kopie wird am Segmentende abgeschnitten.

### FA-LAY-08 Flaggen-Label `-F`
Für Kabelfahnen: Text in jeder Hälfte, Wickelbereich in der Mitte.
- Segmentlänge `W = maxlen`.
- Wickelbereich `w = ceil(π · Durchmesser_Zoll · Render-dpi)` mit `--cable-diameter-*`, sonst `floor(W · 0.1)`.
- Hälfte `h = (W − w) / 2` (Ganzzahl). `h < 1` → `Label length of <W>px is too short for a flag label with a wrap section of <w>px`, Exit 1.
- Textlänge `t = h − 8` mit Faltmarken, sonst `t = h`.
- Ohne `-r`: Text so gross wie möglich in Box `t × print_width` (wie FA-LAY-02, mit `-W` wie FA-LAY-05). Mit `-r`: Box `print_width × t` wie FA-LAY-06 (ungedreht gerendert).
- Ergebnis auf sichtbare Pixel zuschneiden. Mit `-r`: linke Kopie 90° im Uhrzeigersinn, rechte 90° gegen den Uhrzeigersinn drehen (Oberkante jeweils zur Labelmitte).
- Linke Kopie in `[0, h)` und rechte in `[W − h, W)` jeweils horizontal und vertikal zentrieren. Passt eine Kopie nicht: Warnung `Flag label text (<w> x <h> px) does not fit in each half of the label (<h> x <print_width> px) and will be clipped`.
- Faltmarken (ausser mit `--no-fold-marks`): an `x = h` und `x = W − h` je ein 2 px breites Rechteck `[x−1, x]`, oben `y = 0 … l−1` und unten `y = print_width − l … print_width − 1`, mit `l = max(2, floor(print_width · 0.125))`.

---

## 6. Bilder

### FA-IMG-01 `-i` / `--image`
Bild laden (FA-IMG-03), in Schwarzweiss umwandeln (FA-IMG-04), **ohne** Skalierung anhängen. Ist es höher als das Band, scheitert der Druck (FA-PRN-02); PNG-Ausgabe ist möglich.

### FA-IMG-02 `-I` / `--image-scaled`
Wie `-i`, aber ist das Bild höher als `print_width`, wird es auf `print_width` verkleinert (Seitenverhältnis bleibt, Breite mind. 1 px). Kleinere Bilder werden nicht vergrössert.

### FA-IMG-03 Laden
- Pfad `-` liest von stdin (ohne Formatprüfung).
- Sonst nur PNG (Signatur `89 50 4E 47 0D 0A 1A 0A` in den ersten 8 Bytes; Datei muss mind. 10 Bytes haben).
- Fehler → `failed to load image file`, Exit 1.

### FA-IMG-04 Schwarzweiss-Umwandlung
- Jedes PNG (Palette, Graustufen, RGB, mit/ohne Alpha) wird akzeptiert.
- Bei Skalierung zuerst hochwertiges Resampling (bilinear/bikubisch) in Echtfarben.
- Pro Pixel: transparente Palettenfarbe → weiss; sonst `lum = (299·R + 587·G + 114·B) / 1000`, Alpha auf Weiss verrechnet `lum = (lum·(127−a) + 255·a) / 127` (gd-Alpha 0 = deckend … 127 = transparent); `lum < 128` → schwarz.
- Ergebnis: 1-Bit-Bild (Index 0 weiss, 1 schwarz).

---

## 7. Markierungen und Leerraum

### FA-MRK-01 Cutmark `-c`
Bild 9 px lang; senkrechte gestrichelte Linie bei x = 5 über die ganze Bandbreite; Muster periodisch 6 px ab y = 0: 3 px weiss, 3 px schwarz (schwarz bei `y mod 6 ∈ {3,4,5}`).

### FA-MRK-02 Padding `-p <länge>`
Weisses Bild der angegebenen Länge (FA-CLI-13): in mm (Default) 0,1–100 mm, in px 1–1000 px, sonst V27. mm werden mit der dpi des Bildes in px umgerechnet, mindestens 1 px. Abweichung von der C-Version (Q-94): Dort ist der Wert eine Anzahl px, und Werte ausserhalb 1…256 (inkl. nicht numerisch) ergeben 1 px; `-p 10` ergibt hier 10 mm statt 10 px, ungültige Werte sind ein Fehler.

### FA-MRK-03 Mittenmarkierung `-M`
- Wird nach allen Jobs auf das fertige Bild gezeichnet; Position unabhängig von der Stelle auf der Kommandozeile.
- Länge `L = round(Render-dpi / 25.4)` px (1 mm; bei 180 dpi = 7).
- x = Bildlänge / 2 (Ganzzahl). Linie von y = 0 bis L−1 und von `print_width − L` bis `print_width − 1`, Strichmuster wie FA-MRK-01 (Phase relativ zum Linienanfang).
- Ohne andere Jobs: eigenes weisses Bild der Länge L mit der Markierung.

---

## 8. Zusammensetzen, Vorschau und Ausgabe

### FA-OUT-01 Zusammensetzen
Jobs werden in Reihenfolge gerendert und horizontal aneinandergehängt. Höhe = Maximum der Teilbilder, oben ausgerichtet, Rest weiss.

### FA-PRV-01 Vorschau `-P`
- Nach dem Zusammensetzen (inkl. `-M`) und vor jeder Ausgabe wird das Bild angezeigt (temporäres PNG im Standard-Bildbetrachter, z. B. via `xdg-open`).
- Vor der Frage stehen auf stdout die Längen (Q-97): `label length: <mm> mm (<px> px)` (mm mit einer Dezimalstelle, aus px und Render-dpi), bei mehreren Abschnitten (FA-CUT) je eine Zeile `label <n> length: …`. Ist ein Label kürzer als die Mindestlänge (FA-INF-01), folgt `note: label[ <n>] is shorter than the minimum of <mm> mm (<px> px); the printer feeds at least <Band> of tape, margins included` (`<Band>` = Mindestbandlänge des Druckers ohne Nullen am Ende, z. B. `24.5 mm`, `27 mm`). Die Mindestlänge gibt es nur, wenn der Drucker bekannt ist und in Anhang A eine Mindestbandlänge hat (Drucker oder `-w` mit Bandbreite vom Drucker, Q-103); mit `--force-tape-width` und `-L` nur die Längen.
- Danach Frage auf stdout `Print this image? [Y|n]`; Antwort von stdin. Default ist Ja: Leere Eingabe (Enter), `y` und `Y` bestätigen; jede andere Eingabe und EOF ohne Eingabe gelten als nicht bestätigt.
- Nicht bestätigt → `aborted` auf stderr, nichts schreiben/drucken, Exit 1 (Q-64).
- stdin ist kein Terminal → `--preview requires an interactive terminal`, Exit 1.
- Keine grafische Umgebung (z. B. über SSH; unter Linux weder `DISPLAY` noch `WAYLAND_DISPLAY` gesetzt) → `--preview requires a graphical environment`, Exit 1. Kein Ersatz durch ASCII-Vorschau oder Ausgabe eines Dateipfads (Q-06); für eine Kontrolle ohne grafische Umgebung dient `-w`.
- Bildbetrachter lässt sich nicht starten → `cannot open image viewer: <Grund>`, Exit 1.
- Beide Prüfungen erfolgen vor jeder Ausgabe; es wird nichts geschrieben oder gedruckt.
- Gilt für alle Ausgaben (`-w`, `-L`, Drucker).

### FA-OUT-02 PNG-Ausgabe `-w`
- Bild als 1-Bit/Palette-PNG schreiben; Auflösung = Render-dpi.
- Ausgabe `printing '<file>' requires X.X mm of tape` (Länge / Auflösung · 25.4).
- Schreibfehler → `writing image '<file>' failed` auf stderr, Exit 1 (Q-52).
- `--force-tape-width` kleiner als 1 (seit Q-96 auch 0, das bisher als "nicht gesetzt" galt) oder keine Zahl → `pt-print: invalid value for --force-tape-width: '<n>'` auf stderr, Exit 1 (Q-53).
- Hinweise beim Rendern (`setting font size=`, `choosing font size=`, `ignoring setting font margin=`, `warning: font config not available`, mit `--debug` `using font file '<path>'`) und die Längenangabe auf stdout, Fehler auf stderr mit Exit 1 (Q-54).
- Kein Bild (keine Jobs, kein `-M`) → nichts schreiben, Exit 0.
- Mit `-U`/`-B` wird der Drucker nur für die Bandbreite abgefragt; mit `-L` gilt `--lp-width-px`. Es wird nicht gedruckt.

### FA-OUT-03 Druck
Für jede Kopie: FA-PRN-02 senden, dann finalisieren mit `chain = --chain ODER nicht letzte Kopie` (FA-PRN-04). Finalisierungsfehler → `ptouch_finalize(<chain>) failed`, Exit 2. Danach bei Bluetooth Druckende abwarten (FA-STS-02).
Referenzmodelle (PT-P710BT, PT-P750W) senden bei `--copies` > 1 in jeder Seite `ESC i M 40` (Auto-Cut, Ref. 4 "ESC i M"), damit jede Kopie geschnitten wird; ohne diesen Befehl schneidet der PT-P710BT nur nach der letzten Seite (Gerätetest U4, Q-60).

### FA-LP-01 Ausgabe über `lp` (`-L`)
- Kein Druckerzugriff über USB/Bluetooth. `print_width = --lp-width-px` (Default 203), Render-dpi = `--lp-dpi` (Default 203).
- Das Bild wird vor der Ausgabe um 90° im Uhrzeigersinn gedreht (Q-05): Die Bandbreite (`--lp-width-px`) wird zur Seitenbreite, die Labellänge läuft in Vorschubrichtung, der Labelanfang (linker Bildrand) kommt zuerst. `-w` und die Vorschau (`-P`) zeigen das ungedrehte Bild.
- Das gedrehte Bild wird als PNG (schwarz auf weiss) in ein temporäres Verzeichnis geschrieben und mit `lp [--lp-options…] [-n <copies>] <datei>` gedruckt (`-n` nur bei `--copies > 1`). Das Verzeichnis wird danach immer gelöscht.
- Die Ausgabe von `lp` auf stdout (z. B. `request id is PT-12 (1 file(s))`) wird unverändert auf stdout weitergegeben (Q-65).
- `lp` nicht im `PATH` → `lp command not found`, Exit 1.
- `lp` Exit ≠ 0 → `lp command exited <n>: <Ausgabe>`, Exit 1.

### FA-LP-02 `--lp-options`
Wird wie eine Shell-Argumentliste zerlegt (Anführungszeichen, Backslash), ohne Shell aufzurufen. Leere Zeichenkette → keine Optionen. Nicht zerlegbar (offenes Anführungszeichen, Backslash am Ende) → `pt-print: invalid value for --lp-options: '<wert>'`, Exit 1 (Q-66).

---

## 9. Druckerkommunikation

Das Protokoll (FA-USB-02/03, FA-STS, FA-PRN, FA-CUT, FA-INF-01) ist für USB und Bluetooth identisch; nur der Transport unterscheidet sich (Schichten siehe NFA-12).

Für die von der Brother-Referenz abgedeckten Modelle (PT-P710BT, PT-P750W) gilt NFA-13: Wo dieses Kapitel (abgeleitet aus der C-Version) der Referenz widerspricht, gilt die Referenz. Die bekannten Widersprüche stehen in Kapitel 13 (E13, E17–E27) und werden beim Challenge entschieden.

### FA-USB-01 Gerätesuche (USB, `-U` oder ohne Transportoption)
- Alle USB-Geräte durchsuchen; erstes Gerät aus der Gerätetabelle (Anhang A) gewinnt. Eine Auswahl bei mehreren Druckern ist nicht Teil von Version 1 (FA-EXT-02, Q-19). Ausgabe auf stderr: `<Name> found on USB bus <b>, device <d>`.
- P-Lite-Modus-Geräte → Hinweis (Schalter von EL auf E bzw. PLite-Taste ~2 s), Fehler.
- `FLAG_UNSUP_RASTER` → `Unfortunately, that printer currently is unsupported (it has a different raster data transfer)`, Fehler.
- Kein Gerät → `No P-Touch printer found on USB (remember to put switch to position E)`, Exit 5.
- Interface 0; aktiven Kernel-Treiber lösen; Interface beanspruchen. Bulk-OUT-Endpunkt `0x02`, Bulk-IN `0x81`. Pakete max. 128 Bytes; Schreiben ohne Timeout; unvollständiges Schreiben ist ein Fehler.

### FA-BT-01 Bluetooth-Verbindung (`-B`)
- RFCOMM-Verbindung zur MAC-Adresse auf Kanal `-N`/`--bt-channel` (Default 1). Der Drucker muss bereits gekoppelt sein (BlueZ, Linux).
- Meldung auf stderr: `connecting to <MAC> on channel <n>`.
- Fehler → `could not connect to bluetooth device <MAC> on channel <n>: <Grund>`, Exit 5.
- Datenstrom ohne Paketgrenzen: Senden ohne 128-Byte-Limit; Lesen sammelt Bytes, bis 32 Bytes vorliegen (Timeout wie FA-USB-03).
- Kommt über Bluetooth keine Statusantwort (Timeout nach FA-USB-03), folgt nach `ptouch_getstatus() failed` der Hinweis `no status reply on bluetooth channel <n>: the printer may use another channel (option -N/--bt-channel) or another program is connected to it`, Exit 1. Ursache ist ein falscher Kanal (die Verbindung gelingt trotzdem) oder eine zweite Verbindung während eines Drucks (Gerätetests B1, B7, B10).
- Verbindung wird nach dem Druckende (FA-STS-02) bzw. beim Programmende geschlossen.

### FA-BT-02 Geräteprofil bei Bluetooth
Bluetooth liefert keine VID/PID. Flags, dpi, `max_px` und `pin_offset` kommen aus dem Eintrag `--model` der Gerätetabelle (Default `PT-P710BT`, Vergleich ohne Gross-/Kleinschreibung). Für Modelle ausser PT-P710BT: Warnung `bluetooth support for <name> is untested`. Eine automatische Erkennung des Modells ist nicht Teil von Version 1 (FA-EXT-01, Q-04).

### FA-BT-03 Automatische Kanalsuche `-N auto` (M8.1)
- Mit `-N auto` (`--bt-channel auto`, Konfiguration `bt-channel = "auto"`, Q-67) sucht das Programm den RFCOMM-Kanal selbst: Kanäle 1 bis 30 aufsteigend (Q-68). Andere Werte als eine Ganzzahl ≥ 1 oder `auto` → `invalid value for --bt-channel: '<wert>'`, Exit 1 (FA-CLI-10); in der Konfigurationsdatei `invalid value for 'bt-channel'` (FA-CFG-04). Wie bei allen globalen Optionen gewinnt die letzte Angabe.
- Je Kanal: verbinden (Meldung `connecting to <MAC> on channel <n>` wie FA-BT-01), initialisieren und Statusanfrage senden wie beim normalen Ablauf (FA-USB-02, FA-USB-03), Antwort mit dem Timeout aus FA-USB-03 (`--timeout`) abwarten; während der Suche gilt je Kanal mindestens 1 s, auch bei `--timeout 0` (Q-80); danach gilt `--timeout` wieder wie angegeben. Kommt eine gültige Statusantwort, wird die Verbindung dieses Kanals für den ganzen Ablauf weiterverwendet und auf stderr `found printer on channel <n>` gemeldet.
- Verbindung abgelehnt (`Connection refused`: kein Dienst auf dem Kanal), keine Statusantwort oder eine ungültige Antwort (Byte 0 ≠ `0x80` oder Byte 1 ≠ `0x20`, fremder Dienst): Verbindung schliessen, nächster Kanal. Jeder andere Verbindungsfehler (z. B. `Host is down`, `No route to host`, `Permission denied`) bricht die Suche sofort mit dem Fehler aus FA-BT-01 ab, Exit 5 (Q-81).
- Kein Kanal antwortet → `no status reply on any bluetooth channel (1-30): the printer may be busy or another program is connected to it`, Exit 1 (Q-82).
- Ohne `auto` gilt FA-BT-01 (fester Kanal, Default 1, Q-63).
- Tests ohne Hardware über den `BluetoothConnector`-Mock (NFA-14); Gerätetest am PT-P710BT (Kanal 2).

### FA-USB-02 Initialisierung
100 × `0x00` gefolgt von `1B 40` (ESC @), ein Paket (102 Bytes). Fehler nur als Meldung `ptouch_init() failed`, kein Abbruch.

### FA-USB-03 Status
- Senden `1B 69 53` (ESC i S); dann alle 100 ms bis zu 32 Bytes von `0x81` lesen, bis Daten kommen.
- Abbruch nach `timeout · 10` Versuchen (bei `timeout = 0` nie) → `timeout (N sec) while waiting for status response`.
- Gültig: 32 Bytes, Byte 0 = `0x80`, Byte 1 = `0x20`. Feldaufbau siehe Anhang C.
- Bandbreite in px aus Byte 10 (mm) über die Bandtabelle (Anhang B) je nach dpi (180 → `px`, 360 → `px360`, sonst Meldung `printer with N dpi not supported`), begrenzt auf `max_px`. Unbekannte Breite → `unknown tape width of Nmm, please report this.` (px = 0).
- 16 Bytes → Rohdaten ausgeben; andere Länge → `read error: got N instead of 32 bytes`; falsche Kennung → Rohdaten ausgeben, einmal nachlesen. Alle Fälle: `ptouch_getstatus() failed`, Exit 1.
- `print_width = min(Bandbreite px, max_px)`.

### FA-STS-01 Statusauswertung (neu)
Bei jeder gültigen Statusantwort wird der Statustyp (Byte 18) ausgewertet:

| Typ | Bedeutung | Verhalten |
|---|---|---|
| `00` | Antwort auf Statusanfrage | normal |
| `01` | Druck abgeschlossen | normal |
| `02` | Fehler | Fehlertext nach Tabelle unten, Exit 2 (beim ersten Status Exit 1) |
| `04` | Ausgeschaltet | `printer turned off`, Exit 2 |
| `05` | Benachrichtigung (Byte 22: `01` Deckel offen, `02` Deckel zu) | mit `--debug` ausgeben |
| `06` | Phasenwechsel | mit `--debug` ausgeben |
| sonst | | `invalid status type 0x<hh>`, Exit 2 |

Fehlertexte (erstes passendes Bit, Byte 8 dann Byte 9). Der Text zu "wrong media" enthält eine Handlungsanweisung, weil der PT-P710BT diesen Fehler erst nach dem Aus- und Einschalten verlässt, auch nicht nach `ESC @` (Gerätetest Z3/Z4, Q-37):

| Byte | Bit | Text |
|---|---|---|
| 8 | `01` | `no media` |
| 8 | `04` | `cutter jam` |
| 8 | `08` | `weak batteries` |
| 8 | `40` | `high-voltage adapter` |
| 9 | `01` | `wrong media: the tape in the printer does not match the print job; switch the printer off and on, check the tape and print again` |
| 9 | `10` | `cover open` |
| 9 | `20` | `overheating` |
| sonst | | `unknown printer error 0x<hhhh>` |

### FA-STS-02 Druckende abwarten
- Bluetooth: nach dem Finalisieren der letzten Kopie Statusmeldungen lesen, bis Typ `01` (Druck abgeschlossen) oder ein Fehler kommt; Timeout 30 s je Meldung → `timeout while waiting for printing to complete`, Exit 2.
- USB: Modelle ohne Brother-Referenz warten wie die C-Version nicht (E12, Q-07). Für Referenzmodelle siehe E22.

### FA-PRN-01 Rasterzeile kodieren
- Zeilenpuffer `max_px / 8` Bytes, alle 0.
- Druckpixel i (0 = unterste Bildzeile) setzt Bit `p = offset + i`: Byte `(Puffergrösse − 1) − p/8`, Bit `p mod 8`. Pixel ausserhalb des Puffers werden ignoriert.
- `offset = max_px/2 − Bildhöhe/2 + pin_offset`.
- Senden: Mit `FLAG_RASTER_PACKBITS`: `47 (len+1) 00 (len−1) <daten>` (ein unkomprimierter PackBits-Lauf); sonst `47 len 00 <daten>`.

### FA-PRN-02 Druckablauf (ein Bild)
Vor der ersten Seite (nach einer allfälligen Warnung zu `--margin`) stehen auf stdout die Längen der Labels und der Hinweis auf die Mindestlänge wie bei der Vorschau (FA-PRV-01, Q-98), einmal für alle Kopien; mit `--preview` nicht noch einmal. `--quiet` unterdrückt sie (Hinweis ohne Abbruch, FA-CLI-12). Nicht bei `-w` (dort `printing '<file>' requires …`, FA-OUT-02) und `-L`.
1. Bildhöhe > Bandbreite → `image is too large (WpX x HpX)` + `maximum printing width for this tape is Npx`, Abbruch.
2. Ausgabe `image size (WpX x HpX)`.
3. `FLAG_RASTER_PACKBITS` → `4D 02`.
4. Rasterstart: mit `FLAG_P700_INIT` `1B 69 61 01` und danach einen Status (32 Bytes, 1 s Timeout) verwerfen; sonst `1B 69 52 01`.
5. Referenzmodelle: `1B 69 7A` nach E18 (Q-37). Sonst: `FLAG_USE_INFO_CMD` → `1B 69 7A n1…n10`: n3 (Byte 5) = Bandbreite mm aus Status, n5…n8 (Bytes 7–10) = Anzahl Rasterzeilen (Bildlänge) little endian, n9 (Byte 11) = `0x02` bei `FLAG_D460BT_MAGIC`, sonst 0.
6. `FLAG_D460BT_MAGIC` → `1B 69 64 01 00 4D 00`.
7. `FLAG_HAS_PRECUT` und `--precut` → `1B 69 4D 40`.
8. `FLAG_D460BT_MAGIC` und chain → `1B 69 4B 00 00` (5 Bytes, wie bisher).
9. Jede Bildspalte (x = 0 … Länge−1) als Rasterzeile (FA-PRN-01).

### FA-PRN-03 Precut
Nur wirksam bei `FLAG_HAS_PRECUT`, sonst ignoriert.

### FA-PRN-04 Finalisieren
`chain` und kein `FLAG_D460BT_MAGIC` → `0C` (drucken, nicht schneiden); sonst `1A` (drucken, Vorschub, schneiden).

### FA-PRN-05 Rand `--margin` (neu, Q-39)
- Ohne `--margin` wird kein Rand-Befehl gesendet (wie C); es gilt der Default des Druckers. Gerätetest PT-P710BT: entspricht 14 Dots (2 mm) vor und nach dem Label.
- Mit `--margin <länge>` (FA-CLI-13) sendet das Programm pro Seite `1B 69 64 n1 n2` mit Rand in Dots = `round(mm · dpi / 25.4)` bzw. direkt den Wert in px (n1 + n2·256, Ref. 2.3.3, 4 "ESC i d"); bei 180 dpi 2 mm = 14 Dots, 127 mm = 900 Dots. Der Rand wirkt vor und nach dem Druckbild (Gerätetest M4) und bei `--chain` zwischen den Labels.
- Nur für Modelle mit Brother-Referenz (PT-P710BT, PT-P750W). Bei anderen Modellen: Warnung `--margin is not supported for <name>, ignored`, weiter ohne Rand-Befehl.
- `--pad` bleibt unabhängig davon weisser Bildinhalt (FA-MRK-02).
- Ein Rand unter 2 mm ist nicht möglich (V21): Mit 0 Dots druckt der PT-P710BT über den Schnitt hinaus (Gerätetest M3).

### FA-CUT `-C` / `--cut`
- **Eigenständig** (keine Druckbefehle ausser `-a`): Nach Statusabfrage weisses Bild 1 × `print_width` drucken (FA-PRN-02 ohne chain/precut), dann `1A`. Fehler → `cut failed`, Exit 2. Danach Ende. Das gilt nur beim Druck über USB oder Bluetooth (Q-93): Mit `--info` zeigt das Programm nur die Informationen, mit `-w` oder `-L` gibt es nichts aus, weil es nichts zu drucken gibt. Optionen ohne Wirkung (z. B. `--font`, `--copies`, `-M`) werden ignoriert wie Werte aus der Konfigurationsdatei.
- **Zwischen Druckbefehlen** (Q-92): `-C` ist ein reihenfolgeabhängiger Druckbefehl (FA-CLI-03) und schneidet an seiner Stelle, z. B. `pt-print -t Kabel1 -C -t Kabel2`. Die Druckbefehle zwischen zwei Schnitten bilden einen **Abschnitt**; jeder Abschnitt ist ein eigenes Label mit eigenem Bild und eigener Mittelmarke (`-M`). `-a` gilt über `-C` hinweg weiter (Q-91). Ein `-n` nach `-C` beginnt einen neuen Textblock.
  - `-C` am Anfang wirkt wie `--precut`, `-C` am Ende schneidet auch mit `--chain` (das Label wird nicht verkettet). Mehrere `-C` hintereinander zählen als ein Schnitt; Abschnitte ohne sichtbaren Inhalt (nur `-a`) entfallen.
  - Drucker (FA-OUT-03): jeder Abschnitt ist eine Seite. Referenzmodelle senden in jeder Seite Auto-Cut (`ESC i M 40`) und beenden alle Seiten ausser der letzten mit `0C` (wie `--copies`, Q-60). Modelle ohne Referenz beenden eine Seite vor einem neuen Abschnitt mit `1A` (drucken, Vorschub, schneiden), weil sie Auto-Cut nicht kennen. `--copies n` druckt die ganze Folge n-mal (Abschnitt 1, 2, 1, 2, …). `image size` und die Prüfung "image is too large" gelten je Abschnitt.
  - `-w <datei>`: bei mehr als einem Abschnitt eine Datei pro Abschnitt, `<name>-1.<endung>`, `<name>-2.<endung>` … (ohne Endung `<name>-1` …), je mit `printing '<datei>' requires X.X mm of tape`.
  - `-L`: ein `lp`-Auftrag pro Abschnitt und Kopie (ohne `-n`); die Ausgaben von `lp` werden nacheinander weitergegeben.
  - `-P`: Die Vorschau zeigt alle Abschnitte in einem Bild, mit einer Schnittmarke (FA-MRK-01) an jedem Schnitt zwischen zwei Abschnitten; es wird einmal gefragt.

### FA-INF-01 `--info`
Ausgabe (danach Exit 0):
```
printer has <dpi> dpi, maximum printing width is <max_px> px
maximum printing width for this tape is <tape_px>px
[minimum label length = <mm> mm (<px> px) (the printer feeds at least 24.5 mm of tape, margins included)]
media type = 0x<hh> (<Text>)
media width = <mm> mm
tape color = 0x<hh> (<Text>)
text color = 0x<hh> (<Text>)
error = 0x<hhhh>[ (<fehler>, …)]
```
Mit `--debug` zusätzlich die 32 Rohbytes (16 pro Zeile, `0x%02x`). Texte: Anhang D.

Die Zeile `minimum label length` (Q-97) nur für Modelle mit Mindestbandlänge in Anhang A (Q-103): Der Drucker schiebt wegen der Lage des Schneiders immer mindestens diese Länge Band aus, Ränder eingeschlossen (Brother-Referenzen 2.3.4: 24,5 mm, PT-E310BT/E560BT 24,7 mm, PT-P900-Familie 27 mm; E26, Gerätetest PT-P710BT: etwa 25 mm). Ausgabe: `minimum label length = <mm> mm (<px> px) (the printer feeds at least <Band> of tape, margins included)`. Mindestlänge des Labels in px = `round(Mindestbandlänge · dpi / 25,4)` − 2 · Rand in Dots; Rand = bei Referenzmodellen `--margin` bzw. `margin` der Konfigurationsdatei (FA-PRN-05), bei Modellen mit Flag `DM` 1 Dot (E28), sonst der Default des Druckers 14 Dots (Gerätetest PT-P710BT; Minimum der Brother-Referenzen: 2 mm bei 180 dpi, 1 mm bei 360 dpi). Bei 180 dpi und 24,5 mm ohne `--margin`: 174 − 2 · 14 = 146 px = 20,6 mm; PT-P900Wc: 383 − 2 · 14 = 355 px = 25,0 mm; PT-E560BT: 175 − 2 · 1 = 173 px = 24,4 mm. Kürzere Labels werden gedruckt, danach folgt leeres Band. Sind die Ränder allein länger als die Mindestbandlänge, entfällt die Zeile. Die Druckdaten-Mindestlänge von 4,4 mm (Ref. 2.3.4) wird nicht angezeigt.

Sind Fehlerbits gesetzt, folgen ihre Namen in Bitreihenfolge in Klammern (Q-95), z. B. `error = 0x1008 (weak batteries, cover open)`; Namen wie in FA-STS-01, `wrong media` ohne den Hinweis. Bits, die die Referenz nicht definiert, erscheinen als `unknown 0x<hhhh>`. Ohne Fehler bleibt die Zeile wie in C (`error = 0x0000`). Einen Ladezustand der Batterie liefert die Statusantwort nicht (Ref. 4 "ESC i S": nur das Bit "Weak batteries").

### FA-INF-02 `--list-supported`
Kopfzeile `Supported printers (some might have quirks)`, dann alle Gerätenamen ausser P-Lite-Einträgen, 5 Spalten tab-getrennt (Namen < 8 Zeichen erhalten einen zusätzlichen Tab), abschliessende Leerzeile.

---

## 10. Exit-Codes

| Code | Bedeutung |
|---|---|
| 0 | Erfolg (auch: nichts zu tun, Hilfe, Info) |
| 1 | Validierungsfehler; Konfigurationsdatei fehlerhaft oder nicht lesbar (FA-CFG); Status nicht lesbar oder Druckerfehler vor dem Druck; Bild/Text nicht renderbar; Vorschau abgelehnt; `lp`-Fehler |
| 2 | Finalisieren, Schneiden oder Druck fehlgeschlagen (inkl. Druckerfehler während des Drucks) |
| 5 | Drucker nicht gefunden/öffnbar, Bluetooth-Verbindung fehlgeschlagen |
| 64 | Unbekannte Option / Syntaxfehler (EX_USAGE) |

---

## 11. Dokumentation

- Meldungen und Hilfetexte sind englisch. Eine Übersetzung ist derzeit nicht vorgesehen; die `.po`-Dateien der C-Version werden nicht übernommen.
- FA-DOC-01: Man-Page und README beschreiben alle Optionen und die Konfigurationsdatei (FA-CFG) und enthalten Beispiele für: mehrzeiligen Text (FA-TXT-01a), Positionsargumente, Markdown, Bluetooth, `lp`, Konfigurationsdatei, Vorschau; mit Kapitel 5 zusätzlich Flag-Label mit Kabeldurchmesser, Rotate/Repeat, Wrap; mit M8 zusätzlich automatische Kanalsuche, `--quiet`, QR-Code und Bild als Positionsargument.

## 12. Installation

- FA-INS-01: Binary `pt-print` nach `/usr/bin`, Man-Page `pt-print.1` nach `man1`. Der Name kollidiert nicht mit der C-Version (`ptouch-print`); beide können parallel installiert sein.
- FA-INS-02: udev-Regel `20-usb-pt-print-permissions.rules`: für jede VID/PID der Gerätetabelle `MODE="0660", TAG+="uaccess"`, damit kein root nötig ist.
- FA-INS-03: Es wird keine Konfigurationsdatei installiert. Ein kommentiertes Beispiel liegt als `docs/config.example.toml` im Repository und wird im README gezeigt.
- FA-INS-04: Für Version 1 MUSS das Projekt unter **Fedora 45** (x86_64, aarch64) bauen und laufen. Andere Distributionen sind nicht gefordert (best effort). Distributionspakete (rpm/deb) sind für Version 1 nicht gefordert, eventuell später (Q-10). Laufzeit-Voraussetzung für die Default-Fonts: `google-roboto-fonts` und `google-roboto-mono-fonts` (README); ab M7 optional, weil die Fonts eingebettet sind (FA-PLT-03, Q-34).

---

## 13. Bekannte Eigenheiten der Vorlagen

Für jede Zeile ist festzulegen, ob die Rust-Version sie **übernimmt (Ü)** oder **korrigiert (K)**. Vorschlag in der letzten Spalte.

| # | Eigenheit | Vorschlag |
|---|---|---|
| E1 | Text wird immer mit 180 dpi gerendert, auch auf 360-dpi-Druckern (Label wird halb so gross) | **Entschieden** (Q-02): K, mit Drucker-dpi rendern |
| E2 | Im PNG-Modus ohne Drucker wird die Auflösung nicht gesetzt; die mm-Angabe ist dann falsch | **Entschieden** (Q-02): K: 180 dpi bzw. Render-dpi verwenden |
| E3 | Ausgabe `debug: called ptouch_get_dpi() with NULL ptdev` ohne `--debug` | **Entschieden** (Q-02): K: entfernen |
| E4 | `max_pixels=…, offset=…` wird bei jedem Druck ausgegeben | **Entschieden** (Q-02): K: nur mit `--debug` |
| E5 | Rückgabewert des Bilddrucks wird ignoriert; nach "image is too large" wird trotzdem finalisiert | **Entschieden** (Q-02): K: abbrechen, Exit 1 |
| E6 | Übersetzungen werden immer aus `/usr/share/locale` geladen, `TEXTDOMAINDIR` wird ignoriert | **Entschieden** (Q-02): Entfällt: keine Übersetzung (Kapitel 11) |
| E7 | Man-Page nennt Exit 1 für Syntaxfehler, tatsächlich 64 | **Entschieden** (Q-02): Ü (64), Doku korrigieren |
| E8 | `-a` gilt global, obwohl pro Textblock denkbar | **Entschieden** (Q-02): Ü |
| E9 | PNG kürzer als 10 Bytes: Datei-Handle wird nicht geschlossen | **Entschieden** (Q-02): K |
| E10 | Status-Lesen ohne USB-Timeout; nur die Schleife zählt Versuche | **Entschieden** (Q-02): K: USB-Timeout 100 ms je Versuch |
| E11 | Chain-Befehl D460BT sendet 5 statt 4 Bytes | **Entschieden** (Q-02): Ü (am Gerät verifiziert) |
| E12 | C wartet nach dem Druck nicht auf "Druck abgeschlossen"; der Label Maker wartet | **Entschieden** (Q-07): Ü für USB bei Modellen ohne Referenz, Warten nur bei Bluetooth (FA-STS-02); für Referenzmodelle siehe E22 |
| E13 | Bandbreiten in px unterscheiden sich: C 18 mm = 120, 12 mm = 76, 9 mm = 52; Label Maker (P710BT) 112 / 70 / 50 plus Ränder. Die Brother-Referenz (Kap. 2.3.2, 2.3.5) nennt für PT-P710BT/P750W als Druckbereich 24 / 32 / 50 / 70 / 112 / 128 Pins für 3,5 / 6 / 9 / 12 / 18 / 24 mm (Anhang F). Folge: C druckt bei Referenzmodellen über den erlaubten Druckbereich hinaus in die Randpins, da das Bild zentriert wird (FA-PRN-01): bei 18 mm 8 Pins zu viel (je 4 pro Seite), bei 12 mm 6 (je 3), bei 9 mm 2 (je 1) | **Entschieden** (Q-03): Ü, Bandtabelle der C-Version (Anhang B) für alle Modelle, auch für Referenzmodelle. Gerätetest 2026-12-04: Auf 12 mm drucken die 76 Pins sauber aufs Band (Referenzbereich 70 Pins lässt etwa 1 mm Rand); 24 mm identisch (128 Pins). 9 mm und 18 mm nicht getestet (`docs/device-tests.md`) |
| E14 | Label Maker verwendet ein eigenes, festes Protokoll für den PT-P710BT (Auto-Notify `1B 69 21 00`, Modus `1B 69 4D 40`, `1B 69 4B 08`, Rand `1B 69 64 00 00`, echte PackBits, Nullzeilen `5A`) | **Entschieden** (Q-02): Nicht als Vorlage übernommen. Für Referenzmodelle gilt die Brother-Referenz (NFA-13), die diese Befehle grossteils enthält; für andere Modelle das Protokoll nach Geräteflags (FA-PRN-02) |
| E15 | Label Maker: Labellänge mind. gleich Bandbreite; 4 px Abstand rechts | **Entschieden** (Q-02): Nicht übernommen |
| E16 | Label Maker: jeder Text wird ein eigenes Label | **Entschieden** (Q-02): Hier ein Label aus allen Jobs (C-Verhalten) |
| E17 | C sendet für den PT-P710BT (ohne Flag `P7`) `1B 69 52 01` als Rasterstart. Referenz (Kap. 2.1, 4 "ESC i a"): Umschalten in den Raster-Modus mit `1B 69 61 01`, pro Seite | **Entschieden** (Q-02): K für Referenzmodelle: `1B 69 61 01` Gerätetest R1: `1B 69 52 01` der C-Version funktioniert ebenfalls, ist aber nicht in der Referenz dokumentiert (NFA-13). |
| E18 | C sendet für PT-P710BT/P750W (ohne Flag `IC`) keinen Print-Information-Befehl; bei anderen Modellen ist n1 (Gültigkeitsflags), n2 (Medientyp) und n9 (Seite) 0 bzw. Sondercode. Referenz (Kap. 4 "ESC i z"): n1 = Gültigkeitsflags, n2 = Medientyp, n9 = 0 erste Seite / 1 weitere Seiten | **Entschieden** (Q-37): K für Referenzmodelle: pro Seite `1B 69 7A 84 <Medientyp> <Breite mm> 00 <Rasterzeilen LE> <Seite 00/01> 00`; n1 = `84` (`PI_WIDTH \| PI_RECOVER`, Beispiel der Referenz), Medientyp (Byte 11) und Breite (Byte 10) aus der Statusabfrage direkt vor dem Job. Gerätetest: Der PT-P710BT prüft die Breite unabhängig von den Flags; bei Abweichung Fehler "wrong media" mit Handlungsanweisung (FA-STS-01) |
| E19 | `--precut` sendet `1B 69 4D 40`. Laut Referenz (Kap. 4 "ESC i M") ist Bit 6 "Auto cut", einen Vorschnitt kennt die Referenz nicht | **Entschieden** (Q-36): Ü wie C. Gerätetest: Ohne `ESC i M` schneidet der PT-P710BT nach dem Label (Auto-Cut ist Default), `--precut` ändert dort also sichtbar nichts |
| E20 | `--chain` beendet mit `0C`. Referenz (Kap. 2.1, 4 "FF", "Control-Z"): `0C` beendet jede Seite ausser der letzten, `1A` immer die letzte; Kettendruck wird über `ESC i K` Bit 3 ("No chain printing") gesteuert | **Entschieden** (Q-36): Ü wie C (`0C` mit `--chain`). Bekannte Folge beim PT-P710BT (Gerätetest C5): Der Job bleibt offen, es kommt zuerst ein leeres, geschnittenes Stück von etwa 25 mm; das Label erscheint erst mit dem nächsten Job (mit längerem Rand hinten), ein langes Label kann im Text abgeschnitten werden |
| E21 | C schreibt USB-Pakete bis 128 Bytes. Referenz (Anhang A): Bulk-Endpunkte mit max. 64 Byte Paketgrösse | **Entschieden** (Q-02): Ü (der USB-Stack teilt Bulk-Transfers selbst auf); in der Transportschicht dokumentieren |
| E22 | Referenz (Kap. 1, 5): Nach dem Senden der Druckdaten darf bis zur Meldung "Printing completed" kein Befehl gesendet werden, auch keine Statusabfrage; bei mehreren Seiten wird je Seite gewartet. C wartet über USB nicht (E12) | **Entschieden** (Q-02): K für Referenzmodelle: auf allen Transporten auf Statustyp `01` warten (beantwortet damit Q-07 für diese Modelle) Gerätetest 2026-12-04: funktioniert über USB; nach "printing completed" folgt noch ein Phasenwechsel auf "empfangsbereit", der gelesen werden muss. |
| E23 | Referenz (Kap. 3, 4 "ESC i S") vermerkt, dass PT-E550W/PT-P750W die Statusabfrage nicht unterstützen; C (und `--info`) nutzt sie für alle Modelle | **Entschieden** (Q-38): Ü; PT-P750W gilt als ungetestet, bis ein Gerät verfügbar ist |
| E24 | C sendet jede Rasterzeile als einen unkomprimierten PackBits-Literal-Lauf und nie `5A`. Referenz (Kap. 4 "M", "G", "Z"): echte PackBits-Kompression und `5A` für leere Zeilen sind zulässig; der Literal-Lauf ist ebenfalls gültiges PackBits | **Entschieden** (Q-02): Ü (bytegleich zur C-Version); echte Kompression KANN später ergänzt werden |
| E25 | C sendet keinen Rand (`ESC i d`); Referenz (Kap. 2.1, 2.3.3): Rand 14…900 Dots bei 180 dpi (2 mm…127 mm) | **Entschieden** (Q-39): Ü (kein Rand-Befehl, Default des Druckers = 14 Dots); neue Option `--margin <mm>` (FA-PRN-05) |
| E26 | `--cut` (FA-CUT) druckt eine einzige Rasterzeile. Referenz (Kap. 2.3.4): Mindestlänge 31 Dots (4,4 mm) bei 180 dpi, Höchstlänge 7086 Dots (1000 mm; Schrumpfschlauch 3543) | **Entschieden** (Q-40): Ü wie C, kein Auffüllen, keine Längenprüfung. Gerätetest: Labels unter 31 Rasterzeilen und `--cut` mit einer leeren Zeile werden ohne Fehler gedruckt; der Drucker schiebt selbst mindestens etwa 25 mm vor |
| E27 | C sendet keinen Befehl "Switch automatic status notification" (`1B 69 21 n`); der Label Maker sendet `1B 69 21 00` (E14). Referenz (Kap. 4 "ESC i !"): nur PT-P710BT, `00` = Status automatisch melden (Default), `01` = nicht melden. Das Warten auf "Printing completed" (FA-STS-02, E22) setzt die automatische Meldung voraus | **Entschieden** (Q-02): K für PT-P710BT: `1B 69 21 00` pro Seite senden, damit der Default nicht vom Gerätezustand abhängt; nicht für PT-P750W |
| E28 | Flag `DM` (PT-D410, PT-D460BT, PT-D610BT, PT-E310BT, PT-E560BT): C sendet `1B 69 64 01 00 4D 00` ("n3 must be 0x4D") und im Print-Information-Befehl n9 = `02`. Laut Referenz PT-E310BT/E510/E560BT (Kap. 2.1, 5) ist das `ESC i d 01 00` (Rand 1 Dot, unter dem dokumentierten Minimum von 14 Dots) gefolgt von `4D 00` (Kompression aus); n9 = `02` bedeutet "letzte Seite" (bei Jobs mit einer Seite immer `02`); `1B 69 4B 00` für `--chain` ist `ESC i K` ohne gesetzte Bits (Kettendruck) | **Entschieden** (Q-102): Ü, Bytefolge wie C (Q-100: keine Referenz-Profile für diese Modelle); die Bedeutung ist hier und in `docs/brother-references.md` dokumentiert |

---

## 14. Nichtfunktionale Anforderungen

### NFA-01 Kompatibilität
- Gleiche Optionen, Aliase, Abkürzungen, Validierungen und Exit-Codes wie oben (Ausnahmen nur gemäss Kapitel 13).
- **Meldungstexte** dürfen gegenüber der C-Version verbessert werden (Q-08): klarer, einheitlich formuliert, mit Kontext (z. B. Dateiname, Option, erwarteter Wert). Massgeblich sind die Texte dieser Spezifikation; heute sind es weitgehend die Texte der C-Version. Verbesserte Texte werden zuerst hier nachgeführt, danach implementiert und getestet; Tests prüfen weiterhin exakt gegen die Spezifikation. README und Man-Page weisen darauf hin, dass Skripte sich auf Exit-Codes verlassen sollen, nicht auf Meldungstexte.
- Bewusste Abweichungen von der C-Version: Default-Font `Roboto` statt `DejaVuSans` und eigene Syntax für Stile (FA-TXT-03), Programmname `pt-print` (statt `ptouch-print` in `--version` und Meldungen), verbesserte Meldungstexte (siehe oben), Positionsargumente als Text (FA-CLI-01), Konfigurationsdatei (FA-CFG), keine Übersetzung (Kapitel 11), Markdown nach CommonMark mit Inline-Code und `--code-font` (Kapitel 4; Grenzfälle wie `5*3*2`, Escapes und Bildpfade verhalten sich anders als in C); strenge Zahlen und `-a` mit unbekanntem Wert als Fehler statt `strtol` und stiller Korrekturen (FA-CLI-02, Q-96).
- Pixelgleichheit mit libgd ist **nicht** gefordert (anderer Rasterizer); gefordert ist gleiche Geometrie im Rahmen von ±1 px bei Layoutformeln und identische Bytefolgen im Druckerprotokoll für gleiche Bilder. Ausnahme: Für Modelle, die von der Brother-Referenz abgedeckt sind, ist die Referenz massgeblich (NFA-13); entschiedene Abweichungen von der C-Version stehen in Kapitel 13.

### NFA-02 Automatische Tests
- Jede FA-ID MUSS durch mindestens einen automatischen Test abgedeckt sein; Testnamen oder Kommentare referenzieren die ID.
- **Unit-Tests** (`#[cfg(test)]`): Markdown (Neutralisieren der Block-Syntax, Abbildung auf Abschnitte, Beispiele aus FA-MD-01…07, die Beispiele der CommonMark-0.31-Spezifikation zu Backslash-Escapes, Entities, Code Spans, Emphasis, Links und Images, soweit sie in einer Zeile liegen, als tabellengetriebene Tests), Fontgrössen-Suche (mit Mess-Trait), Konfigurationsdatei (Parsen, Vorrang, Fehler), Schwarzweiss-Umwandlung, Rasterkodierung, Bandtabellen, Status-Parsing und -Fehlertexte, Statustexte; mit Kapitel 5 zusätzlich Word-Wrap, Flag-Geometrie, Längenumrechnung.
- **Property-Tests** (`proptest`): Parser stürzt bei beliebigem UTF-8 nicht ab; Escapes sind idempotent; Rasterkodierung setzt genau so viele Bits wie schwarze Pixel im Druckbereich; mit Kapitel 5: Word-Wrap verliert keine Wörter und hält `maxlen` ein, wo möglich; PackBits nach NFA-14.
- **Protokolltests**: ausschliesslich gegen den `MockTransport` (NFA-14); Bytestrom als Snapshot je Geräteflag-Kombination bzw. Referenzprofil (FA-USB-02/03, FA-STS, FA-PRN-*, FA-CUT), zusätzlich die Testvektoren aus NFA-13.
- **Golden-Images** für das Rendering (NFA-14): erzeugte Bilder für repräsentative Jobs, mit Kapitel 5 inkl. `-W`, `-r`, `-R`, `-F`; Testfonts Roboto (Apache-2.0) und Roboto Mono (OFL-1.1; Q-11, Q-45) im Repo mitliefern (`tests/fonts/` mit Lizenzdatei), damit Tests systemunabhängig sind.
- **CLI-Tests**: überwiegend in-process mit dem `CliRunner` (NFA-14), wenige End-to-End-Tests des Binaries mit `assert_cmd`: alle Validierungen V1–V13, V21, V22 (mit Kapitel 5 zusätzlich V14–V20) und FA-CFG-04, Positionsargumente, Konfigurationsdatei mit Vorrang der Kommandozeile, Exit-Codes, `--help`, `--list-supported`, PNG-Ausgabe mit `--force-tape-width`, Drucken über `MockTransport`, `-L` mit Mock-`lp`, Vorschau mit simulierter Eingabe.
- **Hardware-Tests** optional, mit `#[ignore]` markiert, manuell auszuführen; sie sind die einzigen Tests mit echtem Transport.
- CI (z. B. GitHub Actions) führt bei jedem Push aus: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, Coverage mit `cargo llvm-cov` (Ziel ≥ 80 % Zeilen ohne USB-Backend).

### NFA-03 Best Practices
- Stabile Rust-Edition, festgelegte MSRV in `Cargo.toml` (`rust-version`): für Version 1 die Rust-Version, die Fedora 45 ausliefert (Q-10, FA-INS-04). CI prüft den Build zusätzlich mit der MSRV.
- Kein `unsafe` im eigenen Code. Einzige Ausnahme: das Windows-USB-Modul aus FA-PLT-01 (Q-31, ab M7). Dafür wird der Workspace-Lint `unsafe_code` von `forbid` auf `deny` gesenkt und nur in diesem Modul mit `#[allow(unsafe_code)]` erlaubt; jede `unsafe`-Stelle trägt einen `// SAFETY:`-Kommentar.
- Keine `unwrap()`/`expect()` ausserhalb von Tests; Fehler als Typen mit `thiserror` in der Bibliothek, `anyhow` nur im Binary.
- Logging über `log` + `env_logger` (bzw. `tracing`); `--debug` setzt Level `debug`. Nutzerausgaben bleiben `println!`/`eprintln!` mit den spezifizierten Texten.
- Abhängigkeiten mit `cargo deny` (Lizenzen, Advisories) prüfen; Lizenz des Projekts bleibt GPL-3.0.
- Dokumentation: `///` für öffentliche API, README mit Build/Test, Man-Page weiterhin ausgeliefert (z. B. erzeugt mit `clap_mangen`).
- Versionsnummer aus `git describe` (z. B. `vergen` oder `build.rs`).

### NFA-04 Bibliotheken verwenden
Vorschlag; jede Abhängigkeit muss die Kriterien aus NFA-11 erfüllen, Alternativen sind zulässig, wenn sie die Anforderungen besser erfüllen. Ergebnis der Prüfung vom 2026-12-04 und vorgeschlagene Ersatz-Crates: `docs/dependencies.md` (Q-46).

| Zweck | Crate |
|---|---|
| CLI-Parsing, Hilfe, Abkürzungen (`infer_long_args`), Reihenfolge der Druckbefehle inkl. Positionsargumente (`ArgMatches::indices_of`) | `clap` (derive + builder wo nötig) |
| USB | `nusb` (`rusb` verworfen, Q-46) |
| Bluetooth RFCOMM (BlueZ) | `bluer` (Feature `rfcomm`); Ausnahme von NFA-11 (Releases) per ADR, Q-46 |
| `lp`-Optionen zerlegen | `shlex` |
| Vorschau im Standardbetrachter | `opener` |
| Temporäre Dateien | `tempfile` |
| PNG lesen/schreiben, Resampling | `image` |
| Font finden (Familie und Stil nach FA-TXT-03) | `fontique` (plattformübergreifend: fontconfig, DirectWrite, Core Text); Stil-Syntax selbst geparst (Q-46). Doppelte `read-fonts`-Version wegen `swash` per Ausnahme in `deny.toml`, bis `swash` nachzieht |
| Glyphen rendern/messen | `swash` (`ab_glyph`, `fontdue` verworfen: `ttf-parser` unmaintained, Q-46) |
| Markdown (FA-MD) | keine Bibliothek: eigener Inline-Parser (FA-MD-01, Q-48). `comrak` und `pulldown-cmark` verworfen (Abhängigkeit für einen kleinen, fest umrissenen Umfang; `pulldown-cmark` ohne `++`). |
| Konfigurationsdatei lesen (FA-CFG) | `toml` + `serde` (mit `deny_unknown_fields`) |
| Konfigurationsverzeichnis je Plattform | `etcetera` (XDG unter Linux, FA-PLT-05; `directories` archiviert) |
| Fehler | `thiserror`, `anyhow` |
| Tests | `assert_cmd`, `predicates`, `tempfile`, `insta`, `proptest` |

### NFA-05 Clean Code
- Schichten, Crates und Abhängigkeitsregeln: siehe NFA-12.
- Ein Modul pro Verantwortung innerhalb der Schichten, z. B. `render::{text, markdown, layout::{wrap, rotate, flag}, image, marks, compose, png}`, `protocol::{device, tape, status, command, raster, packbits, session}`, `core::{request, config, validate, usecase::{print, cut, info}, output::{png, printer, lp}}`, `cli::{args, config_file, map, messages, preview, exit}`.
- Reine Funktionen für Layout und Kodierung (Eingabe → Ausgabe, ohne I/O), damit sie direkt testbar sind; I/O nur an den Rändern (Datei, USB, stdout).
- Konfigurationswerte (Default-Font, 180 dpi, Markerlänge 1 mm, max. 4 Zeilen, Schwellwert 128, Wrap-Faktor 0.8, Flag-Anteil 10 %, Faltmarken 2 px / 12,5 %) als benannte Konstanten.
- Gerätetabelle und Bandtabelle als deklarative, typisierte Daten (`const`-Arrays mit `bitflags` für Geräteflags).
- Kleine Funktionen mit sprechenden Namen; keine globalen veränderlichen Zustände (die C-Version nutzt globale `arguments`/`jobs`).
- Erweiterbarkeit: Neue Job-Arten (z. B. Barcode, QR-Code aus Kapitel 15) werden über ein gemeinsames Trait/Enum für "Segment rendern" ergänzt, ohne bestehende Module zu ändern.
- Portierbarkeit (Vorbereitung für Kapitel 18): Plattformabhängiges (USB-Treiber-Handling, Bluetooth, Font-Suche, `lp`, Installationspfade) liegt hinter Traits bzw. in eigenen Modulen mit `#[cfg(target_os = …)]`. Rendering, Job-Modell, Protokoll und Kernlogik sind plattformunabhängig. Linux-spezifische Crates (z. B. `bluer`) nur als plattformspezifische Abhängigkeit (`[target.'cfg(target_os = "linux")'.dependencies]`) der Transportschicht.

### NFA-06 Dokumentation von Architektur und Konzepten
- `docs/architecture.md` MUSS vorhanden sein und aktuell gehalten werden. Gliederung angelehnt an arc42 (kompakt):
  1. Ziele und Rahmenbedingungen (Verweis auf diese Spezifikation)
  2. Kontext: Benutzer, Shell, Drucker (USB/Bluetooth), CUPS/`lp`, fontconfig, Bildbetrachter
  3. Bausteine: Schichten und Crates (NFA-12) mit Verantwortung, öffentlicher API und Abhängigkeitsrichtung; Module je Crate
  4. Laufzeitsicht: Ablauf Drucken über USB, Bluetooth, `lp`, PNG; `--cut`; `--info`
  5. Querschnittliche Konzepte: Koordinatensystem und Render-dpi, Job- und Segmentmodell, Layout-Modi, Markdown-Parser, Schwarzweiss-Umwandlung, Rasterkodierung, `Transport`-Trait, Protokollprofile (Referenz vs. Geräteflags, NFA-13), Statusauswertung, Konfigurationsdatei und Vorrang (FA-CFG), Fehlerbehandlung und Exit-Codes, Ereignisse/Logging vs. Nutzerausgaben, Teststrategie
  6. Architekturentscheidungen (Verweise auf ADRs)
  7. Risiken und technische Schulden
- Diagramme als Mermaid im Markdown (keine Binärdateien).
- Wesentliche Entscheidungen als ADR unter `docs/adr/NNNN-title.md` (englisch, Format MADR: Kontext, Optionen, Entscheidung, Konsequenzen). Mindestens: Schichtenschnitt und Crate-Aufteilung (NFA-12), Protokoll nach Brother-Referenz und Umgang mit nicht abgedeckten Modellen (NFA-13), Entscheidungen zu E1–E27, Markdown-Parser als Eigenbau (Begründung gegenüber `comrak` und `pulldown-cmark`, Q-48), Font-Rendering-Crate, Bluetooth-Crate, CLI-Kompatibilität mit argp, Format und Ort der Konfigurationsdatei.
- Änderungen an Architektur oder Konzepten werden im selben Commit/PR in der Doku nachgezogen.
- Öffentliche API der Bibliothek ist mit `///` dokumentiert; `cargo doc` läuft ohne Warnungen (`#![warn(missing_docs)]`).

### NFA-07 README.md
`README.md` (Englisch, da öffentliche Zielgruppe wie bei beiden Vorlagen) MUSS mindestens enthalten:
- **About**: Zweck, Herkunft (Rust-Neuimplementierung von `ptouch-print` und `pt-p710bt-label-maker`), kein CUPS-Treiber nötig.
- **Features**: Text (mehrzeilig, Markdown, als Option oder Positionsargument), Bilder, Markierungen, Layout-Modi (sobald umgesetzt), USB/Bluetooth/`lp`, PNG-Ausgabe, Vorschau, Konfigurationsdatei.
- **Supported printers**: aus der Gerätetabelle generiert bzw. Ausgabe von `--list-supported`; Hinweis, dass nur der PT-P710BT am Gerät getestet ist; Hinweis auf P-Lite-Modus (Schalter auf E).
- **Configuration**: Ort der Datei, alle Schlüssel, Beispiel (`docs/config.example.toml`), Vorrang der Kommandozeile, `--no-<schalter>`.
- **Installation**: Laufzeit- und Build-Abhängigkeiten für Fedora 45 (nach NFA-15: BlueZ für Bluetooth, CUPS für `-L`, Fonts; Paketnamen für Debian/Ubuntu ohne Gewähr), `cargo install`, Bauen aus dem Quellcode, Installation von Binary, Man-Page und udev-Regeln (systemweit und benutzerlokal mit `PATH`/`MANPATH`).
- **USB-Zugriff**: udev-Regel; Problem mit dem Kernel-Treiber `usblp` und Lösungen (automatisches Lösen durch das Programm, `rmmod usblp`, udev-Regel zum Unbind).
- **Bluetooth**: Koppeln mit `bluetoothctl` (scan, pair), Kanal (`-N`), Adresse in der Konfigurationsdatei hinterlegen.
- **Usage**: Beispiele wie in den Vorlagen, u. a. `--info`, PNG erzeugen und prüfen, Bild drucken, mehrere Bilder mit `--pad` in einem Druck (Bandverlust von ca. 20–30 mm am Anfang jedes Drucks wegen Abstand Schneider–Druckkopf), Text als Positionsargument, mehrzeiliger Text inkl. `$'foo\nbar'` (FA-TXT-01a), Markdown, `lp` zum Layout-Test, `--chain` + `--cut`; mit Kapitel 5 Flag-Label mit Kabeldurchmesser, Rotate/Repeat, Wrap.
- **Options**: Übersicht (aus `--help` generiert, nicht von Hand gepflegt).
- **Exit codes**, **Troubleshooting** (z. B. kein Zugriff auf das USB-Gerät, Drucker nicht gefunden, Bluetooth-Verbindung schlägt fehl, Font nicht gefunden).
- **Development**: Bauen, Tests, Lint, Coverage, Hardware-Tests (`--ignored`), Verweis auf `docs/`.
- **License und Credits**: Lizenz des Projekts (GPL-3.0); Nennung der Vorlagen und Autoren (ptouch-print: Dominic Radermacher, GPL-3.0; pt-p710bt-label-maker: CC BY 4.0, Namensnennung erforderlich; pil_autowrap).
- Beispiele im README werden als Test ausgeführt, soweit ohne Drucker möglich (z. B. mit `--force-tape-width -w`), damit sie nicht veralten.

### NFA-08 Anweisungen für Claude (`AGENTS.md`, `CLAUDE.md`)
- **`AGENTS.md`** im Wurzelverzeichnis MUSS vorhanden sein und **gepflegt** werden. Es enthält die Anweisungen für KI-Agenten, englisch, kurz und aktuell:
  - Projektüberblick in wenigen Sätzen; Verweis auf `docs/spezifikation.md` (fachliche Quelle der Wahrheit), `docs/architecture.md`, `docs/code-style.md` und `docs/dependencies.md`.
  - Workspace-Struktur: Crates und ihre Verantwortung (NFA-12), wo Tests, Fixtures und Goldens liegen.
  - Befehle: Build, Test, einzelner Test, Lint (`cargo fmt`, `cargo clippy -- -D warnings`), Coverage, Snapshot-Review (`cargo insta review`).
  - Konventionen: kein `unsafe`, kein `unwrap`/`expect` ausserhalb von Tests, Fehlertypen mit `thiserror`, Nutzermeldungen exakt wie spezifiziert, Tests referenzieren FA-IDs, neue Abhängigkeiten nur nach Prüfung gemäss NFA-11 und mit ADR; vor eigener Implementierung nach einer passenden Bibliothek suchen (Ausnahmen: NFA-11); keine neuen Laufzeit-Abhängigkeiten ausserhalb der Allowlist aus NFA-15. Nur `docs/spezifikation.md` ist deutsch (de-CH); alle anderen Dokumente, Datei- und Verzeichnisnamen, Code-Kommentare und Commit-Messages englisch.
  - Architektur: Schichtenregeln aus NFA-12 (Logik nie in der CLI, keine Ausgaben/`exit` in Bibliotheken); Protokolldetails nur aus der Brother-Referenz mit Abschnittsverweis (NFA-13), nie aus dem Gedächtnis.
  - Regeln für Änderungen: bei Verhaltensänderung zuerst Spezifikation anpassen, dann Tests, dann Code; Doku (Architektur, README, Man-Page, `AGENTS.md`) im selben Schritt nachziehen.
  - Hinweise ohne Hardware: PNG-Ausgabe mit `--force-tape-width`, `MockTransport` mit Status-Fixtures, `CliRunner` (NFA-14). Testgerät ist der PT-P710BT; Hardware-Tests nur nach Rückfrage.
- **Pflege**: Ändern sich Befehle, Struktur, Konventionen oder Regeln, wird `AGENTS.md` im selben Commit/PR angepasst. Die PR-Checkliste (NFA-10) enthält den Punkt "`AGENTS.md` aktuell". `AGENTS.md` verweist auf die Dokumente unter `docs/` statt Regeln zu duplizieren.
- **`CLAUDE.md`** im Wurzelverzeichnis importiert `AGENTS.md` (`@AGENTS.md`) und enthält nur Claude-spezifische Ergänzungen, z. B. Hinweise zu Werkzeugen und Berechtigungen. Projektweite Einstellungen für Claude Code (z. B. erlaubte Befehle wie `cargo test`) liegen in `.claude/settings.json` (eingecheckt); persönliche Einstellungen in `.claude/settings.local.json` (nicht eingecheckt).
- Bereichsspezifische Anweisungen KANN es als `CLAUDE.md` in Unterverzeichnissen geben (z. B. im Protokoll-Crate oder unter `tests/`); Claude lädt sie, wenn dort gearbeitet wird.
- Der Spezifikations-Challenge (NFA-09) KANN als wiederverwendbarer Slash-Command unter `.claude/commands/spec-challenge.md` abgelegt werden.

### NFA-09 Vorgehen: Spezifikation challengen vor der Umsetzung
- Vor Beginn der Umsetzung (und vor jedem Meilenstein für dessen Kapitel) wird die Spezifikation **gechallenged**, um implizites Wissen und Widersprüche aufzudecken.
- Ablauf:
  1. Ein Reviewer (Mensch oder Claude Code) geht die Spezifikation kapitelweise durch und stellt gezielte Fragen: Mehrdeutigkeiten, fehlende Fehlerfälle, Grenzwerte, Wechselwirkungen von Optionen, nicht testbare Formulierungen, Annahmen über Hardware und Umgebung.
  2. Fragen werden im Katalog (Kapitel 16) mit ID `Q-nn` erfasst, Status `offen`/`beantwortet`/`verworfen`.
  3. Antworten fliessen in die betroffenen Anforderungen ein; grössere Entscheidungen zusätzlich als ADR. Die Frage verweist auf die geänderte Stelle.
  4. Entscheidungen zu E1–E27 werden in Kapitel 13 von "Vorschlag" auf "Entschieden" gesetzt.
- Abnahmekriterium: Mit der Umsetzung eines Meilensteins wird erst begonnen, wenn keine Frage zu dessen Kapiteln `offen` ist.
- Umsetzung in Meilensteinen, jeweils testgetrieben und mit Doku-Update:
  - **M1** Gerüst mit den Schicht-Crates und Architekturtests (NFA-12), Testinfrastruktur (`MockTransport`, `MockDiscovery`, `MockClock`, Status-Fixtures, Golden-/Snapshot-Helfer, `CliRunner`; NFA-14), CI, Doku-Skelett (README, Architektur, Code-Style, Abhängigkeiten, `AGENTS.md`, `CLAUDE.md`), Prüfung der vorgeschlagenen Crates nach NFA-11, CLI mit allen Validierungen der Version 1 und Positionsargumenten (Syntax in der CLI, Regeln im Kern)
  - **M2** Text, Bilder, Markierungen, Zusammensetzen, PNG-Ausgabe
  - **M3** Protokollschicht nach NFA-13 und USB-Transport, zuerst Referenzprofil PT-P710BT (am Gerät verifiziert), danach Geräteflags für die übrigen Modelle; `--info`, `--cut`, `--list-supported`
  - **M4** Markdown
  - **M5** Bluetooth (PT-P710BT), Statusauswertung, Druckende abwarten
  - **M6** Konfigurationsdatei (FA-CFG), `lp`, Vorschau, Man-Page, Paketierung
  - **M7** CLI unter Windows und macOS (Kapitel 18 ohne GUI: FA-PLT-01…06 soweit die CLI betroffen ist, NFA-PLT-01)
  - **M8** Erweiterungen; die Teilschritte werden einzeln gechallenged, umgesetzt und committet, in dieser Reihenfolge:
    - **M8.1** automatische Suche des Bluetooth-Kanals mit eigener Option (FA-BT-03)
    - **M8.2** Markdown vereinfachen: nur die nötige Inline-Funktionalität, keine Block-Syntax und kein Neutralisieren, schlankerer Code (FA-MD-08)
    - **M8.3** ruhiger Modus `--quiet` (FA-CLI-12)
    - **M8.4** QR-Codes (FA-QR-01)
    - **M8.5** Bilder als Positionsargumente (FA-CLI-01, Q-44)
  - **später** Layout-Modi (Kapitel 5: `--maxlen-*`, `-W`, `-r`, `-R`, `-F`), Barcodes (FA-BC-01), grafische Oberfläche auf allen Plattformen (Kapitel 17, 18), weitere Erweiterungen (Kapitel 19)

### NFA-10 Code-Style und Projektregeln
- `docs/code-style.md` MUSS die im Projekt geltenden Regeln beschreiben, jeweils mit kurzer Begründung und Verweis, wo sie automatisch geprüft werden:
  - **Code-Stil**: `rustfmt.toml`, Lints zentral in `Cargo.toml` (`[workspace.lints]`, z. B. ausgewählte `clippy::pedantic`), Benennung, Modulstruktur, Sichtbarkeit (`pub(crate)` vor `pub`).
  - **Fehlerbehandlung und Logging**: Fehlertypen, Kontext, Exit-Codes, Trennung Log vs. Nutzerausgabe, kein `unwrap`/`expect`/`panic!` im Produktivcode.
  - **Tests**: testgetrieben, Testnamen mit FA-ID, Arten und Werkzeuge nach NFA-14 (Unit, Property, Golden-Images, Bytestrom-Snapshots, `CliRunner`, Hardware), Umgang mit Snapshots und Goldens (`cargo insta review`), Testdaten, Status-Fixtures und Fonts.
  - **Dokumentation**: `///` mit Beispielen, Doku im selben PR wie der Code, ADR-Pflicht.
  - **Abhängigkeiten**: Verweis auf NFA-11 und `docs/dependencies.md`.
  - **Git und Reviews**: Conventional Commits, kleine PRs, PR-Checkliste (Tests, Doku, Spezifikation, `AGENTS.md`, Changelog), CI muss grün sein, kein Force-Push auf `main`.
  - **Versionierung und Releases**: SemVer, `CHANGELOG.md` nach "Keep a Changelog", Release-Ablauf.
  - **Sicherheit**: `cargo deny` (Advisories, Lizenzen, Quellen), keine Geheimnisse im Repo, Umgang mit externen Eingaben (Pfade, `lp`-Optionen ohne Shell).
- Regeln, die automatisch prüfbar sind, MÜSSEN in CI geprüft werden (fmt, clippy, deny, Tests, Doku-Build). Optional lokal per Pre-Commit-Hook.
- `AGENTS.md` verweist auf dieses Dokument statt Regeln zu duplizieren.
- Änderungen an den Regeln erfolgen per PR mit Begründung.

### NFA-11 Auswahl und Pflege von Abhängigkeiten
- **Bibliothek vor Eigenbau**: Gibt es für eine Funktionalität eine gepflegte Bibliothek, die die Anforderungen erfüllt, MUSS sie verwendet werden. Eigene Implementierung nur, wenn keine Bibliothek die Anforderungen oder die Qualitätskriterien erfüllt; die Begründung steht in einem ADR. Anforderungen dürfen angepasst werden, damit eine Bibliothek passt. Bewusst als Eigenbau festgelegt: der Markdown-Parser (FA-MD-01, Q-48). Eigenbau ist ausserdem zulässig, wenn eine Bibliothek gegen NFA-15 verstösst.
- **Nur Open Source**: Erlaubt sind ausschliesslich Abhängigkeiten unter einer OSI-anerkannten Open-Source-Lizenz, die mit GPL-3.0 vereinbar ist (z. B. MIT, Apache-2.0, BSD-2/3-Clause, ISC, Zlib, MPL-2.0, LGPL, GPL-3.0, Unicode-3.0). Nicht erlaubt: proprietäre, "source-available" (z. B. BSL, SSPL, Commons Clause) oder lizenzlose Pakete. Gilt auch für transitive Abhängigkeiten und mitgelieferte Daten (z. B. Fonts).
- **Qualitätskriterien** (alle müssen erfüllt sein; Ausnahmen nur mit ADR):

| Kriterium | Mindestanforderung |
|---|---|
| Gepflegt | Repository nicht archiviert oder als veraltet markiert; letzter Commit ≤ 6 Monate; Issues/PRs werden bearbeitet |
| Regelmässige Updates | Letztes Release ≤ 12 Monate; mindestens 2 Releases in den letzten 24 Monaten; kompatibel mit aktueller stabiler Rust-Version und der MSRV |
| Verbreitung | ≥ 100 GitHub-Stars **oder** ≥ 100 000 Downloads auf crates.io; Ausnahme für offizielle Bindings eines Projekts (z. B. `bluer` von BlueZ) |
| Sicherheit | Keine offene RustSec-Advisory (`cargo deny check advisories`) |
| Qualität | Dokumentation auf docs.rs, Tests und CI im Repository, überschaubare transitive Abhängigkeiten |
| Herkunft | Nur von crates.io, keine Git- oder Pfad-Abhängigkeiten |

- **Dokumentation der Prüfung**: `docs/dependencies.md` führt für jede direkte Abhängigkeit: Zweck, Version, Lizenz, Repository, Stars, Downloads, letztes Release, Prüfdatum, Ergebnis, ggf. ADR. Geprüfte, aber verworfene Kandidaten werden mit Grund aufgeführt.
- **Durchsetzung**: `deny.toml` mit Lizenz-Allowlist, Advisories, `sources` (nur crates.io) und Verbot doppelter Major-Versionen wo möglich; Prüfung in CI.
  - Advisories: Sicherheitslücken, "unmaintained" und "unsound" für alle Crates inkl. transitiver als Fehler (`unmaintained = "all"`, `unsound = "all"`; der Default von `cargo deny` meldet "unmaintained" nur für direkte Abhängigkeiten, getestet mit 0.22.3 an `ttf-parser` über `ab_glyph`); zurückgezogene Versionen als Fehler (`yanked = "deny"`). Ausnahmen nur in `deny.toml` mit Kommentar, Advisory-ID und Verweis auf ein ADR.
  - CI führt `cargo deny check` bei jedem Push/PR **und zeitgesteuert täglich** auf dem Hauptbranch aus, weil neue Advisories ohne Codeänderung erscheinen. Lokal: `cargo deny check` vor jedem Commit, der `Cargo.toml` oder `Cargo.lock` ändert.
  - Grenze: Erkannt wird nur, was in der RustSec-Datenbank steht. Nicht mehr gepflegte Crates ohne Advisory (z. B. `rusb`, Prüfung 2026-12-04) findet nur die regelmässige Prüfung nach den Kriterien oben.
- **Pflege**: Automatische Update-PRs (Dependabot oder Renovate); `Cargo.lock` wird eingecheckt; die Kriterien werden zu jedem Meilenstein und vor jedem Release neu geprüft und in `docs/dependencies.md` aktualisiert. Fällt eine Abhängigkeit durch, wird Ersatz oder Eigenbau per ADR entschieden.
- **Sparsamkeit**: Nur benötigte Features aktivieren (`default-features = false`, wo sinnvoll); keine zwei Crates für denselben Zweck. Laufzeit-Abhängigkeiten: NFA-15.

### NFA-12 Schichtenarchitektur und Trennung Kernlogik/CLI
Die gesamte fachliche Logik MUSS ohne CLI nutzbar und testbar sein. Die CLI ist ein dünner Adapter; dieselbe Kernlogik nutzt später die GUI (Kapitel 17).

**Schichten** (je ein Crate im Cargo-Workspace; Abhängigkeiten nur von oben nach unten):

```mermaid
flowchart TD
    CLI["pt-print (CLI, Binary)"] --> CORE
    GUI["pt-print-gui (GUI, später)"] -.-> CORE
    CORE["pt-print-core (Kernlogik / Anwendungsfälle)"] --> RENDER
    CORE --> PROTO
    PROTO["pt-print-protocol (Brother-Raster-Protokoll)"] --> TRANS
    RENDER["pt-print-render (Rendering)"]
    TRANS["pt-print-transport (USB, Bluetooth)"]
```

| Schicht / Crate | Verantwortung | Enthält NICHT |
|---|---|---|
| **Transport** `pt-print-transport` | Bytestrom zum Drucker öffnen, schreiben, mit Timeout lesen, schliessen. Trait `Transport`; Implementierungen USB (`nusb`: Gerät nach VID/PID bzw. Bus/Adresse öffnen, Kernel-Treiber lösen (Linux), Interface beanspruchen, Bulk-Endpunkte, Aufteilung in Pakete), Bluetooth RFCOMM (`bluer`, Linux), später serieller Port (FA-PLT-02), `MockTransport` (Feature `testing`, NFA-14). USB-Aufzählung hinter Trait `DeviceDiscovery`, liefert nur VID/PID/Bus/Adresse. Typisierter `TransportError` (nicht gefunden, Zugriff verweigert, Timeout, getrennt, I/O). Plattformcode per `cfg`; Features `usb`, `bluetooth`. | Brother-Befehle, Statusgrösse/-format, Gerätetabelle, Bilder |
| **Protokoll** `pt-print-protocol` | Brother-Raster-Protokoll nach NFA-13: Geräte- und Bandtabelle, Protokollprofile (Referenz bzw. Geräteflags), typisierte Befehle (Invalidate, Initialize, Raster-Modus, Auto-Status, Print-Info, Mode/Advanced-Mode/Margin/Compression, Raster `G`/`Z`, Print/Feed) als reine Funktionen → Bytes, TIFF-PackBits, Rasterkodierung, Statusabfrage und -parsing (32 Bytes, Fehlerbits, Statustypen, Phasen), Ablaufsteuerung einer Druck-Session über `&mut dyn Transport` (Init → Status → Seiten → Druckende abwarten). Eingabe: ein schlankes 1-Bit-Rasterbild-Typ/Trait, das dieses Crate selbst definiert. Zeit (Polling, Timeouts) über ein injizierbares `Clock`-Trait. | Rendering, Fonts, PNG, Kommandozeile, Nutzertexte |
| **Render** `pt-print-render` | Job- und Segmentmodell, Text, Markdown, Layout-Modi, Bilder, Markierungen, Zusammensetzen zu einem 1-Bit-Bild, PNG lesen/schreiben. Eingaben: Jobs, `print_width`, Render-dpi, Font-Quelle über Trait `FontProvider` (Plattform-Suche bzw. eingebetteter Testfont). | Drucker, Protokoll, Transport, Kommandozeile |
| **Kern** `pt-print-core` | Anwendungsfälle als Bibliotheks-API: Drucken, nur Rendern (PNG/Vorschau), Schneiden, Info, unterstützte Drucker. Modell `LabelRequest` (Jobs, globale Optionen, Ziel: USB / Bluetooth / `lp` / PNG). Alle fachlichen Regeln, insb. die Kombinationsprüfungen V1–V13, V21, V22 (mit Kapitel 5 zusätzlich V14–V20) als typisierte `ValidationError`. Konfiguration: Inhalt der Konfigurationsdatei (als Text übergeben) parsen, prüfen und mit den Argumenten zusammenführen (FA-CFG-02…04), als reine Funktion, damit die GUI sie wiederverwendet. Ermittlung von `print_width` und Render-dpi (Status, Modell, `--lp-*`, `--force-tape-width`). Adapter Render-Bild → Protokoll-Rasterbild. Ausgabeadapter PNG, Drucker, `lp` (Prozessaufruf hinter Trait, damit testbar). Meldet Fortschritt und Warnungen (z. B. `image size`, `choosing font size`, `connecting to …`, Clipping-Warnungen) als typisierte Ereignisse über ein Trait `Reporter`. | Argument-Parsing, Texte für den Nutzer, `stdout`/`stderr`, `process::exit`, interaktive Ein-/Ausgabe |
| **CLI** `pt-print` | Parsen mit `clap` inkl. Kompatibilität (FA-CLI-01: Abkürzungen, Reihenfolge der Druckbefehle, strenge Zahlen, Syntaxfehler → Exit 64), Ort der Konfigurationsdatei ermitteln und Datei lesen (FA-CFG-01), Abbildung auf `LabelRequest`, Aufruf des Kerns, Formulieren aller Meldungen exakt wie spezifiziert (aus Fehlern und Ereignissen), Abbildung von Fehlertypen auf Exit-Codes (Kapitel 10), Vorschau (Bildbetrachter, Rückfrage), Hilfe, Man-Page, Logging-Initialisierung. | Render-, Layout-, Validierungs- oder Protokolllogik |

**Regeln:**
- Erlaubte Abhängigkeiten: CLI/GUI → Kern → {Render, Protokoll}; Protokoll → Transport. Render und Protokoll kennen sich nicht; Transport hängt von keinem Projekt-Crate ab. Keine Zyklen, keine Abkürzungen (die CLI greift nicht direkt auf Protokoll oder Transport zu).
- Jede Schicht hat eine kleine, dokumentierte öffentliche API; alles andere ist `pub(crate)`. Typen einer unteren Schicht werden nur dort nach oben durchgereicht, wo es fachlich nötig ist (z. B. Gerätetabelle für `--list-supported`).
- Bibliotheks-Crates (Transport, Protokoll, Render, Kern) geben nichts auf `stdout`/`stderr` aus, beenden den Prozess nicht und lesen keine Umgebungsvariablen oder Argumente; sie liefern Werte, typisierte Fehler (`thiserror`) und Ereignisse. Logging über `log`/`tracing` ist erlaubt.
- Validierung: Syntax (unbekannte Option, fehlendes Argument, Zahlformat) in der CLI; alle Regeln über Optionskombinationen und Werte im Kern, damit CLI und GUI identisch prüfen.
- Jede Schicht ist für sich testbar (Details NFA-14): Protokoll gegen `MockTransport` (Bytestrom-Snapshots), Render mit eingebettetem Testfont (Golden-Images), Kern mit `MockTransport`, Mock-`lp` und Test-Reporter ohne Prozessstart, CLI mit `CliRunner`. Jeder Anwendungsfall des Kerns hat Tests, die ohne CLI laufen.
- **Durchsetzung in CI**:
  - Architekturtest im Workspace, der `cargo metadata` auswertet und nur die erlaubten Kanten zwischen Projekt-Crates zulässt; ausserdem `clap` nur in der CLI, `nusb`/`bluer` nur im Transport, Font-/Bild-Crates nur in Render (bzw. Kern für PNG-Ausgabe).
  - In den Bibliotheks-Crates: `#![deny(clippy::print_stdout, clippy::print_stderr, clippy::exit)]`, `#![warn(missing_docs)]`.
- Neue Funktionen werden in der passenden Schicht umgesetzt (z. B. Barcode/QR in Render, serieller Bluetooth-Port im Transport, weiteres Druckermodell im Protokoll); eine Änderung, die eine Regel dieses Abschnitts verletzt, braucht ein ADR.

### NFA-13 Protokollschicht nach der offiziellen Brother-Referenz
- **Normative Quelle** für das Protokoll von PT-P710BT und PT-P750W (abgedeckt laut Titel: PT-E550W/P750W/P710BT) ist die Brother "Software Developer's Manual – Raster Command Reference PT-E550W/P750W/P710BT", **Version 1.02**: <https://download.brother.com/welcome/docp100064/cv_pte550wp750wp710bt_eng_raster_102.pdf> (SHA-256 der geprüften Datei: `71524839e6a99c24bfa241fe9bab7d31ef1dffef9f1e32e1dc2ad7a2d5e62709`).
  - Das PDF wird **nicht** ins Repository eingecheckt (die Nutzungsbedingungen verbieten die Weitergabe). `docs/architecture.md` führt URL, Version, Prüfsumme und Abrufdatum; bei einer neuen Version der Referenz werden Abweichungen geprüft und dokumentiert.
- **Details aus der Referenz, nicht aus dem Gedächtnis**: Befehlsbytes, Parameterbedeutungen, Reihenfolgen, Grenzwerte und Statusfelder MÜSSEN in der Referenz nachgeprüft werden; die C-Version, der Label Maker, andere Projekte oder Erinnerung gelten nicht als Beleg. Jeder Befehls-Baustein und jeder Protokolltest nennt im `///`-Kommentar bzw. Testnamen den Abschnitt der Referenz (z. B. `Ref. 4 "ESC i z"`). Code-Reviews prüfen diese Verweise.
- **Vorrang**: Für abgedeckte Modelle gilt bei Widerspruch die Referenz vor der C-Version und dem Label Maker. Jede Abweichung der bisherigen Spezifikation von der Referenz steht in Kapitel 13 (E13, E17–E27) und wird per ADR entschieden. Modelle ohne vorliegende Referenz nutzen das Protokoll nach Geräteflags (FA-PRN-02, C-Verhalten) und werden in `--list-supported`-Doku und Architektur als "nicht referenzgedeckt" geführt (Q-41).
- **Abzubildende Befehle** (typisiert, keine "magischen" Bytes ausserhalb der Befehls-Bausteine; Bytes und Abschnitte in Anhang F):
  - Initialisierung (einmal je Job): Invalidate (100 × `00`), Initialize (`ESC @`).
  - Statusabfrage `ESC i S` (Antwort fest 32 Bytes) und Auswertung aller Felder, Statustypen, Phasen und Benachrichtigungen (Ref. 4 "ESC i S").
  - Steuercodes je Seite in der Reihenfolge der Referenz (Ref. 2.1): Raster-Modus `ESC i a 01`; automatische Statusmeldung `ESC i !` (nur PT-P710BT); Print-Information `ESC i z` (Gültigkeitsflags, Medientyp, Breite, Länge, Anzahl Rasterzeilen, Start-/Folgeseite); Various Mode `ESC i M` (Auto-Cut, Spiegeln); `ESC i A` (nur PT-P750W); Advanced Mode `ESC i K` (Half-Cut, No-Chain, Spezialband, hohe Auflösung, kein Pufferlöschen); Rand `ESC i d`; Kompression `M`.
  - Rasterdaten: `G n1 n2 <daten>` mit k = n1 + n2·256; ohne Kompression 16 Bytes je Zeile (128 Pins); mit TIFF-PackBits nach den Regeln der Referenz (Wiederholung negativ, Literal positiv, jeweils Anzahl − 1; ist das Ergebnis > 16 Bytes, als ein Literal von 17 Bytes); `Z` (`5A`) für leere Zeilen nur im TIFF-Modus. Bitlage: MSB zuerst, Pin-Zuordnung und Ränder je Bandbreite nach Ref. 2.3.5.
  - Seitenende: `0C` für jede Seite ausser der letzten, `1A` für die letzte.
- **Ablauf nach Referenz** (Ref. 1, 5): Status vor dem Senden prüfen (Medium passt, kein Fehler); nach dem Senden einer Seite keine Befehle (auch keine Statusabfrage) bis zur Meldung "Printing completed"; Fehlerstatus während des Drucks auswerten. Die Session-Ablaufsteuerung erzwingt das (z. B. per Zustandsautomat oder Typzustand), sodass ein Befehl im Zustand "druckt" nicht kompilierbar bzw. ein typisierter Fehler ist.
- **Grenzwerte** aus der Referenz werden vor dem Senden geprüft und als typisierte Fehler gemeldet: Länge 31…7086 Dots bei 180 dpi (Schrumpfschlauch bis 3543), Rand 14…900 Dots, Bytes je Rasterzeile ≤ 16, Medienbreite aus dem Status muss zur Bandtabelle passen. Meldungstexte und Exit-Codes: Q-40.
- **Modellspezifika** (Ref. 3, 4): PT-P710BT unterstützt kein `ESC i A`, kein Half-Cut und nur den Raster-Modus; PT-E550W/PT-P750W unterstützen `ESC i !` nicht, die Referenz vermerkt dasselbe für `ESC i S` (Q-38). Nicht unterstützte Befehle werden für das Modell nicht gesendet; der Versuch ist ein Programmierfehler (Test).
- **USB** (Ref. Anhang A): VID `0x04F9`, PID PT-E550W `0x2060`, PT-P750W `0x2062`, PT-P710BT `0x20AF`; ein Interface; Endpunkt 1 Bulk-IN (Status), Endpunkt 2 Bulk-OUT (Daten), max. Paketgrösse 64 Bytes. Umsetzung in der Transportschicht (E21).
- **Tests**: Testvektoren direkt aus der Referenz MÜSSEN als Unit-Tests vorhanden sein, mindestens:
  - Print-Information-Beispiel (Ref. 2.1: 24-mm-Band, 180 dpi): `1B 69 7A 84 00 18 00 AA 02 00 00 00 00`.
  - PackBits-Beispiel (Ref. 4 "M"): 20 × `00`, 2 × `22`, `23 BA BF A2 22 2B` → `ED 00 FF 22 05 23 BA BF A2 22 2B`.
  - Für jede Bandbreite aus Ref. 2.3.5 die Lage des Druckbereichs in der 16-Byte-Rasterzeile (linker Rand, Druckbereich, rechter Rand).
  - Property-Test: PackBits-Kodierung und -Dekodierung sind verlustfrei, Ergebnis ≤ 17 Bytes je Zeile.
  - Komplette Bytefolge eines Jobs mit einer und mit mehreren Seiten je Referenzmodell gegen den `MockTransport` (Snapshot nach NFA-14), inkl. Warten auf "Printing completed".
- **Hardware-Verifikation**: Vor dem Abschluss von M3/M5 wird am PT-P710BT (USB und Bluetooth) eine Checkliste in `docs/` abgearbeitet (Bandbreiten, Ränder, Chain/Cut, Status bei offenem Deckel/fehlendem Band); Ergebnisse werden dort mit Datum und Firmware-Stand festgehalten.

### NFA-14 Testbarkeit: Hardware nur über die Transport-Schnittstelle
**Grundsatz**: Drucker-Hardware wird ausschliesslich über das Trait `Transport` (Bytestrom) und das Trait `DeviceDiscovery` (USB-Aufzählung) angesprochen. Kein anderer Code nutzt `nusb`, `bluer` oder Geräte-Dateien direkt (Architekturtest, NFA-12). Damit läuft jeder Test ausser den Hardware-Tests (`#[ignore]`) ohne Drucker, ohne Root-Rechte und ohne Bluetooth-Stack.

Weitere Abhängigkeiten zur Umgebung sind ebenfalls injizierbar: Zeit (`Clock`, für Status-Polling und Timeouts), Fonts (`FontProvider`), Prozessaufruf für `lp`, Bildbetrachter und Rückfrage der Vorschau, stdin/stdout/stderr der CLI.

#### MockTransport
Implementiert `Transport` im Crate `pt-print-transport` hinter dem Feature `testing` (nur als `dev-dependency` der oberen Schichten aktiviert, nie im Release-Binary). Er kennt keine Brother-Befehle.
- **Aufzeichnen**: Alle geschriebenen Bytes werden in Reihenfolge gespeichert, zusätzlich die Grenzen der einzelnen `write`-Aufrufe (für Tests von Paketgrössen, FA-USB-01/E21). Zugriff: `written() -> &[u8]`, `writes() -> &[Vec<u8>]`, `take_written()`.
- **Antworten liefern** (vorbereitet als Skript):
  - Warteschlange: Antworten werden in Reihenfolge von `read` geliefert.
  - Auslöser: Eine Antwort wird erst lesbar, nachdem eine bestimmte Bytefolge geschrieben wurde (z. B. Statusabfrage), damit Tests "Antwort vor Anfrage" erkennen.
  - Stückelung: Eine Antwort kann in Teilen geliefert werden (z. B. 32 Bytes als 5 + 27 wie bei RFCOMM, FA-BT-01).
- **Fehler einspeisen**: Timeout beim Lesen, Verbindungsabbruch, Schreibfehler, unvollständiges Schreiben nach n Bytes, Fehler beim Öffnen/Schliessen; jeweils als `TransportError`.
- **Zeit**: Timeouts werden über einen `MockClock` simuliert; Tests warten nie real (Timeout-Tests nach FA-USB-03, FA-STS-02 laufen in Millisekunden).
- **Strikt**: Lesen ohne vorbereitete Antwort ist ein Timeout. `finish()` meldet einen Testfehler, wenn vorbereitete Antworten nicht abgeholt wurden oder der Transport nicht geschlossen wurde.
- `MockDiscovery` liefert vorbereitete USB-Gerätelisten (kein Gerät, P-Lite-Gerät, nicht unterstütztes Gerät, mehrere Geräte) und öffnet dafür `MockTransport`-Instanzen.

#### Status-Fixtures
Das Statusformat ist Protokollwissen und liegt deshalb im Crate `pt-print-protocol` (Feature `testing`):
- Builder für 32-Byte-Statusantworten mit Feldern nach Anhang C/Ref. 4 ("ESC i S"): Modell, Medienbreite/-typ, Fehlerbits, Statustyp, Phase, Benachrichtigung, Band-/Textfarbe.
- Benannte Fixtures, mindestens: bereit (je Bandbreite aus Anhang B/F), Phasenwechsel "druckt", "Printing completed", Fehler (jedes Bit aus FA-STS-01), Deckel offen/zu, ausgeschaltet, unbekannter Statustyp, falsche Kennung, 16-Byte- und andere Kurzantworten.
- Mitschnitte echter Geräte als Hex-Dateien unter `tests/fixtures/status/` mit Herkunft (Modell, Firmware, Transport, Datum). Ein Test stellt sicher, dass Builder und Mitschnitt für denselben Zustand übereinstimmen.
- Szenario-Helfer kombinieren Fixtures zu Abläufen, z. B. "Druck einer Seite" (Status bereit → Phase druckt → Printing completed → Phase empfangsbereit) oder "Band geht während des Drucks aus".

#### Golden-Images für das Rendering
- Für jede FA aus Kapitel 3–8 (Text, Markdown, Layout-Modi sobald umgesetzt, Bilder, Markierungen, Zusammensetzen) gibt es mindestens ein Golden-Image: 1-Bit-PNG unter `tests/golden/render/<fa-id>-<fall>.png`, erzeugt aus einem im Test beschriebenen Job mit festem `print_width`, Render-dpi und eingebettetem Testfont.
- Vergleich **pixelgenau** gegen die eigenen Goldens (der Font liegt im Repo, die Rasterizer-Version ist über `Cargo.lock` festgelegt). Die ±1-px-Toleranz aus NFA-01 gilt nur für Vergleiche mit der C-Version.
- Bei Abweichung schreibt der Test das tatsächliche Bild und ein Differenzbild nach `target/golden-diff/` und gibt beide Bilder zusätzlich als ASCII-Raster aus, damit die Abweichung im CI-Log lesbar ist.
- Aktualisieren nur bewusst (z. B. `cargo insta review` bei binären `insta`-Snapshots oder `UPDATE_GOLDEN=1`); geänderte Goldens werden im PR als Bild sichtbar geprüft. Werkzeug nach NFA-11 wählen (Vorschlag: `insta` mit binären Snapshots, sonst kleiner Helfer im Test-Crate).
- Golden-Images aus der C-Version werden nicht verwendet (Q-12). Die Geometrie nach NFA-01 (±1 px) wird durch Unit-Tests der Layout-Formeln (FA-TXT-04, FA-TXT-05, Kapitel 6 und 7) geprüft.

#### Snapshot-Tests für den Protokoll-Bytestrom
- Jeder Protokoll- und Kern-Anwendungsfall, der Bytes sendet, wird als Snapshot (`insta`) des vom `MockTransport` aufgezeichneten Bytestroms geprüft. Mindestens je Referenzprofil und je Geräteflag-Kombination aus Anhang A: `--info`, `--cut`, Druck einer Seite, `--copies 3`, `--chain`, `--precut`, Fehler vor und während des Drucks.
- Der Snapshot ist ein **annotierter Hexdump**: ein Befehl pro Zeile mit Bytes, Befehlsname und Referenzabschnitt, z. B. `1B 69 61 01   ESC i a  switch to raster mode   (Ref. 4)`. Gelesene Statusantworten erscheinen an ihrer Position mit `<<` markiert. Die Annotation erzeugt ein Dekoder im Protokoll-Crate, den auch `--debug` nutzt. Lange Rasterdaten werden nicht gekürzt.
- Snapshot-Änderungen werden mit `cargo insta review` angenommen und im PR begründet (Verweis auf FA, E-Nummer oder Referenzabschnitt). In CI ist `INSTA_UPDATE=no` gesetzt; neue oder geänderte Snapshots lassen den Build fehlschlagen.

#### Property-Tests für PackBits
Mit `proptest` (Rust-Gegenstück zu Pythons `hypothesis`, inkl. Shrinking; die Regressionsdateien unter `proptest-regressions/` werden eingecheckt):
- Roundtrip: `decode(encode(x)) == x` für beliebige Bytefolgen (leer, 1…16 Bytes wie eine Rasterzeile, und längere bis 1024 Bytes).
- Grösse: Für 16-Byte-Rasterzeilen ist das Ergebnis höchstens 17 Bytes (Ref. 4 "M"); allgemein höchstens `n + ceil(n / 128)`.
- Wohlgeformtheit: Jeder Zählerbyte-Wert liegt im gültigen Bereich (Wiederholung 2…128, Literal 1…128); der reservierte Wert `0x80` wird nie erzeugt.
- Kompatibilität: Der C-Literal-Lauf (FA-PRN-01, E24) wird vom Dekoder korrekt gelesen; das Referenzbeispiel aus NFA-13 ist zusätzlich ein fester Testfall.
- Robustheit: Der Dekoder stürzt bei beliebigen Eingaben nicht ab, sondern liefert einen Fehler für ungültige Daten.

#### CLI-Tests mit `CliRunner`
- Die CLI ist als Funktion `run(args, env) -> ExitCode` aufgebaut; `main` ruft sie nur mit der echten Umgebung auf. `env` bündelt alle Aussenwirkungen: stdin, stdout, stderr, Umgebungsvariablen (`XDG_CONFIG_HOME`, `HOME` …), Transport-/Discovery-Fabrik, Clock, `lp`-Aufruf, Bildbetrachter, Dateisystem-Basisverzeichnis (inkl. Konfigurationsverzeichnis).
- `CliRunner` (Test-Helfer im CLI-Crate, analog zu Clicks `CliRunner`) ruft `run` in-process auf und liefert Exit-Code, stdout, stderr, die aufgezeichneten Bytes des `MockTransport` und geschriebene Dateien. Beispiel: `CliRunner::new().usb(mock).invoke(["-t", "Hallo"])`.
- Damit werden ohne Hardware getestet: alle Validierungen V1–V13, V21, V22 (mit Kapitel 5 zusätzlich V14–V20) mit exakten Meldungen und Exit-Codes, Drucken/`--info`/`--cut` über USB und Bluetooth mit Status-Fixtures, Fehler- und Timeout-Pfade, `-L` mit Mock-`lp` (Argumente und temporäre Datei prüfen), Vorschau mit simulierter Eingabe (`y`, `n`, kein Terminal, keine grafische Umgebung, Bildbetrachter nicht startbar), Positionsargumente gemischt mit Druckbefehlen, Konfigurationsdatei (Default-Ort, `--config`, `--no-config`, Vorrang der Kommandozeile, `--no-<schalter>`, alle Fehler aus FA-CFG-04).
- Das Release-Binary enthält keine Test-Schalter (keine versteckten Optionen oder Umgebungsvariablen zum Einschleusen eines Mock-Transports).
- Eine kleine Zahl End-to-End-Tests startet zusätzlich das echte Binary mit `assert_cmd`: `--help`, `--usage`, `--version`, `--list-supported`, ein Syntaxfehler (Exit 64), PNG-Ausgabe mit `--force-tape-width`, `-L` mit Mock-`lp` im `PATH`.

#### Abdeckung
- Jede FA-ID hat mindestens einen Test einer der obigen Arten (NFA-02); eine Übersicht FA-ID → Tests wird in CI aus den Testnamen erzeugt und fehlende IDs lassen den Build fehlschlagen.

### NFA-15 Wenige Laufzeit-Abhängigkeiten
Ziel: Das Binary läuft auf einer Standardinstallation (Fedora 45 Workstation) ohne zusätzliche Pakete; nur einzelne Funktionen brauchen Dienste oder Programme, die dafür ohnehin nötig sind.

- **Reines Rust bevorzugt**: Crates, die C-Bibliotheken linken oder mitkompilieren (`-sys`-Crates, `cc`-Builds), sind nur zulässig, wenn es keine gleichwertige Alternative in reinem Rust gibt; die Begründung steht in `docs/dependencies.md` und einem ADR. Das gilt auch für transitive Abhängigkeiten und für Features: C-Abhängigkeiten über Default-Features werden mit `default-features = false` vermieden (z. B. `serialport` ohne `libudev`).
- **Allowlist Linux** (dynamisch gelinkt oder per `dlopen` geladen; alle auf Fedora 45 Workstation vorinstalliert):

| Bibliothek | Grund | Art |
|---|---|---|
| glibc (`libc`, `libm`) und `libgcc_s` | Rust-Standardbibliothek | gelinkt |
| `libdbus-1` | Bluetooth über BlueZ (`bluer`) | zulässig, aber nicht gelinkt: `bluer` nur mit Feature `rfcomm` braucht kein D-Bus (geprüft mit M5) |
| `libfontconfig` | Font-Suche (`fontique`, FA-TXT-03) | per `dlopen`, nicht gelinkt; fehlt sie, gilt FA-TXT-03 (Warnung, nur Dateipfade) |

- Nicht zulässig zur Laufzeit u. a.: `libusb` (USB über `nusb`), `libudev`, `libgd`, `libpng`/`zlib`, `freetype`, `harfbuzz`, `libgit2`, `oniguruma`, `openssl`.
- **Externe Programme und Dienste** nur für die Funktion, die sie braucht, und mit klarer Meldung, wenn sie fehlen: `lp` (CUPS, nur `-L`), Standardbetrachter über `xdg-open` (nur `-P`), BlueZ-Daemon (nur `-B`). Drucken über USB und PNG-Ausgabe brauchen nichts davon.
- **Build**: SOLL ohne `-devel`-Pakete möglich sein (`bluer` mit Feature `rfcomm` braucht kein `dbus-devel`, geprüft mit M5); das README listet die Build-Abhängigkeiten (NFA-07).
- **Prüfung in CI**: Das Release-Binary wird mit `readelf -d` (Einträge `NEEDED`) gegen die Allowlist geprüft; eine nicht gelistete Bibliothek lässt den Build fehlschlagen. `cargo deny` verbietet zusätzlich bekannte `-sys`-Crates ausserhalb der Allowlist (`bans.deny`, z. B. `libusb1-sys`, `libudev-sys`, `libgit2-sys`, `onig_sys`, `freetype-sys`).
- Eine Erweiterung der Allowlist braucht ein ADR. Für Windows und macOS gilt sinngemäss: nur Systembibliotheken der Plattform (Kapitel 18).

---

## 15. Barcodes und QR-Codes (QR-Codes M8.4, Barcodes später)

Vorgabe aus `pt-barcode-label`. FA-QR-01 und der QR-Teil von NFA-BC-01 gehören zu M8.4 (Q-72); FA-BC-01 folgt später und wird vorher gechallenged. Optionsnamen sind Vorschläge.

### FA-BC-01 Barcode als Druckbefehl
- `--barcode <wert>` (reihenfolgeabhängig wie `-t`) erzeugt ein Barcode-Segment.
- `--symbology <name>`: Default `Code128`; mindestens Code128, Code39, EAN-13, EAN-8, UPC-A, ITF; ungültige Werte für die Symbologie → Fehler, Exit 1.
- Text unter dem Barcode (Default an), abschaltbar mit `--barcode-no-text`.
- `--barcode-ratio <0..1>` (Default 0.5): Anteil der Bandbreite für die Striche, Rest für den Text.
- `--barcode-max-text`: Striche auf `--min-bar-height-mm` (Default 6,35 mm) verkleinern, Text so gross wie möglich, impliziert Umbruch; nicht mit `--barcode-ratio`.
- Umbruch des Barcode-Texts an Leerraum und nach `- _ / . :`, Zeilenabstand 4 px.
- Warnung, wenn die Strichhöhe unter 6,35 mm fällt.
- Mit `-F`: zwei gedrehte Barcodes an den beiden Enden des Labels.
- `--maxlen-*` und `--fixed-len-px` gelten wie bei Text.

### FA-QR-01 QR-Code als Druckbefehl (M8.4)
- `-Q`/`--qrcode <wert>` (Druckbefehl, reihenfolgeabhängig wie `-t`; Q-72) erzeugt ein QR-Segment. Der Wert wird als UTF-8 kodiert; die Kodierungsart (numerisch, alphanumerisch, Byte) und die kleinste passende QR-Version wählt die Bibliothek. Kein Markdown, keine Escapes.
- Grösse: Modulgrösse `m = floor(print_width / (n + 2))` px bei `n` Modulen je Seite (Ruhezone 1 Modul oben und unten; der Bandrand zählt nicht). Das Segment ist quer zum Band zentriert; Module ganzzahlig skaliert, ohne Antialiasing. Ruhezone in Längsrichtung: 4 Module zu einem benachbarten Druckbefehl (Text, Bild, QR-Code, Schnittmarke), 1 Modul am Anfang und Ende des Labels und neben `-p` (der Abstand ist dort ausdrücklich gewählt; Q-88). Das Segment ist `(v + n + h) · m` px lang (`v`, `h`: Ruhezone vorne und hinten).
- `--qr-ecc L|M|Q|H` (global, Default `M`, Konfigurationsschlüssel `qr-ecc`); andere Werte → `invalid value for --qr-ecc: '<wert>'`, Exit 1. Ohne `--qrcode` ohne Wirkung.
- Leerer Wert → `QR code content must not be empty`, Exit 1.
- Inhalt zu lang für die Bandbreite (`m < 1`) → `QR code too large for the tape: <n> modules, <print_width> px`, Rendern scheitert, Exit 1.
- Inhalt zu lang für jeden QR-Code (über Version 40 mit der gewählten ECC) → `QR code content too long for --qr-ecc <ecc>`, Rendern scheitert, Exit 1 (Q-87).
- Kein `--qr-text` (Q-72): Text wird als eigener Druckbefehl davor oder danach gesetzt (`-Q https://x.ch -t "x.ch"`).
- Ruhezone quer zum Band 1 Modul statt der 4 Module des QR-Standards (Q-72), damit die Module auf schmalen Bändern grösser bleiben; Gerätetest mit einem Handy-Scanner am 2026-12-04 lesbar auf 12 und 24 mm.
- Tests: Golden-Images; erzeugte Codes werden mit einem Decoder zurückgelesen (NFA-BC-01).

### NFA-BC-01 Bibliotheken
`qrcode` (QR, M8.4; erfüllt NFA-11 nicht, Ausnahme per ADR 0013, Q-86), später `barcoders` (1D-Barcodes); Prüfung nach NFA-11 und ADR vor der Verwendung. Tests: erzeugte Codes werden mit dem Decoder `rqrr` (nur als Dev-Abhängigkeit) zurückgelesen. Die Bibliothek wird nur in `pt-print-render` verwendet (NFA-12).

---

## 16. Challenge-Katalog (offene Fragen)

Startliste aus der Erstellung dieser Spezifikation; wird beim Challenge (NFA-09) ergänzt.

| ID | Kapitel | Frage | Status |
|---|---|---|---|
| Q-01 | 2 | `-C` ist `--cut`; der Label Maker nutzt `-C` für den Bluetooth-Kanal. Bleibt der Kanal nur in Langform? | beantwortet: Kurzoption `-N` (FA-CLI-07) |
| Q-02 | 13 | Sind die Vorschläge zu E1–E27 so akzeptiert? Besonders E1 (Render-dpi bei 360-dpi-Druckern ändert die Labelgrösse) und E17–E27 (Protokoll nach Brother-Referenz). | beantwortet: alle E1–E27 in Kapitel 13 entschieden; Gerätetests 2026-12-04 in `docs/device-tests.md` |
| Q-03 | 9, 13 | Welche Bandbreiten in px gelten für den PT-P710BT (E13)? Wer verifiziert am Gerät? | beantwortet: Bandtabelle der C-Version für alle Modelle (E13), Gerätetest 2026-12-04 auf 12 und 24 mm |
| Q-04 | 9 | Welche Drucker ausser PT-P710BT sollen über Bluetooth unterstützt werden? Ist eine automatische Modellerkennung (Gerätename `PT-P710BTxxxx`) gewünscht? | beantwortet: Version 1 nur PT-P710BT getestet, andere Modelle mit `--model` und Warnung (FA-BT-02); automatische Modellerkennung später (FA-EXT-01) |
| Q-05 | 8 | Soll `-L` das Bild gedreht oder ungedreht an `lp` geben (Bandrichtung vs. Papier)? Welche Testdrucker gibt es? | beantwortet: gedreht, Labelanfang zuerst (FA-LP-01) |
| Q-06 | 8 | Wie soll die Vorschau ohne grafische Umgebung (SSH) funktionieren: Fehler, ASCII-Vorschau im Terminal oder Datei-Pfad ausgeben? | beantwortet: Fehler (FA-PRV-01) |
| Q-07 | 9 | Soll auch über USB auf "Druck abgeschlossen" gewartet werden (E12), z. B. für Skripte mit `--chain` und `-C`? | beantwortet: Referenzmodelle warten auf allen Transporten (E22); Modelle ohne Referenz warten über USB nicht (E12, FA-STS-02) |
| Q-08 | 2 | Müssen Meldungstexte exakt wie in C bleiben (Skripte parsen sie evtl.) oder dürfen sie verbessert werden? | beantwortet: dürfen verbessert werden; massgeblich ist die Spezifikation (NFA-01) |
| Q-09 | 14 | Welche Plattformen sind Ziel: nur Linux (x86_64, aarch64/Raspberry Pi)? macOS/Windows ausgeschlossen? | beantwortet: Linux zuerst; Windows und macOS in einer weiteren Phase (Kapitel 18). Architekturen und Mindestversionen: Q-29, Q-30 (Kapitel 18) |
| Q-10 | 14 | Welche MSRV und welche Distributionen (Debian stable, Ubuntu LTS, Fedora) müssen bauen können? Paketierung (deb/rpm) gewünscht? | beantwortet: Version 1 für Fedora 45, MSRV = Rust-Version von Fedora 45; Paketierung nicht gefordert, eventuell später (FA-INS-04, NFA-03) |
| Q-11 | 3 | Fonts für Tests im Repo mitliefern: Lizenz von DejaVu ok? Default-Font weiterhin `DejaVuSans`? | beantwortet: Testfont unter OSI-anerkannter Lizenz nach NFA-11, kein DejaVu im Repo (NFA-02). Wahl des Testfonts und des Default-Fonts: Q-45 |
| Q-12 | 14 | Toleranz für Bildvergleiche: reicht ±1 px Geometrie, oder sollen Golden-PNGs aus der C-Version als Referenz dienen? | beantwortet: nein; eigene Golden-Images pixelgenau, Geometrie über Tests der Layout-Formeln (NFA-14) |
| Q-13 | 5 | Wie verhalten sich Layout-Modi mit mehreren `-t`: Ist jedes Segment `maxlen` lang (so spezifiziert), oder gilt `maxlen` für das ganze Label? | offen |
| Q-14 | 5 | Soll `--patch-panel` aus dem Label Maker doch übernommen werden (ggf. ohne Kurzoption)? | offen |
| Q-15 | 5 | Soll Markdown mit `-W/-r/-R/-F` später kombinierbar werden (V20)? | offen; zurückgestellt bis zur Umsetzung von Kapitel 5 (betrifft M4 nicht, 2026-12-04) |
| Q-16 | 2 | Bleibt der Programmname `ptouch-print` (Konflikt bei paralleler Installation mit der C-Version)? | beantwortet: `pt-print`, Crates `pt-print-*` (NFA-12, FA-INS-01) |
| Q-17 | 11 | Soll die Hilfe ebenfalls übersetzt werden (heute nur Meldungen)? | verworfen: derzeit keine Übersetzung (Kapitel 11) |
| Q-18 | 14 | Lizenz: GPL-3.0 wie ptouch-print; ist die Übernahme von Ideen/Code aus dem CC-BY-4.0-Projekt damit geklärt (Namensnennung)? | beantwortet: GPL-3.0; aus dem Label Maker wird kein Code übernommen, Nennung in den Credits (NFA-07). Wird später Code übernommen, steht ein Lizenzhinweis in der Datei. Lizenz von pil_autowrap vor Kapitel 5 prüfen |
| Q-19 | 9 | Mehrere Drucker gleichzeitig angeschlossen: Auswahl per Option (z. B. `--usb-device <bus>:<dev>` oder Seriennummer)? | beantwortet: Version 1 nimmt das erste gefundene Gerät (FA-USB-01); Auswahl später (FA-EXT-02) |
| Q-20 | 2 | Konfigurationsdatei für Defaults (Font, Bluetooth-Adresse, Modell) gewünscht, z. B. `~/.config/ptouch-print/config.toml`? | beantwortet: ja, `~/.config/pt-print/config.toml` (FA-CFG) |
| Q-21 | 14 | Sind die Schwellen in NFA-11 passend (6 Monate Commit, 12 Monate Release, 100 Stars / 100 000 Downloads)? | beantwortet: Schwellen bleiben; Ausnahmen per ADR |
| Q-22 | 14 | Erfüllen die in NFA-04 vorgeschlagenen Crates (insb. `fontconfig`, `bluer`, `opener`, `toml`, `comrak`) die Kriterien aus NFA-11? Prüfung in M1. | beantwortet: geprüft am 2026-12-04, Ergebnis in `docs/dependencies.md`; Entscheidungen zu Ersatz und Ausnahmen: Q-46 |
| Q-23 | 14 | Sollen die Projekt-Dokumente unter `docs/` auf Deutsch bleiben, während README und Code-Kommentare Englisch sind? | beantwortet, ersetzt durch Q-47 |
| Q-24 | 17 | GUI-Toolkit: `egui`/`eframe` (Empfehlung), `iced` oder Slint? Ist Slints eigene UI-Sprache (`.slint`) mit "nur Rust" vereinbar? | offen |
| Q-25 | 17 | Eigenes Programm `pt-print-gui` oder Unteroption `pt-print --gui`? | offen |
| Q-26 | 17 | Sollen Labels als Datei gespeichert/geladen werden können (Format, z. B. TOML mit den Jobs), und soll das CLI diese Datei ebenfalls lesen? | offen |
| Q-27 | 17 | Verteilung der GUI: Flatpak, distributionseigene Pakete oder nur `cargo install`? | offen |
| Q-28 | 17 | Wird X11 überhaupt getestet (z. B. nur manuell vor Releases) oder nur "best effort"? | offen |
| Q-29 | 18 | Welche Zielarchitekturen: Linux x86_64/aarch64, Windows x86_64 (auch ARM64?), macOS Apple Silicon (auch Intel?) | beantwortet: Linux x86_64/aarch64, Windows x86_64/ARM64, macOS Apple Silicon; kein macOS Intel (Kapitel 18) |
| Q-30 | 18 | Mindestversionen: Windows 10 oder 11? macOS ab welcher Version? | beantwortet: Windows 11, macOS 27.2 (Kapitel 18) |
| Q-31 | 18 | USB unter Windows: WinUSB-Treiber per Zadig dokumentieren, eigenen Treiber-Installer mitliefern oder über den Brother-Druckertreiber/Spooler gehen? | beantwortet: (c) kein Treiberwechsel, Zugriff über die Windows-API; `unsafe` nur dort als dokumentierte Ausnahme (FA-PLT-01, NFA-05, 2026-12-04); Variante: Q-75 |
| Q-32 | 18 | Bluetooth unter Windows/macOS: über den virtuellen seriellen Port (COM-Port bzw. `/dev/cu.*`) oder native APIs? | beantwortet: (a) virtueller serieller Port mit `--bt-port`; nicht sinnvolle Optionen (`-B`, `-N`) werden auf der Plattform ausgeblendet (FA-PLT-02, Kapitel 18, 2026-12-04) |
| Q-33 | 18 | Ersatz für `-L` unter Windows (kein `lp`): weglassen, Windows-Druckdialog/Spooler, oder nur PNG? | beantwortet: (a) unter Windows ausgeblendet, Alternative `-w` (FA-PLT-04, 2026-12-04) |
| Q-34 | 18 | Soll ein Font (z. B. DejaVu Sans) ins Programm eingebettet werden, damit Ergebnisse auf allen Plattformen gleich aussehen? | beantwortet: Roboto und Roboto Mono eingebettet, nur wenn nicht installiert; kein Ersatz für ausdrücklich gewählte Fonts (FA-PLT-03, 2026-12-04) |
| Q-35 | 18 | Signierung (Windows Authenticode, macOS Notarisierung): nötig, und wer stellt Zertifikate/Apple-Developer-Konto? | beantwortet: M7 ohne Signierung (Windows ZIP/`cargo install`, macOS Homebrew aus Quellcode/`cargo install`); Signierung und Installer später mit der GUI (FA-PLT-06, 2026-12-04) |
| Q-36 | 9, 13 | `--precut` und `--chain` bei Referenzmodellen (E19, E20): Wird `--precut` auf "Auto cut" (`ESC i M` Bit 6) abgebildet, oder entfällt die Option dort? Wird Kettendruck über `ESC i K` Bit 3 gesteuert und die letzte Seite immer mit `1A` beendet? Wie verhält sich der Drucker bei `0C` am Ende (am Gerät prüfen)? | beantwortet: `--precut` und `--chain` wie C (E19, E20); Folgen siehe E20 und `docs/device-tests.md` |
| Q-37 | 9, 13 | Welche Gültigkeitsflags setzt `ESC i z` (E18)? Mit `PI_KIND`/`PI_WIDTH` meldet der Drucker bei falschem Medium einen Fehler (Ref. 4) – gewünscht als Schutz, oder nur `PI_WIDTH \| PI_RECOVER` wie im Referenzbeispiel (`84`)? | beantwortet: `84` (E18); Fehler "wrong media" mit Handlungsanweisung (FA-STS-01) |
| Q-38 | 9 | Die Referenz vermerkt, dass PT-E550W/PT-P750W `ESC i S` nicht unterstützen (E23). Druckfehler im Dokument oder echte Einschränkung? Wie erhält `--info` dann Bandbreite und Status? (Am PT-P750W prüfen; aktuell ist kein PT-P750W verfügbar.) | beantwortet: Ü bis zur Verifikation (E23); PT-P750W gilt als ungetestet und wird wieder aufgenommen, sobald ein Gerät verfügbar ist |
| Q-39 | 9 | Rand (`ESC i d`, E25): Welcher Default (z. B. 14 Dots = 2 mm, Minimum laut Referenz) und soll er per Option einstellbar sein? Wie wirkt er mit `--pad` und `--chain` zusammen? | beantwortet: Default wie C ohne Rand-Befehl; Option `--margin <mm>` 2–127 (FA-PRN-05, V21, V22) |
| Q-40 | 9 | Grenzwerte der Referenz (E26, NFA-13): Labels unter 31 Dots auffüllen oder Fehler? Gilt das auch für `--cut`? Meldungstexte und Exit-Codes für Längen- und Randverletzungen? | beantwortet: wie C (E26); keine Meldungen für Längenverletzungen |
| Q-41 | 9, 14 | Sollen für weitere Modelle (z. B. PT-P700, PT-P900-Serie, PT-D/PT-E) die jeweiligen offiziellen Brother-Referenzen beschafft und wie in NFA-13 eingebunden werden? Welche Modelle haben Priorität? | beantwortet für Version 1: nur PT-P710BT und PT-P750W nach Referenz; weitere Modelle nach Geräteflags (C-Verhalten); Beschaffung weiterer Referenzen später |
| Q-42 | 14 | Crate-Schnitt nach NFA-12: Fünf Crates (Transport, Protokoll, Render, Kern, CLI) oder Transport und Protokoll als Module eines Crates mit erzwungener Modulgrenze? Gehört `lp` in den Kern (Ausgabeadapter, so spezifiziert) oder als eigener "Transport"? | beantwortet: fünf Crates, `lp` als Ausgabeadapter im Kern (NFA-12) |
| Q-43 | 2, 5 | Konfigurationsdatei: Sollen mit Kapitel 5 auch Layout-Optionen (z. B. `max-font-size`, `cable-diameter-mm`) als Default erlaubt sein? Braucht es mehrere Profile (z. B. `[profile.buero]`, Auswahl mit `--profile`) für mehrere Drucker? | teilweise beantwortet: keine Profile in Version 1, später FA-EXT-03; Layout-Optionen in der Datei werden mit Kapitel 5 entschieden |
| Q-44 | 2 | Positionsargumente: Sollen sie später auch Bilder erkennen (z. B. Endung `.png`), wie im Label Maker, oder bleiben sie reiner Text? | beantwortet: ja, in einer späteren Version anhand der Endung `.png` (FA-CLI-01); Version 1 nur Text |
| Q-45 | 3, 14 | Default-Font: bleibt `DejaVuSans` (wie C), oder wird ein schmalerer Font ähnlich Arial Nova Default? Messung 2026-12-04 (Labellänge bei gleicher Bandbreite, Arial Nova = 100 %): DejaVu Sans 109 %, Liberation Sans 105 %, Noto Sans 103 %, Roboto 94 % (Apache-2.0, Fedora `google-roboto-fonts`), Noto Sans SemiCondensed 94 % (OFL-1.1, Fedora `google-noto-sans-fonts`), PT Sans 94 % (OFL-1.1, nicht in Fedora 45). Welcher Font dient als Testfont (NFA-02)? | beantwortet: `Roboto` als Default und Testfont, `Roboto Mono` als Code-Font (FA-CLI-02, FA-TXT-03, NFA-02) |
| Q-46 | 14 | Ergebnis der Crate-Prüfung (`docs/dependencies.md`): `rusb` durch `nusb` ersetzen? `ab_glyph`/`fontdue` (hängen vom als unmaintained gemeldeten `ttf-parser` ab) durch `swash` ersetzen? `directories` (archiviert) und `font-kit` verwerfen, `etcetera` und `fontconfig` verwenden? `bluer` trotz seltener Releases per ADR zulassen? | beantwortet: `nusb`, `bluer` (Ausnahme per ADR), `etcetera`, `swash`, `fontique` für die Font-Suche (eigene Stil-Syntax, FA-TXT-03); doppelte `read-fonts`-Version per Ausnahme in `deny.toml` (NFA-04, `docs/dependencies.md`) |
| Q-47 | Kopf, 14 | Welche Dokumente sind deutsch? | beantwortet: nur diese Spezifikation (de-CH); alle anderen Dokumente englisch, inkl. Datei- und Verzeichnisnamen (`docs/architecture.md`, `docs/device-tests.md`, ADRs) |
| Q-48 | 4, 14 | Markdown mit Bibliothek (`comrak`) oder eigenem Parser? | beantwortet: eigener Parser ohne Abhängigkeit (FA-MD-01, NFA-04, NFA-11); Begründung per ADR |
| Q-49 | 14 | Welche Laufzeit-Abhängigkeiten ausserhalb einer Standardinstallation sind zulässig? | beantwortet: möglichst keine; Allowlist und Prüfung in CI nach NFA-15 |
| Q-50 | 2, 3 | V4 nennt als Font-Datei einen Wert mit `/` oder der Endung `.ttf`, `.otf`, `.pfb` (wie die C-Version); FA-TXT-03 definiert einen Dateipfad als Wert mit `/` oder der Endung `.ttf`, `.otf`, `.ttc`. Welche Liste gilt (für beide Stellen)? | beantwortet: `.ttf`, `.otf`, `.ttc` für beide (V4, FA-TXT-03) |
| Q-51 | 2 | FA-CFG-04: Ein Transport aus der Konfigurationsdatei gilt für die Prüfungen wie auf der Kommandozeile angegeben. Gilt das auch für V11 (`--force-tape-width` mit `-U`, `-B` oder `-L`)? Wörtlich genommen kann dann niemand mit `transport = "usb"` in der Datei `--force-tape-width -w` verwenden. | beantwortet: ja, V11 gilt auch für einen Transport aus der Konfigurationsdatei |
| Q-52 | 3 | FA-OUT-02: Exit-Code bei `writing image '<file>' failed`? Die C-Version endet trotz Schreibfehler mit Exit 0. | beantwortet: Exit 1 (Meldung auf stderr) |
| Q-53 | 2, 3 | `--force-tape-width` mit 0 gilt als "nicht gesetzt"; was gilt bei einem negativen Wert? Die C-Version rendert mit einer negativen Breite. | beantwortet: `pt-print: invalid value for --force-tape-width: '<n>'` auf stderr, Exit 1 |
| Q-54 | 3 | Auf welchen Kanal gehen die Meldungen beim Rendern? Die C-Version schreibt alle auf stdout, auch Fehler (`could not render text`, `failed to load image file`, `Font size N too large for L lines`). | beantwortet: Hinweise (`setting font size=`, `choosing font size=`, `ignoring setting font margin=`, `warning: font config not available`, `printing '<file>' requires X.X mm of tape`, mit `--debug` `using font file '<path>'`) auf stdout, Fehler auf stderr mit Exit 1 |
| Q-55 | 9 | E22 verlangt bei Referenzmodellen das Warten auf "Printing completed" nach jeder Seite. Mit `--chain` endet die letzte Seite mit `0C` (E20); laut Gerätetest C5 bleibt der Job dann offen und der Drucker bleibt in der Phase "druckt". Soll das Programm in diesem Fall warten (mit Risiko des 30-s-Timeouts und Exit 2) oder nicht? | beantwortet: nach einer letzten Seite mit `0C` wird nicht gewartet, nach allen anderen Seiten schon |
| Q-56 | 9 | FA-STS-01 wertet beim ersten Status nur den Statustyp `02` als Fehler. Was gilt, wenn die Antwort vom Typ `00` ist, aber Fehlerbits gesetzt sind (Byte 8/9)? Die Referenz (Kap. 1 (3)) verlangt, nur ohne Fehler zu senden; die C-Version druckt trotzdem. | beantwortet: Drucken und `--cut` brechen mit dem Fehlertext nach FA-STS-01 ab, Exit 1; `--info` und `-w` zeigen bzw. ignorieren die Fehlerbits |
| Q-57 | 9 | FA-USB-01 nennt keine Meldung, wenn das gefundene Gerät nicht geöffnet oder das Interface nicht beansprucht werden kann (z. B. fehlende Rechte). C: `libusb_open error :<Grund>` bzw. `interface claim error: <Grund>`. | beantwortet: `cannot open <Name>: <Grund>` auf stderr, Exit 5 |
| Q-58 | 9 | PT-P750W hat das Flag `P7`: Die C-Version liest nach `ESC i a 01` eine Statusantwort und verwirft sie. Die Referenz erwähnt keine Antwort auf `ESC i a`. Gilt im Referenzprofil das Verwerfen weiter? | beantwortet: im Referenzprofil kein Verwerfen; eine Antwort vom Typ `00` während des Wartens auf "Printing completed" wird übergangen |
| Q-59 | 9, 10 | Was gibt `--debug` beim Drucken aus? Die C-Version gibt einzelne Hinweise aus (`enable PackBits mode`, `send print information command` …). | beantwortet: jede gesendete Steuersequenz (ohne Rasterzeilen) und jede gelesene Statusantwort annotiert wie in den Bytestrom-Snapshots, mit Präfix `debug: ` auf stdout; dazu `max_pixels=…, offset=…` (E4) |
| Q-60 | 8, 9 | Werden Kopien (`--copies`) geschnitten? Gerätetest U4 (PT-P710BT, 2026-12-04): Zwei Kopien als zwei Seiten (`0C`, dann `1A`) ohne `ESC i M` kommen als ein Streifen ohne Schnitt dazwischen; geschnitten wird nur nach der letzten Seite. Gerätetest C4 mit `ESC i M 40` (Auto-Cut) ergab einen Schnitt zwischen den Seiten. Die C-Version sendet `ESC i M 40` nur mit `--precut` (E19), schneidet also ebenfalls nicht zwischen Kopien. Varianten: (a) wie C, kein Schnitt zwischen Kopien; (b) Referenzmodelle senden pro Seite immer `ESC i M 40` (Schnitt nach jeder Kopie, `--precut` bleibt wirkungslos); (c) wie (b), aber nur bei `--copies` > 1 | beantwortet: (c), Referenzmodelle senden bei `--copies` > 1 pro Seite `ESC i M 40`, jede Kopie wird geschnitten (FA-OUT-03); andere Modelle wie C |
| Q-61 | 4 | Bild in einer Textzeile (FA-MD-05): Das Bild wird auf `max_height` skaliert und steht mit der Unterkante auf der Grundlinie. Hat der Text der Zeile Unterlängen (`g`, `y`), liegt die Grundlinie um die Unterlänge über der Unterkante der Zeile; das Bild ragt dann oben um diesen Betrag über die Zeile hinaus und wird bei der obersten Zeile abgeschnitten (Golden-Image `fa-md-05-image-in-text`: Rahmen oben fehlt). Die C-Version verhält sich gleich. Optionen: (a) wie spezifiziert lassen (C-kompatibel); (b) Bild auf die Höhe über der Grundlinie skalieren (`max_height − ofs`), Unterkante auf der Grundlinie; (c) Bild auf `max_height` skalieren und an der Oberkante der Zeile ausrichten (Unterkante dann auf der Unterlänge). | beantwortet: (b), FA-MD-05 (2026-12-04) |
| Q-62 | 4 | Autolink am Zeilenanfang: FA-MD-01 Schritt 3 setzt `\` vor `<` am Zeilenanfang (HTML-Block neutralisieren). Damit erscheint `<https://x.ch>` am Zeilenanfang mit spitzen Klammern, mitten in der Zeile dagegen als URL ohne Klammern (FA-MD-01 "Links … ergeben ihren Text"). Optionen: (a) wie spezifiziert lassen; (b) `<` am Zeilenanfang nur neutralisieren, wenn kein Autolink folgt (Inline-HTML bleibt ohnehin Text). | beantwortet: (b), FA-MD-01 (2026-12-04) |
| Q-63 | 2, 9 | Default des RFCOMM-Kanals (`-N`, FA-CLI-07): Der Gerätetest am PT-P710BT des Eigentümers (2026-12-04) ergab Kanal 2; auf Kanal 1 gelingt die Verbindung, es kommt aber keine Statusantwort (B1). Der Label Maker verwendet 1 als Default. Optionen: (a) Default 1 lassen, der Hinweis aus FA-BT-01 nennt `-N`; (b) Default 2; (c) ohne `-N` zuerst Kanal 1, bei fehlender Statusantwort automatisch die Kanäle 2…n probieren; (d) Kanal per SDP-Abfrage ermitteln (braucht BlueZ über D-Bus, `bluer`-Feature `bluetoothd`, NFA-15). | beantwortet: (a), Default 1; der Hinweis aus FA-BT-01 nennt `-N` (2026-12-04) |
| Q-64 | 8 | Vorschau nicht bestätigt (FA-PRV-01): Meldung oder nur Exit 1? | beantwortet: `aborted` auf stderr, Exit 1 (2026-12-04) |
| Q-65 | 8 | Was geschieht mit der Ausgabe von `lp` bei Erfolg (`request id is …`)? | beantwortet: unverändert auf stdout weitergeben (FA-LP-01, 2026-12-04) |
| Q-66 | 8 | `--lp-options` lässt sich nicht zerlegen (offenes Anführungszeichen, Backslash am Ende, FA-LP-02): (a) Fehler `pt-print: invalid value for --lp-options: '<wert>'`, Exit 1, wie FA-CLI-10; in der Konfigurationsdatei `invalid value for 'lp-options'` (FA-CFG-04); (b) die Zeichenkette ungeteilt als ein Argument an `lp` geben. | beantwortet: (a) (2026-12-04) |
| Q-67 | 9 | Name der Option für die automatische Kanalsuche (FA-BT-03, M8.1): (a) `--bt-auto-channel` ohne Kurzoption, Schlüssel `bt-auto-channel` (Boolean); (b) Wert `auto` für `-N` (`-N auto`, `bt-channel = "auto"`); (c) anderer Name. | beantwortet: (b) `-N auto`, `bt-channel = "auto"` (FA-BT-03, 2026-12-04) |
| Q-68 | 9 | Ablauf der Kanalsuche (FA-BT-03): Bereich 1–30 aufsteigend mit dem `--timeout` je Kanal; bei nicht erreichbarem Gerät sofort abbrechen (Exit 5); `--bt-auto-channel` mit `-N` → Fehler V24. Alternativen: zuerst den Kanal aus `-N`/`bt-channel` probieren, dann die übrigen; Kanal per SDP-Abfrage (braucht D-Bus, NFA-15, vgl. Q-63 (d)). | beantwortet: Kanäle 1–30 je mit `--timeout`, Abbruch bei nicht erreichbarem Gerät (FA-BT-03); die Frage zu `-N` entfällt mit Q-67 (b) (2026-12-04) |
| Q-69 | 4 | Umfang des vereinfachten Markdowns (FA-MD-08, M8.2): (a) bleiben fett, kursiv, unterstrichen, durchgestrichen, Code, Bilder, Escapes und Trennlinie `---`; entfallen Links, Autolinks, Entities und Inline-HTML-Regeln (wörtlicher Text); (b) wie (a), zusätzlich entfällt die Trennlinie (Blockelement); (c) wie (a), Links ergeben weiterhin ihren Text. | beantwortet: (a) (FA-MD-08, 2026-12-04) |
| Q-70 | 4 | Marker-Regeln im vereinfachten Markdown (FA-MD-08): (a) weiterhin CommonMark-Flanking-Regeln (`snake_case`, `C++ und C++` bleiben Text, `5*3*2` setzt `3` kursiv), Umsetzung vereinfacht; (b) einfache Paare: Marker öffnet nur am Wortanfang und schliesst nur am Wortende (einfacher, weicht von CommonMark ab: `5*3*2` bleibt Text). | beantwortet: (b) einfache Wortgrenzen-Regel (FA-MD-08, 2026-12-04) |
| Q-71 | 2 | `--quiet` (FA-CLI-12, M8.3): Werden auch Warnungen ohne Abbruch (untested model, `--margin` ohne Wirkung, unknown alignment, Font-Konfiguration) und die Ausgabe von `lp` unterdrückt? Was gilt mit `--debug`: (a) Fehler V23; (b) `--debug` gewinnt; (c) die letzte Angabe gewinnt? | beantwortet: Warnungen und `lp`-Ausgabe unterdrücken; mit `--debug` Fehler V23 (FA-CLI-12, 2026-12-04) |
| Q-72 | 15 | QR-Codes (FA-QR-01, M8.4): Kurzoption `-Q` (frei) oder nur Langform? `--qr-text` in M8.4 oder Text als eigener Druckbefehl? Ruhezone 1 Modul und Default-ECC `M` so übernehmen? | beantwortet: `-Q`, kein `--qr-text`, Ruhezone 1 Modul, Default `M` (FA-QR-01, 2026-12-04) |
| Q-73 | 2 | Bild als Positionsargument (FA-CLI-01, M8.5): wie `-I` (verkleinert, wenn höher als das Band) oder wie `-i` (unskaliert, wie bisher in Q-44 angenommen; zu hohe Bilder scheitern beim Druck)? | beantwortet: wie `-I` (FA-CLI-01, 2026-12-04) |
| Q-74 | 2, 18 | Hilfetext-Kopf (FA-CLI-05) endet mit `on Linux.`: ab M7 auf allen Plattformen `…on Brother P-Touch printers.` oder plattformabhängig (`on Linux`, `on Windows`, `on macOS`)? | beantwortet: ohne Plattform (FA-CLI-05, 2026-12-04) |
| Q-75 | 18 | Windows-USB ohne Treiberwechsel (FA-PLT-01, Q-31), Variante: (a) direkt über die Geräteschnittstelle des Windows-Druckertreibers (`usbprint.sys`, `GUID_DEVINTERFACE_USBPRINT`, `CreateFile`/`WriteFile`/`ReadFile`): bidirektional, Statusantwort und damit Bandbreite, Fehler und Druckende wie unter Linux; ob der PT-P710BT so Statusantworten liefert, prüft ein Gerätetest zu Beginn von M7; (b) über den Windows-Spooler als RAW-Druckauftrag: keine Statusantwort, also keine Bandbreite (Vorgabe per Option nötig), keine Fehlermeldungen, kein Warten aufs Druckende, `--info` nicht möglich. | beantwortet: (a); (b) nur als Rückfall, falls (a) im Gerätetest zu Beginn von M7 scheitert (FA-PLT-01, 2026-12-04) |
| Q-76 | 18 | Welche Testgeräte (Windows-PC, Mac mit PT-P710BT) gibt es für die Gerätetests von M7? | beantwortet: keine; M7 wird ohne Gerätetest umgesetzt, Windows und macOS im README als ungetestet gekennzeichnet, Checkliste für später (Kapitel 18, 2026-12-04) |
| Q-77 | 18 | CI auf Windows/macOS, Release-ZIP und Homebrew-Formel brauchen ein Remote; das Repository hat keines. | beantwortet: GitHub-Repository folgt; Workflows und Formel werden in M7 geschrieben und laufen ab dem ersten Push (NFA-PLT-01, FA-PLT-06, 2026-12-04) |
| Q-78 | 18 | Wie werden die plattformabhängigen Optionen (Hilfe, Man-Page, V25) gebaut und getestet: Plattform als Parameter oder `cfg` je Plattform? | beantwortet: Plattform als Parameter, Tests auf Linux für alle Plattformen; Man-Pages `man/pt-print.1` und `man/macos/pt-print.1` (Kapitel 18, 2026-12-04) |
| Q-79 | 18 | Lokaler Windows-Cross-Build unter Fedora? | beantwortet: ja, `x86_64-pc-windows-gnu` mit `mingw64-gcc` (NFA-PLT-01, 2026-12-04) |
| Q-80 | 9 | FA-BT-03 mit `--timeout 0` (unendlich): Auf einem falschen Kanal gelingt die Verbindung, aber es kommt nie eine Antwort (Gerätetest B1); die Suche bliebe auf Kanal 1 hängen. (a) Bei `auto` gilt je Kanal mindestens 1 s, `--timeout 0` wirkt erst nach der Suche; (b) Fehler (neue Regel V26) bei `-N auto` mit `--timeout 0`; (c) wie spezifiziert (hängt). | beantwortet: (a) je Kanal mindestens 1 s (FA-BT-03, 2026-12-04) |
| Q-81 | 9 | FA-BT-03: Welche Verbindungsfehler führen zum nächsten Kanal, welche brechen ab? Spezifiziert ist nur "Host is down" → Abbruch. Vorschlag: nur "Connection refused" (Kanal ohne Dienst) → nächster Kanal; jeder andere Verbindungsfehler (Host is down, No route to host, Permission denied, …) → sofort Abbruch mit FA-BT-01, Exit 5. Eine ungültige Statusantwort (Byte 0 ≠ `0x80`, fremder Dienst) zählt wie keine Antwort → nächster Kanal. | beantwortet: wie Vorschlag (FA-BT-03, 2026-12-04) |
| Q-82 | 9 | FA-BT-03: Meldung, wenn kein Kanal antwortet. Gerätetest B10 zeigt, dass während eines Drucks auf dem richtigen Kanal keine Antwort kommt. (a) wie spezifiziert `no status reply on any bluetooth channel (1-30)`; (b) mit Hinweis: `no status reply on any bluetooth channel (1-30): the printer may be busy or another program is connected to it`. | beantwortet: (b) (FA-BT-03, 2026-12-04) |
| Q-83 | 4 | FA-MD-08: Wie werden Folgen gleicher Marker-Zeichen gelesen (`*`, `_`)? (a) Eine Folge ist ein Marker: 1 = kursiv, 2 = fett, 3 = fett und kursiv; ein Marker paart nur mit einem gleich langen (`***x***` fett+kursiv, `**a*` bleibt Text, `***x** y*` bleibt Text); längere Folgen sind Text; `~~` und `++` nur genau zweifach. (b) Wie CommonMark: Folgen werden beim Paaren aufgeteilt (`**a*` → `*` + kursiv `a`, `***x** y*` → kursiv mit fettem `x`); aufwendiger. | offen |
| Q-84 | 4 | FA-MD-08: Was zählt bei der Wortgrenzen-Regel als "Satzzeichen" vor einem Öffner bzw. nach einem Schliesser? (a) jedes Zeichen, das weder Buchstabe noch Ziffer (Unicode) noch Leerzeichen ist, also auch `«`, `»`, `„`, `“`, `–` (`«**x**»` wirkt); (b) nur ASCII-Satzzeichen (`«**x**»` bleibt Text). | offen |
| Q-85 | 2 | FA-CLI-12: V23 bezieht sich wie alle Kombinationsprüfungen auf die Kommandozeile (FA-CFG-04). Was gilt, wenn `quiet` oder `debug` aus der Konfigurationsdatei kommt? (a) Die Kommandozeile gewinnt: `-q` schaltet ein `debug = true` der Datei aus und `--debug` ein `quiet = true`; stehen beide in der Datei auf `true` → Fehler der Datei `'quiet' and 'debug' can't be used together` (FA-CFG-04, Exit 1); (b) V23 auch dann, wenn einer der beiden Werte aus der Datei kommt. | beantwortet: (a) (FA-CLI-12, 2026-12-04) |
| Q-86 | 15 | NFA-BC-01: `qrcode` erfüllt NFA-11 nicht (Prüfung 2026-12-04: Releases 0.15.0 am 2026-11-19 und 0.14.1 am 2024-07-05, also nur 1 Release in 24 Monaten). (a) `fast_qr` 0.14 (MIT, Releases 2026-09-01, 2025-06-13, 2025-04-19; 466 000 Downloads; MSRV 1.59) als Encoder, `rqrr` 0.11 (MIT/Apache-2.0 und ISC, Releases 2026-09-02, 2026-01-27; 6 Mio. Downloads) als Decoder nur für Tests statt `rxing`; (b) `qrcode` mit Ausnahme per ADR. | beantwortet: (b) `qrcode` mit Ausnahme (ADR 0013); Decoder für Tests `rqrr` (NFA-BC-01, 2026-12-04) |
| Q-87 | 15 | FA-QR-01: Inhalt zu lang für jeden QR-Code (über Version 40 mit der gewählten ECC): (a) eigene Meldung `QR code content too long for --qr-ecc <ecc>`, Exit 1; (b) dieselbe Meldung wie bei zu schmalem Band. | beantwortet: (a) (FA-QR-01, 2026-12-04) |
| Q-88 | 15 | FA-QR-01: Gerätetest Q2 lesbar, aber 1 Modul Abstand zu Text, Bildern oder einem weiteren QR-Code ist zu eng. Wie viel Abstand in Längsrichtung? (a) 4 Module zu Nachbarn, 1 Modul am Labelanfang/-ende; (b) fest 2 mm; (c) immer 4 Module; (d) halbe Codehöhe. | beantwortet: (a); `-p` zählt nicht als Nachbar (FA-QR-01, 2026-12-04) |
| Q-89 | 18 | FA-PLT-02: Serielle Ports mit der Crate `serialport` statt eigenem Code (ADR 0012)? Vorteil: weniger eigener Code, Leitungseinstellungen und Port-Liste aus der Bibliothek; Nachteil: fünf doppelte Crates unter Windows und macOS. | beantwortet: `serialport`, langfristig besser (ADR 0014, 2026-12-04) |
| Q-90 | 18 | FA-PLT-02: Soll `pt-print` die seriellen Ports auflisten (`serialport::available_ports`), z. B. in der Fehlermeldung bei `--bt-port` oder als `--bt-port auto`? | beantwortet: Hinweis mit Port-Liste bei Fehlern und `--list-ports`, kein `--bt-port auto` (FA-PLT-02, FA-CLI-05, 2026-12-04) |
| Q-91 | 2 | FA-TXT-05: `-a` gilt nicht mehr global, sondern ab seiner Stelle bis zum nächsten `-a` (Wunsch des Eigentümers). Welche Ausrichtung hat ein Block, wenn `-a` zwischen `-t` und seinem `-n` steht: (a) die am Blockanfang; (b) das letzte `-a` im Block; (c) Fehler? Was gilt vor dem ersten `-a`: (a) Konfiguration, sonst `left`; (b) immer `left`? | beantwortet: (c) Fehler V26; vor dem ersten `-a` Konfiguration, sonst `left` (FA-CLI-03, 2026-12-04) |
| Q-92 | 2, 8 | FA-CUT: `-C` auch zwischen Druckbefehlen (`-t a -C -t b`), eigenständig wie bisher (Wunsch des Eigentümers). Was erzeugen `-w`, `-P`, `-L`: ein Bild mit Schnittmarke, eine Datei pro Abschnitt oder Fehler? Was bedeutet `-C` am Anfang, am Ende, doppelt? Gelten `-M` und `--copies` je Abschnitt oder für die ganze Folge? | beantwortet: eine Datei bzw. ein `lp`-Auftrag pro Abschnitt, Vorschau als ein Bild mit Schnittmarken; `-C` schneidet an seiner Stelle (Anfang wie `--precut`, Ende auch mit `--chain`, doppelt = einfach); `-M` je Abschnitt, `--copies` wiederholt die ganze Folge (FA-CUT, 2026-12-04) |
| Q-93 | 2 | FA-CUT: Mit `-C` zwischen Druckbefehlen (Q-92) passt V3 nicht mehr: `-C` ist ein gewöhnlicher Druckbefehl, die Liste der erlaubten Optionen für den eigenständigen Schnitt wirkt willkürlich. Entfällt V3? | beantwortet: V3 entfällt; `-C` ohne Druckbefehle schneidet nur beim Druck über USB oder Bluetooth sofort, mit `--info`, `-w` oder `-L` nicht; Optionen ohne Wirkung werden ignoriert; V10 gilt nicht mehr für `--cut` (FA-CUT, 2026-12-04) |
| Q-94 | 2, 7, 9 | FA-CLI-13: `--pad` und `--margin` sollen mm und px kennen, Default mm, mm mit Dezimalstellen (Wunsch des Eigentümers). Was gilt bei ungültigen Werten und welche Bereiche? Wie viele Dezimalstellen, welches Dezimalzeichen (Locale)? | beantwortet: ungültig → `invalid value`, Bereiche `--pad` 0,1–100 mm bzw. 1–1000 px (V27), `--margin` 2–127 mm bzw. 14–900 px (V21); bis 2 Dezimalstellen, `.` und `,` immer, unabhängig vom Locale (gleiches Verhalten in Skripten); `-p` bricht damit die Kompatibilität mit C (FA-MRK-02). Der Schlüssel `margin` der Konfigurationsdatei wurde bisher nicht angewendet und gilt jetzt wie FA-CFG-03 (2026-12-04) |
| Q-95 | 7 | FA-INF-01: Kann `--info` den Ladezustand der Batterie zeigen (Wunsch des Eigentümers)? Die Referenz kennt keinen Ladezustand, nur das Fehlerbit "Weak batteries" (Byte 8, Bit 3); die reservierten Bytes sind fest `00h`. Undokumentierte Bytes auszuwerten widerspricht der Vorgabe, Protokolldetails nur der Referenz zu entnehmen. | beantwortet: kein Ladezustand; `--info` nennt die gesetzten Fehlerbits mit Namen, z. B. `(weak batteries)`. Ob der Drucker das Bit schon bei einer Statusabfrage setzt, zeigt Gerätetest I1 (FA-INF-01, 2026-12-04) |
| Q-96 | 2 | FA-CLI-02: Überbleibsel aus C ohne Nutzen in Rust: `strtol` bei `--font-size`, `--font-margin`, `--copies`, `--timeout`, `--force-tape-width` (ungültig → still 0, `--copies 0` → 1 Exemplar, `--timeout -1` → fast unendlich, negative `--font-margin` vergrössert die Schrift), `-a` mit unbekanntem Wert nur als Warnung, Tippfehler `--force_tape_width` in V2. Die Konfigurationsdatei prüft dieselben Werte schon streng. | beantwortet: strenge Zahlen mit den Bereichen der Konfigurationsdatei, `-a` mit unbekanntem Wert ist ein Fehler, V2 nennt `--force-tape-width`; die Aliase `--fontsize`, `--fontmargin`, `--writepng` und die Ausgabeformate bleiben (FA-CLI-02, 2026-12-04) |
| Q-97 | 7, 8 | FA-PRV-01, FA-INF-01: Die Vorschau soll die Länge in mm und px zeigen und auf die Mindestlänge hinweisen; `--info` soll die Mindestlänge zeigen (Wunsch des Eigentümers). Welche Mindestlänge (Ref. 2.3.4: Druckdaten 4,4 mm oder 24,5 mm Band, das der Drucker immer ausschiebt)? Was ohne bekanntes Referenzmodell? Gesamtlänge oder je Abschnitt? | beantwortet: 24,5 mm Band abzüglich beider Ränder; nur für Modelle mit Referenz, sonst nur die Länge; Länge und Hinweis je Abschnitt; die Längen gehören zur Vorschau und bleiben mit `--quiet` (FA-PRV-01, FA-INF-01, 2026-12-04) |
| Q-98 | 8, 9 | FA-PRN-02: Die Längen und der Hinweis auf die Mindestlänge (Q-97) sollen auch beim Drucken erscheinen (Wunsch des Eigentümers). Mit `--preview` doppelt? Mit `--quiet`? Auch bei `-L` und `-w`? | entschieden: vor der ersten Seite, einmal für alle Kopien; nicht doppelt nach der Vorschau; `--quiet` unterdrückt sie; nur beim Druck über USB oder Bluetooth (`-w` hat seine Längenangabe, `-L` kennt keine Mindestlänge) (FA-PRN-02, 2026-12-05) |
| Q-99 | Anhang A | Sollen die Kandidaten aus den Brother-Referenzen (PT-P900 `2083`, PT-P950NW `2086`, PT-P910BT `20c7`, PT-E510) in die Gerätetabelle und damit in `--list-supported` und die udev-Regel? Mit welchen Flags: (a) wie das nächste Modell der C-Version (PT-P900Wc bzw. PT-E560BT), ungetestet; (b) erst, wenn ein Besitzer das Modell testet? Der PT-E510 braucht ausserdem seine USB-PID. Gilt für den PT-P910BT Bluetooth wie für andere Modelle mit `--model` und Warnung (FA-BT-02)? | beantwortet: ja, (a): PT-P900, PT-P950NW, PT-P910BT mit den Flags des PT-P900Wc in Anhang A, ungetestet; PT-P910BT über Bluetooth nach FA-BT-02; PT-E510 folgt mit bekannter PID (Anhang A, 2026-12-05) |
| Q-100 | 9, 14 | NFA-13: Werden die neuen Referenzen (PT-H500/P700/E500, PT-P900-Familie, PT-E310BT/E510/E560BT) für ihre Modelle normativ wie die Brother-Referenz, mit eigenem Referenzprofil (Unterschiede u. a.: 200 Byte Invalidate, `ESC i z` n9 = `02` für die letzte Seite, `ESC i !` Default "nicht melden", Mindestlänge 24,7 mm bzw. 27 mm, Batteriestand im Status)? Oder bleiben diese Modelle beim Protokoll nach Geräteflags, und die Referenzen dienen nur als Dokumentation? Kein Testgerät vorhanden. | beantwortet: nein; Protokoll nach Geräteflags, Referenzen nur als Dokumentation (2026-12-05) |
| Q-101 | 9 | Die Referenz PT-H500/P700/E500 nennt für "Raster graphics transfer" `g` = `67`, alle anderen Referenzen und die C-Version `G` = `47`. Bleibt `47` (wie C, bei PT-P700-Besitzern im Einsatz), und wird die Abweichung als vermutlicher Fehler der Referenz dokumentiert? | beantwortet: keine Änderung, `47` bleibt; die Abweichung ist in `docs/brother-references.md` dokumentiert (2026-12-05) |
| Q-102 | 13 | Die Referenz PT-E310BT/E510/E560BT erklärt die Eigenheiten des Flags `DM`: `1B 69 64 01 00 4D 00` ist `ESC i d` (Rand 1 Dot, unter dem dokumentierten Minimum von 14 Dots) plus `4D 00` (keine Kompression), n9 = `02` bedeutet "letzte Seite". Soll das als neue Eigenheit E28 in Kapitel 13 aufgenommen werden, und gilt für PT-E310BT/E560BT dann die Referenz (Q-100) oder weiter die C-Version? | beantwortet: ja, E28; Bytefolge weiter wie C (Q-100) (2026-12-05) |
| Q-103 | 7, 8, Anhang A | FA-INF-01, FA-PRV-01: Die Mindestbandlänge (24,5 mm) ist fest im Code und gilt nur für Referenzmodelle, unterscheidet sich aber je Drucker (24,5 / 24,7 / 27 mm). Gehört sie pro Gerät in die Gerätetabelle? Mindestlänge (a) wie bisher nur für PT-P710BT und PT-P750W oder (b) für jedes Modell, dessen Brother-Referenz einen Wert nennt (nur als Daten, das Protokoll bleibt nach Q-100)? | beantwortet: (b); Mindestbandlänge je Gerät in Anhang A; Rand bei Modellen ohne Referenz 14 Dots, bei `DM` 1 Dot (E28) (FA-INF-01, FA-PRV-01, 2026-12-05) |

---

## 17. Grafische Oberfläche (spätere Version, nicht Version 1)

Prioritäten in dieser Reihenfolge: **geringer Aufwand und gute Verständlichkeit**, Lauffähigkeit unter KDE (Priorität) und GNOME auf **Wayland** (Priorität) bzw. X11, natives Aussehen zuletzt.

### FA-GUI-01 Funktionsumfang
- Label aus Jobs zusammenstellen wie im CLI: Textblöcke (mehrzeilig), Bilder (`-i`/`-I`), Cutmark, Padding; Reihenfolge per Hoch/Runter oder Drag & Drop ändern; Jobs entfernen.
- Globale Einstellungen wie im CLI: Font, Fontgrösse, Font-Rand, Ausrichtung, Markdown, Mittenmarkierung, Layout-Modi mit ihren Parametern, Kopien, `--chain`, `--precut`.
- Ziel wählen: USB (automatisch), Bluetooth (MAC, Kanal, Modell), `lp` (dpi, Breite, Optionen), oder nur PNG.
- **Live-Vorschau**: Das Bild wird bei jeder Änderung neu gerendert (über `pt-print-core` mit `pt-print-render`, also identisch zum CLI-Ergebnis) und in Originalpixeln sowie gezoomt angezeigt; Länge in mm wird angezeigt.
- Bandbreite: vom Drucker lesen (Schaltfläche "Drucker abfragen", zeigt die Infos aus FA-INF-01) oder manuell wählen (entspricht `--force-tape-width`).
- Aktionen: Drucken, Schneiden (FA-CUT), PNG speichern, unterstützte Drucker anzeigen.
- **Äquivalenter CLI-Befehl** wird angezeigt und kann kopiert werden (hilft beim Verständnis und beim Skripten).
- Validierungen und Meldungen wie im CLI (FA-CLI-06, FA-STS-01); Fehler erscheinen in der Oberfläche, nicht nur auf stderr.
- Drucken und Druckerkommunikation laufen im Hintergrund; die Oberfläche bleibt bedienbar und zeigt den Fortschritt.
- Sprache Englisch, ohne Übersetzung (wie CLI, Kapitel 11).

### NFA-GUI-01 Technologie
- Code ausschliesslich in **Rust**: kein C++, kein QML, kein HTML/JS/CSS. Native Systembibliotheken, die das Toolkit selbst benötigt (z. B. Grafiktreiber, Wayland/X11), sind erlaubt.
- MUSS unter KDE Plasma und GNOME auf **Wayland** laufen (nativ, ohne XWayland). X11 SOLL funktionieren, hat aber geringere Priorität; Fehler nur unter X11 blockieren kein Release.
- Wayland-Besonderheiten werden berücksichtigt: HiDPI/Skalierung (scharfe Vorschau), Zwischenablage für den CLI-Befehl, Dateidialoge über XDG Desktop Portal (nötig unter Flatpak).
- Auswahl des Toolkits per ADR nach NFA-11 und diesen Kriterien (absteigend gewichtet): geringer Aufwand, Verständlichkeit des Codes, native Wayland-Unterstützung, Testbarkeit, Wartung und Verbreitung, Aussehen.
- Kandidaten:

| Toolkit | Vorteile | Nachteile |
|---|---|---|
| **`egui` / `eframe`** (Empfehlung) | Sehr wenig Code, "immediate mode" ist leicht verständlich, Bilder/Vorschau einfach, UI-Tests mit `egui_kittest` möglich | Eigenes, nicht natives Aussehen; komplexe Layouts weniger elegant |
| `iced` | Klare Elm-Architektur (State, Message, Update, View), gut testbare Logik | Mehr Boilerplate als `egui` |
| Slint | Deklarative Oberfläche, Qt-Stil unter KDE möglich | Eigene UI-Sprache (`.slint`) neben Rust; gegen das "nur Rust"-Ziel abzuwägen (Q-24) |

### NFA-GUI-02 Architektur und Tests
- Eigenes Crate `pt-print-gui` (Binary) im Workspace, in derselben Schicht wie die CLI (NFA-12); nutzt ausschliesslich `pt-print-core` und enthält keine Render-, Validierungs- oder Protokolllogik.
- Zustand der Oberfläche als eigenes, toolkit-unabhängiges Modell (z. B. `LabelDocument` mit Jobs und Optionen) auf Basis von `LabelRequest` aus `pt-print-core`. Die Abbildung Modell ↔ CLI-Argumente ist eine reine Funktion und wird getestet (Hin- und Rückweg).
- Gleiches Modell und gleiche Validierungen für CLI und GUI (im Kern, NFA-12), damit beide sich nicht auseinanderentwickeln.
- Tests: Unit-Tests für Modell und Abbildung, Snapshot-Tests der Vorschau über den Renderer, UI-Tests soweit das Toolkit sie unterstützt; Druck über den `MockTransport` (NFA-14).
- Desktop-Integration: `.desktop`-Datei und Icon; Verteilung nach Q-27.

---

## 18. Windows und macOS (CLI: M7; GUI: später mit Kapitel 17)

Die CLI läuft ab M7 auch unter Windows und macOS; die GUI folgt später mit Kapitel 17. Windows-USB über die Geräteschnittstelle des Windows-Druckertreibers (Q-75 (a)).

Für Windows und macOS steht kein Testgerät zur Verfügung (Q-76): M7 wird ohne Gerätetest umgesetzt. README und `--help` sind davon nicht betroffen; das README kennzeichnet USB und Bluetooth unter Windows und macOS als "am Gerät nicht getestet". Die Gerätetests (darunter Q-75: liefert der PT-P710BT über `usbprint.sys` Statusantworten?) stehen als Checkliste in `docs/device-tests.md` und werden nachgeholt, sobald ein Gerät verfügbar ist; scheitert Q-75 (a), wird der Rückfall (b) gechallenged.

Die Plattform ist ein Parameter der CLI-Definition und der Regeln (Q-78): `--help`, `--usage`, Man-Page, ausgeblendete Optionen und V25 werden für jede Plattform aus derselben Definition erzeugt und auf Linux für alle drei Plattformen getestet. Das ausführbare Programm verwendet die Plattform, für die es gebaut ist.

Optionen, die auf einer Plattform nicht sinnvoll sind, werden dort ausgeblendet (Q-32): Sie erscheinen nicht in `--help`, `--usage` und der Man-Page dieser Plattform. Werden sie trotzdem angegeben → `pt-print: Option --<option> is not supported on this platform: Invalid argument`, Exit 1 (V25, geprüft vor V1). Entsprechende Schlüssel der Konfigurationsdatei werden ohne Fehler ignoriert (FA-CFG-04, gleiche Datei auf mehreren Plattformen).

| Option | Linux | Windows | macOS |
|---|---|---|---|
| `-B`/`--bluetooth-address`, `-N`/`--bt-channel` | ja | ausgeblendet | ausgeblendet |
| `--bt-port` | ausgeblendet | ja | ja |
| `-L`, `--lp-dpi`, `--lp-width-px`, `--lp-options` | ja | ausgeblendet (Q-33) | ja |

| Plattform | Architekturen (Q-29) | Mindestversion (Q-30) |
|---|---|---|
| Linux | x86_64, aarch64 | Fedora 45 (FA-INS-04) |
| Windows | x86_64, ARM64 | Windows 11 |
| macOS | Apple Silicon (arm64); Intel nicht unterstützt | macOS 27.2 |

Funktionsumfang, Optionen, Meldungen und Ergebnisse (Bilder, Protokoll-Bytes) sind auf allen Plattformen gleich, ausser wo hier ausdrücklich abweichend festgelegt.

### FA-PLT-01 USB
- Gleiche Gerätesuche und gleiches Protokoll wie FA-USB-01; unter Linux und macOS über `nusb`, unter Windows über `usbprint` (unten).
- "Kernel-Treiber lösen" gibt es nur unter Linux; auf anderen Plattformen entfällt der Schritt ohne Fehler.
- Meldung unter Windows: `<Name> found on USB` (Windows kennt keine Bus- und Gerätenummer). VID und PID stammen aus dem Pfad der Geräteschnittstelle (`\\?\usb#vid_04f9&pid_2061#…`).
- Windows (Q-31): kein Treiberwechsel. Der Drucker bleibt am Windows-Druckertreiber (`usbprint.sys`); `pt-print` öffnet die Geräteschnittstelle dieses Treibers (`GUID_DEVINTERFACE_USBPRINT`) über die Windows-API und liest und schreibt wie unter Linux, inkl. Statusantworten (Q-75 (a)). Scheitert das im Gerätetest, wird als Rückfall der Windows-Spooler (RAW, ohne Statusantwort) gechallenged. Dafür ist `unsafe` als einzige Ausnahme von NFA-05 erlaubt: nur in einem Windows-Modul von `pt-print-transport` (`cfg(windows)`), hinter einer sicheren Schnittstelle (`Transport`, `DeviceDiscovery`), mit ADR. Alle anderen Module und Crates bleiben ohne `unsafe`; ein Architekturtest prüft, dass `unsafe` nur in diesem Modul vorkommt. Ist der Zugriff nicht möglich, folgt nach `cannot open <Name>: <Grund>` die Zeile `the printer may be in use by another program; see section "Windows" in the README` (Exit 5).
- macOS: Zugriff ohne Zusatztreiber; ist das Gerät belegt, folgt nach `cannot open <Name>: <Grund>` die Zeile `the printer may be in use by another program or driver; see section "macOS" in the README` (Exit 5).

### FA-PLT-02 Bluetooth
- Bluetooth MUSS auf allen Plattformen funktionieren (Q-32).
- Unter Windows und macOS erscheint ein gekoppelter Drucker mit Serial Port Profile als serieller Port. Dort wählt `--bt-port <port>` (z. B. `COM5`, `/dev/cu.PT-P710BT…`; Konfigurationsschlüssel `bt-port`, `transport = "bluetooth"` verlangt dann `bt-port`) den Drucker. `-B` und `-N` (inkl. `-N auto`, FA-BT-03) sind dort ausgeblendet, weil das Betriebssystem Adresse und Kanal verwaltet. `--model` gilt wie FA-BT-02. Unter Linux ist `--bt-port` ausgeblendet.
- Umsetzung (ADR 0014, Q-89; ersetzt den Teil von ADR 0012): Crate `serialport` ohne Default-Features (kein `libudev`), nur unter Windows und macOS. Der Port wird exklusiv im Raw-Modus geöffnet (8N1, ohne Flusssteuerung); `COM5` und `\\.\COM5` gelten beide. Die doppelten Crates, die `serialport` 4.10 mitbringt (u. a. eine zweite `windows-sys`- und `nix`-Version), sind in `deny.toml` als Ausnahme erlaubt. Derselbe Code wird auf jedem Unix mit einem Pseudo-Terminal getestet.
- Meldung auf stderr: `connecting to <port>`. Fehler beim Öffnen des Ports → `could not open bluetooth port <port>: <Grund>`, Exit 5.
- Port-Liste (Q-90): Nach den Fehlermeldungen "Port nicht öffenbar" und "keine Statusantwort" folgt die Zeile `available serial ports: <port>, <port> (bluetooth), …` bzw. `no serial ports found`; `(bluetooth)` steht bei Ports, die das Betriebssystem als Bluetooth meldet. Scheitert die Abfrage, entfällt die Zeile. Unter macOS werden nur die `/dev/cu.*`-Ports gelistet, nicht die zugehörigen `/dev/tty.*`.
- `--list-ports` (FA-CLI-05) gibt dieselbe Liste aus, ein Port je Zeile (`COM5 (bluetooth)`), ohne Ports die Zeile `no serial ports found`; Exit 0. Scheitert die Abfrage: `could not list serial ports: <Grund>`, Exit 5. Unter Linux ausgeblendet (V25).
- Keine Statusantwort: nach `ptouch_getstatus() failed` der Hinweis `no status reply on bluetooth port <port>: the port may belong to another device or another program is connected to the printer`, Exit 1.
- Meldungen der Regeln unter Windows und macOS: V7 `Options --usb, --bt-port and --lp are mutually exclusive` (Windows ohne `--lp`: `Options --usb and --bt-port are mutually exclusive`), V8 `Option --model requires --bt-port`, V11 `Option --force-tape-width can't be used with --usb, --bt-port or --lp` (Windows: `--usb or --bt-port`), V22 `Option --margin can only be used when printing via --usb or --bt-port`, FA-CFG-04 `transport 'bluetooth' requires 'bt-port'`.
- Warten aufs Druckende wie bei Bluetooth unter Linux (FA-STS-02).
- macOS: Ob neuere Versionen für Bluetooth-Classic-Geräte noch `/dev/cu.*`-Ports anlegen, wird vor M7 bzw. im Gerätetest geprüft; falls nicht, wird Bluetooth unter macOS neu gechallenged.
- Protokoll und Statusauswertung wie FA-BT-01, FA-STS.

### FA-PLT-03 Fonts
- Font-Suche über die Systemschriften der jeweiligen Plattform (fontconfig, DirectWrite, Core Text); die Syntax von `--font` (Name, `Name:bold`, `Name:italic`, Dateipfad) bleibt gleich.
- Roboto (Apache-2.0) und Roboto Mono (OFL-1.1), je Regular, Bold, Italic, BoldItalic, zusammen ca. 2 MB, sind ab M7 auf allen Plattformen ins Programm eingebettet (Q-34; dieselben Dateien wie `tests/fonts`, Lizenzen liegen dem Windows-ZIP bei). Sie werden verwendet, wenn der Font `Roboto` bzw. `Roboto Mono` nicht installiert ist, auch wenn er ausdrücklich gewählt ist (`--font Roboto:bold`); ein installierter Font hat Vorrang. `font config not available` bleibt eine Aussage über die Font-Suche des Systems. Damit sehen Labels mit dem Default überall gleich aus, und unter Linux sind `google-roboto-fonts` und `google-roboto-mono-fonts` keine Pflicht mehr (FA-INS-04).
- Ist ein ausdrücklich gewählter Font (`--font`, `--code-font`, Konfigurationsdatei) nicht vorhanden: `font '<name>' not found`, Exit 1 (kein stiller Ersatz durch den eingebetteten Font).

### FA-PLT-04 `lp`
- macOS: `-L` wie unter Linux (CUPS-`lp` vorhanden).
- Windows: `-L` und die `--lp-*`-Optionen sind ausgeblendet (Q-33); Alternative `-w`. `transport = "lp"` in der Konfigurationsdatei wird dort wie die `lp-*`-Schlüssel ignoriert (es gilt der Default USB).

### FA-PLT-05 Ausgabe und Bedienung
- Vorschau (`-P`) öffnet den Standard-Bildbetrachter der Plattform.
- Pfade: native Pfadsyntax inkl. Laufwerksbuchstaben und Leerzeichen; `-` für stdin bleibt. Ein Font-Wert mit `\` gilt auf allen Plattformen als Dateipfad (FA-TXT-03, V4), wie einer mit `/`.
- Die Prüfung auf eine grafische Umgebung (FA-PRV-01) gibt es nur unter Linux; unter Windows und macOS entfällt sie.
- Der Hilfe-Epilog nennt den Pfad der Konfigurationsdatei der jeweiligen Plattform.
- Exit-Codes wie Kapitel 10 auf allen Plattformen.
- Konfigurationsdatei (FA-CFG-01) im Konfigurationsverzeichnis der Plattform: Windows `%APPDATA%\pt-print\config.toml`, macOS `~/Library/Application Support/pt-print/config.toml`. Format, Schlüssel und Vorrang sind gleich.
- Dokumentation der Zeilenumbrüche (FA-TXT-01a) zusätzlich für PowerShell (`` "foo`nbar" ``) und `cmd.exe` (nur `\n` im Text oder `-n`).

### FA-PLT-06 Installation und Verteilung
- Linux: wie Kapitel 12.
- M7 ohne Signierung (Q-35):
  - Windows: ZIP mit `pt-print.exe` (Release-Artefakt der CI) oder `cargo install`; Installation in einen Ordner im `PATH` laut README. SmartScreen-Warnung beim ersten Start wird im README erklärt.
  - macOS: Homebrew-Formel, die aus dem Quellcode baut (inkl. Man-Page `man/macos/pt-print.1`), oder `cargo install`; keine Notarisierung nötig. Die Formel liegt in `packaging/homebrew/pt-print.rb`; ihre Quell-URL wird beim ersten Release auf GitHub eingesetzt (Q-77).
  - Ein Release-Workflow baut bei einem Tag `v*` die ZIP-Dateien für Windows x86_64 und ARM64 (Q-77).
- Später mit der GUI, nach erneuter Entscheidung über Signierung (Authenticode, Apple-Notarisierung): Installer (MSI über `cargo-wix`, `winget`), GUI im Startmenü, `.app`-Bundle.

### NFA-PLT-01 Umsetzung und Tests
- CI baut und testet die CLI (ab M7) und später die GUI auf Linux, Windows und macOS (GitHub-Actions-Matrix) für alle Architekturen der Tabelle oben (wo kein nativer Runner verfügbar ist, mindestens Cross-Build); alle Tests ohne Hardware laufen auf jeder Plattform. Das Repository hat noch kein Remote: Die Workflows werden in M7 geschrieben und laufen ab dem ersten Push auf GitHub (Q-77).
- Lokal wird jede Windows-Änderung mit `cargo clippy --target x86_64-pc-windows-gnu` geprüft (Fedora-Pakete `rust-std-static-x86_64-pc-windows-gnu`, `mingw64-gcc`; Q-79). macOS lässt sich unter Fedora nicht bauen; dafür gibt es nur die CI.
- Snapshot-Tests verwenden den im Repo mitgelieferten Font, damit Bilder plattformunabhängig gleich sind.
- Abhängigkeiten werden zusätzlich auf Unterstützung der Zielplattformen geprüft (Ergänzung zu NFA-11); plattformspezifische Crates nur per `cfg`.
- GUI-Toolkit-Wahl (Q-24) berücksichtigt Windows und macOS (`egui`, `iced` und Slint unterstützen alle drei).
- README und Architektur-Doku beschreiben Installation, Treiber und Besonderheiten je Plattform.
- Hardware-Tests je Plattform mindestens manuell vor dem Release (Checkliste in `docs/`).

---

## 19. Weitere Erweiterungen (spätere Version, nicht Version 1)

Beim Challenge zurückgestellte Funktionen. Vor der Umsetzung werden sie erneut gechallenged (NFA-09).

### FA-EXT-01 Automatische Modellerkennung bei Bluetooth (Q-04)
Das Modell wird aus dem Bluetooth-Gerätenamen (z. B. `PT-P710BTxxxx`, über BlueZ) ermittelt, wenn `--model` fehlt. `--model` hat Vorrang. Offen: weitere Bluetooth-Modelle und deren Protokoll.

### FA-EXT-02 Auswahl bei mehreren USB-Druckern (Q-19)
Eine Option wählt den Drucker, wenn mehrere angeschlossen sind, z. B. über die Seriennummer (stabil) oder `<bus>:<dev>` (ändert sich beim Neu-Einstecken). Ohne Option gilt FA-USB-01 (erstes Gerät).

### FA-EXT-03 Profile in der Konfigurationsdatei (Q-43)
Mehrere benannte Profile (z. B. `[profile.buero]`) mit Auswahl per `--profile <name>`, etwa für mehrere Drucker. Das Format aus FA-CFG-02 bleibt gültig; Schlüssel ausserhalb eines Profils gelten als Default. Bis dahin dient `--config <file>`.

---

## Anhang A: Gerätetabelle

Alle Geräte: Vendor-ID `0x04f9`.

Flags: `PB` = RASTER_PACKBITS, `PC` = HAS_PRECUT, `P7` = P700_INIT, `IC` = USE_INFO_CMD, `DM` = D460BT_MAGIC, `PL` = PLITE (nicht unterstützt), `UR` = UNSUP_RASTER (nicht unterstützt).

| PID | Name | max_px | dpi | Flags | pin_offset |
|---|---|---|---|---|---|
| 2001 | PT-9200DX | 384 | 360 | PB PC | 0 |
| 2002 | PT-9200DX | 384 | 360 | PB PC | 0 |
| 203c | PT-9700PC | 384 | 360 | PB PC P7 IC | 0 |
| 2004 | PT-2300 | 112 | 180 | PB PC | 0 |
| 2007 | PT-2420PC | 128 | 180 | PB | 0 |
| 2011 | PT-2450PC | 128 | 180 | PB | 0 |
| 2019 | PT-1950 | 112 | 180 | PB | 0 |
| 201f | PT-2700 | 128 | 180 | PC | 0 |
| 202c | PT-1230PC | 128 | 180 | – | 0 |
| 202d | PT-2430PC | 128 | 180 | – | 0 |
| 2030 | PT-1230PC (PLite Mode) | 128 | 180 | PL | 0 |
| 2031 | PT-2430PC (PLite Mode) | 128 | 180 | PL | 0 |
| 2041 | PT-2730 | 128 | 180 | – | 0 |
| 205e | PT-H500 | 128 | 180 | PB PC | 0 |
| 205f | PT-E500 | 128 | 180 | PB | 0 |
| 2060 | PT-E550W | 128 | 180 | UR | 0 |
| 2061 | PT-P700 | 128 | 180 | PB P7 PC | 0 |
| 2062 | PT-P750W | 128 | 180 | PB P7 | 0 |
| 2064 | PT-P700 (PLite Mode) | 128 | 180 | PL | 0 |
| 2065 | PT-P750W (PLite Mode) | 128 | 180 | PL | 0 |
| 2073 | PT-D450 | 128 | 180 | IC | 0 |
| 2074 | PT-D600 | 128 | 180 | PB | 0 |
| 2083 | PT-P900 | 560 | 360 | PB P7 IC PC | −8 |
| 2085 | PT-P900Wc | 560 | 360 | PB P7 IC PC | −8 |
| 2086 | PT-P950NW | 560 | 360 | PB P7 IC PC | −8 |
| 20af | PT-P710BT | 128 | 180 | PB PC | 0 |
| 20c7 | PT-P910BT | 560 | 360 | PB P7 IC PC | −8 |
| 20df | PT-D410 | 128 | 180 | IC PC DM | 0 |
| 20e0 | PT-D460BT | 128 | 180 | P7 IC PC DM | 0 |
| 20e1 | PT-D610BT | 128 | 180 | P7 IC PC DM | 0 |
| 2201 | PT-E310BT | 128 | 180 | P7 IC DM | 0 |
| 2203 | PT-E560BT | 128 | 180 | P7 IC DM | 0 |

Reihenfolge der Tabelle = Reihenfolge in `--list-supported`.

**Nachtrag 2026-12-05: Brother-Referenzen je Modell** (`docs/brother-references.md`; die Werte der Tabelle oben bleiben unverändert):

| PID | Name | Brother Raster Command Reference | Modellcode Status-Byte 4 | Mindestbandlänge (Q-103) |
|---|---|---|---|---|
| 205e | PT-H500 | PT-H500/P700/E500, 1.11 | `64` | 24,5 mm |
| 205f | PT-E500 | PT-H500/P700/E500, 1.11 | `65` | 24,5 mm |
| 2060 | PT-E550W | PT-E550W/P750W/P710BT, 1.02 (Anhang F) | `66` | 24,5 mm |
| 2061 | PT-P700 | PT-H500/P700/E500, 1.11 | `67` | 24,5 mm |
| 2062 | PT-P750W | PT-E550W/P750W/P710BT, 1.02 (Anhang F) | `68` | 24,5 mm |
| 2083 | PT-P900 | PT-P900/P900W/P950NW/P910BT, 1.02 | `71` | 27 mm |
| 2085 | PT-P900Wc | PT-P900/P900W/P950NW/P910BT, 1.02 (als "PT-P900W") | `69` | 27 mm |
| 2086 | PT-P950NW | PT-P900/P900W/P950NW/P910BT, 1.02 | `70` | 27 mm |
| 20af | PT-P710BT | PT-E550W/P750W/P710BT, 1.02 (Anhang F) | – | 24,5 mm |
| 20c7 | PT-P910BT | PT-P900/P900W/P950NW/P910BT, 1.02 | `78` | 27 mm |
| 2201 | PT-E310BT | PT-E310BT/E510/E560BT, 1.00 | `7D` | 24,7 mm |
| 2203 | PT-E560BT | PT-E310BT/E510/E560BT, 1.00 | `7F` | 24,7 mm |

Die Mindestbandlänge (Ref. 2.3.4, Lage des Schneiders) steht im Code als `min_tape_cmm` in der Gerätetabelle; Modelle ohne Wert zeigen keine Mindestlänge (FA-INF-01, FA-PRV-01, Q-103). Die Referenzen bestätigen die USB-PIDs `205e`, `205f`, `2061` und `2085` sowie beim PT-P900Wc 560 Pins, 360 dpi, die Bandtabelle bei 360 dpi (Anhang B) und `pin_offset` −8 (Ränder links/rechts unterscheiden sich bei jeder Bandbreite um 16 Pins). Nur die Brother-Referenz (Anhang F) ist normativ; die anderen Referenzen sind Dokumentation (Q-100). Für alle übrigen Modelle der Tabelle veröffentlicht Brother keine Raster-Referenz (beim PT-9700PC laut Brother unterstützt, aber nicht freigegeben).

**Aufgenommen nach Q-99** (2026-12-05): PT-P900, PT-P950NW und PT-P910BT mit den Werten und Flags des PT-P900Wc (gleiche Familie, gleiche Referenz: 560 Pins, 360 dpi, Ränder um 8 Pins verschoben); ungetestet. Der PT-P910BT wird über Bluetooth wie die anderen Modelle mit `--model` und Warnung unterstützt (FA-BT-02).

**Kandidat** (noch nicht in der Tabelle, Q-99): PT-E510, 128 Pins, 180 dpi, Flags wie PT-E560BT (P7 IC DM), `pin_offset` 0, Modellcode `7E` (Referenz PT-E310BT/E510/E560BT). Die USB-PID steht weder in der Referenz noch in `usb.ids`; der Eintrag folgt, sobald sie von einem Gerät (`lsusb`) bekannt ist.

## Anhang B: Bandtabelle

| Status-mm | Band | px @180 dpi | px @360 dpi | Rand mm |
|---|---|---|---|---|
| 4 | 3,5 mm | 24 | 48 | 0,5 |
| 6 | 6 mm | 32 | 64 | 1,0 |
| 9 | 9 mm | 52 | 106 | 1,0 |
| 12 | 12 mm | 76 | 150 | 2,0 |
| 18 | 18 mm | 120 | 234 | 3,0 |
| 21 | 21 mm | 124 | 248 | 3,0 |
| 24 | 24 mm | 128 | 320 | 3,0 |
| 36 | 36 mm | 192 | 454 | 4,5 |

## Anhang C: Statusantwort (32 Bytes)

| Byte | Feld |
|---|---|
| 0 | Print head mark (`0x80`) |
| 1 | Grösse (`0x20`) |
| 2 | Brother-Code (`B`) |
| 3 | Serien-Code |
| 4 | Modell |
| 5 | Land |
| 6–7 | reserviert |
| 8–9 | Fehler (uint16, little endian) |
| 10 | Bandbreite mm |
| 11 | Medientyp |
| 12 | ncol |
| 13 | Fonts |
| 14 | JP-Fonts |
| 15 | Modus |
| 16 | Dichte |
| 17 | Medienlänge |
| 18 | Statustyp |
| 19 | Phasentyp |
| 20–21 | Phasennummer |
| 22 | Benachrichtigungsnummer |
| 23 | exp |
| 24 | Bandfarbe |
| 25 | Textfarbe |
| 26–29 | Hardware-Einstellungen |
| 30–31 | reserviert |

## Anhang D: Statustexte

**Medientyp:** `00` No media, `01` Laminated tape, `03` Non-laminated tape, `04` Fabric tape, `11` Heat-shrink tube, `13` Flexi tape, `14` Flexible ID tape, `15` Satin tape, `17` Heat-shrink tube, `ff` Incompatible tape, sonst `unknown`.

**Bandfarbe:** `01` White, `02` Other, `03` Clear, `04` Red, `05` Blue, `06` Yellow, `07` Green, `08` Black, `09` Clear, `20` Matte White, `21` Matte Clear, `22` Matte Silver, `23` Satin Gold, `24` Satin Silver, `30` Blue (TZe-5[345]5), `31` Red (TZe-435), `40` Fluorescent Orange, `41` Fluorescent Yellow, `50` Berry Pink (TZe-MQP35), `51` Light Gray (TZe-MQL35), `52` Lime Green (TZe-MQG35), `60` Yellow, `61` Pink, `62` Blue, `70` Heat-shrink Tube, `71` Heat-shrink Tube white, `90` White(Flex. ID), `91` Yellow(Flex. ID), `f0` Cleaning, `f1` Stencil, `ff` Incompatible, sonst `unknown`.

**Textfarbe:** `01` White, `02` Other, `04` Red, `05` Blue, `08` Black, `0a` Gold, `62` Blue(F), `f0` Cleaning, `f1` Stencil, `ff` Incompatible, sonst `unknown`.

## Anhang E: Optionen des Label Makers

Zuordnung der Optionen aus `pt-label-maker` / `pt-label-printer` / `pt-barcode-label`. Kurzoptionen, die in `ptouch-print` schon belegt sind, gibt es nur in Langform oder mit anderer Kurzoption.

| Label Maker | Hier | Bemerkung |
|---|---|---|
| `-v`, `--verbose` | `--debug` | |
| `-B`, `--bluetooth-address` | `-B`, `--bluetooth-address` | |
| `-C`, `--bt-channel` | `-N`, `--bt-channel` | `-C` ist `--cut` |
| `-U`, `--usb` | `-U`, `--usb` | Label Maker nur PT-P710BT; hier alle Geräte aus Anhang A |
| `-L`, `--lp` | `-L`, `--lp` | |
| `--lp-dpi`, `--lp-width-px`, `--lp-options` | gleich | |
| `-c`, `--copies` | `--copies` | `-c` ist `--cutmark` |
| `-T`, `--tape-mm` | – | Bandbreite kommt aus dem Druckerstatus; ohne Drucker `--force-tape-width` |
| `-s`, `--save-only` + `--filename` | `-w <datei>` | Kein automatischer Dateiname |
| `-P`, `--preview` | `-P`, `--preview` | |
| `--maxlen-px`, `--maxlen-inches`, `--maxlen-mm` | gleich | |
| `--max-font-size` | gleich | |
| `--fixed-len-px` | gleich | |
| `-r`, `--rotate` | `-r`, `--rotate` | |
| `-R`, `--rotate-repeat` | `-R`, `--rotate-repeat` | |
| `-F`, `--flag` | `-F`, `--flag` | |
| `--cable-diameter-mm`, `--cable-diameter-inches` | gleich | |
| `--no-fold-marks` | gleich | |
| `-W`, `--wrap` | `-W`, `--wrap` | |
| `-f`, `--font-filename`, Umgebung `PT_FONT_FILE` | `--font` | `PT_FONT_FILE` wird nicht ausgewertet |
| `-a`, `--align` (Default `center`) | `-a`, `--align` (Default `left`) | Default von `ptouch-print` bleibt; gilt ab seiner Stelle bis zum nächsten `-a` (Q-91) |
| `-p`, `--patch-panel` | – | Nicht übernommen (`-p` ist `--pad`); bei Bedarf später als `--patch-panel` |
| Positionsargumente (Texte, Bilder) | Positionsargumente (nur Text), `-t`, `-n`, `-i`, `-I` | Version 1: Positionsargumente sind immer Text, Bilder mit `-i`/`-I`; später erkennen Positionsargumente Bilder an der Endung `.png` (FA-CLI-01, Q-44) |
| Barcode: `-S`, `-t`/`--no-text`, `-R`/`--barcode-ratio`, `-M`/`--max-text`, `--min-bar-height-mm`, `-F` | Kapitel 15 (später) | Langformen mit Präfix `--barcode-…` |

## Anhang F: Auszug Brother-Referenz (PT-E550W/P750W/P710BT, Version 1.02)

Eigene Zusammenfassung zur Navigation; massgeblich ist das Original (NFA-13). Abschnittsnummern beziehen sich auf die Referenz.

**Befehle** (Ref. 3, 4):

| Befehl | Bytes | Parameter / Hinweis | Ref. |
|---|---|---|---|
| Invalidate | `00` | 100 Bytes zu Beginn des Jobs; danach Initialize | 2.1, 4 |
| Initialize | `1B 40` | setzt Moduseinstellungen zurück, bricht Druck ab | 4 |
| Status information request | `1B 69 53` | Antwort 32 Bytes; nicht während des Drucks senden; laut Referenz nicht PT-E550W/P750W | 4 |
| Switch dynamic command mode | `1B 69 61 n` | `01` = Raster (immer setzen); `00` ESC/P, `03` Template (nicht PT-P710BT) | 4 |
| Switch automatic status notification | `1B 69 21 n` | `00` melden (Default), `01` nicht melden; nur PT-P710BT | 4 |
| Print information | `1B 69 7A n1…n10` | n1 Gültigkeit (`02` Typ, `04` Breite, `08` Länge, `40` Qualität (unbenutzt), `80` Recover); n2 Medientyp; n3 Breite mm; n4 Länge mm (normal `00`); n5–n8 Anzahl Rasterzeilen (LE); n9 `00` erste Seite, `01` weitere; n10 `00` | 4 |
| Various mode settings | `1B 69 4D n` | Bit 6 Auto-Cut, Bit 7 Spiegeln, Bits 0–5 unbenutzt | 4 |
| Cut each * labels | `1B 69 41 n` | n = 1…99 (Default 1); nicht PT-P710BT | 4 |
| Advanced mode settings | `1B 69 4B n` | Bit 2 Half-Cut (nicht PT-P710BT), Bit 3 No-Chain (1 = nach letzter Seite vorschieben/schneiden), Bit 4 Spezialband (kein Schnitt), Bit 6 hohe Auflösung, Bit 7 kein Pufferlöschen | 4 |
| Specify margin amount | `1B 69 64 n1 n2` | Rand in Dots = n1 + n2·256 | 2.3.3, 4 |
| Select compression mode | `4D n` | `00` keine, `02` TIFF (PackBits), `01` reserviert | 4 |
| Raster graphics transfer | `47 n1 n2 d1…dk` | k = n1 + n2·256; ohne Kompression k = 16 | 2.3.5, 4 |
| Zero raster graphics | `5A` | leere Zeile, nur im TIFF-Modus | 2.1, 4 |
| Print command | `0C` | Ende jeder Seite ausser der letzten | 4 |
| Print command with feeding | `1A` | Ende der letzten Seite | 4 |

**Druckbereich TZe-Band, 128 Pins, 16 Bytes je Rasterzeile** (Ref. 2.3.5; Rasterzeile MSB zuerst):

| Band | Status-mm | Pins linker Rand | Pins Druckbereich | Pins rechter Rand |
|---|---|---|---|---|
| 3,5 mm | 4 | 52 | 24 | 52 |
| 6 mm | 6 | 48 | 32 | 48 |
| 9 mm | 9 | 39 | 50 | 39 |
| 12 mm | 12 | 29 | 70 | 29 |
| 18 mm | 18 | 8 | 112 | 8 |
| 24 mm | 24 | 0 | 128 | 0 |

Schrumpfschlauch (Ref. 2.3.5): HS 5,8 / 8,8 / 11,7 / 17,7 / 23,6 / 5,2 / 9,0 / 11,2 / 21,0 mm → 28 / 48 / 66 / 106 / 128 / 20 / 44 / 50 / 120 Pins Druckbereich (Ränder je symmetrisch).

**Auflösung, Rand, Länge** (Ref. 2.3.1, 2.3.3, 2.3.4):

| | 180 × 180 dpi | 180 × 360 dpi (hohe Auflösung) |
|---|---|---|
| Rand (min … max) | 14 … 900 Dots (2 … 127 mm) | 28 … 1800 Dots |
| Länge TZe (min … max) | 31 … 7086 Dots (4,4 … 1000 mm) | 60 … 14172 Dots |
| Länge Schrumpfschlauch | 31 … 3543 Dots (… 500 mm) | – |

Mechanisch bedingt beträgt die kürzeste ausgegebene Bandlänge 24,5 mm (Ref. 2.3.4).

**Status** (Ref. 4 "ESC i S"): Felder wie Anhang C (Byte 3 Serien-Code `30`, Byte 4 Modell: PT-E550W `66`, PT-P750W `68`; Byte 14 reserviert). Statustyp `03` "Exit IF mode" ist unbenutzt. Phasentyp `00` Bearbeiten (Phase `0000` empfangsbereit, `0001` Vorschub), `01` Drucken (Phase `0000` druckt, `0014` Deckel offen beim Empfang). Medientypen der Referenz: `00`, `01`, `03`, `11` (HS 2:1), `17` (HS 3:1), `FF`.

**Ablauf** (Ref. 1, 2.1, 5): Invalidate → Initialize → Statusabfrage und Prüfung → je Seite Steuercodes (Raster-Modus, Auto-Status, Print-Info, Various Mode, Cut-each, Advanced Mode, Rand, Kompression) → Rasterzeilen → `0C`/`1A` → auf "Printing completed" warten. Über USB beginnt der Drucker bei unkomprimierten Daten schon während des Empfangs zu drucken (Concurrent Printing), sonst nach Empfang einer Seite (Buffered Printing).
