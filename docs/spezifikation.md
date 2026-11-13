# Spezifikation ptouch-print

Stand: 2026-11-13, abgeleitet aus der C-Implementierung (Branch `halfmark_1`).
Zweck: Grundlage für eine Neuimplementierung in Rust mit identischer Kommandozeile.

Begriffe:
- **MUSS / SOLL / KANN** nach RFC 2119.
- **Bandbreite / `print_width`**: druckbare Höhe quer zum Band in Pixeln.
- **Länge / x-Richtung**: Richtung des Bandvorschubs. Ein Bild ist `Länge × print_width` Pixel groß; jede Bildspalte ist eine Rasterzeile des Druckers.
- **Job**: ein Druckbefehl aus der Kommandozeile (Text, Bild, Cutmark, Padding).

Anforderungen haben eine ID (`FA-…` funktional, `NFA-…` nicht funktional), damit Tests darauf verweisen können.

---

## 1. Überblick

`ptouch-print` druckt Labels auf Brother-P-Touch-Druckern direkt über USB (libusb, ohne CUPS). Es setzt Texte, Bilder und Markierungen in der Reihenfolge der Kommandozeile zu einem Schwarzweiß-Bild zusammen und sendet es als Rasterdaten an den Drucker oder speichert es als PNG.

Ablauf:

```mermaid
flowchart TD
    A[Argumente parsen und validieren] --> B{--force-tape-width?}
    B -- nein --> C[Drucker öffnen, init, Status lesen<br/>print_width = min(Band-px, Druckkopf-px)]
    B -- ja --> D[print_width = forced]
    C --> E{--cut?}
    D --> E
    E -- ja --> F[Leerer Druck + Schnitt, Ende]
    E -- nein --> G{--info?}
    G -- ja --> H[Infos ausgeben, Exit 0]
    G -- nein --> I[Jobs der Reihe nach rendern und anhängen]
    I --> J{--middlemark?}
    J -- ja --> K[Mittenmarkierung zeichnen]
    J -- nein --> L
    K --> L{--writepng?}
    L -- ja --> M[PNG schreiben]
    L -- nein --> N[copies x drucken + finalisieren]
```

---

## 2. Kommandozeile

### FA-CLI-01 Allgemeines Verhalten
- Optionen MÜSSEN in Kurz- (`-t X`, `-tX`) und Langform (`--text X`, `--text=X`) akzeptiert werden.
- Kurzoptionen ohne Argument MÜSSEN kombinierbar sein (`-cM`).
- Eindeutige Abkürzungen von Langoptionen MÜSSEN akzeptiert werden (argp-Verhalten, z. B. `--middle` für `--middlemark`).
- Positionsargumente sind nicht erlaubt → Fehler `No arguments supported`, Exit 1.
- Unbekannte Optionen → Fehlermeldung + Hinweis auf `--help`/`--usage`, Exit 64.
- Die **Reihenfolge** der Druckbefehle (Gruppe „print commands“, siehe FA-CLI-03) MUSS erhalten bleiben; sie bestimmt die Reihenfolge auf dem Label.
- Globale Optionen (alle außer Druckbefehlen) gelten für den ganzen Ausdruck, egal wo sie stehen. Bei Mehrfachangabe gewinnt die **letzte**.

### FA-CLI-02 Allgemeine Optionen

| Kurz | Lang (Aliase) | Argument | Default | Bedeutung |
|---|---|---|---|---|
| | `--debug` | – | aus | Debug-Ausgaben |
| | `--font` | `<file>` oder `<name>` | `DejaVuSans` | Font als Datei oder fontconfig-Name/-Muster |
| | `--font-size` (`--fontsize`) | `<size>` | 0 = automatisch | Feste Fontgröße in pt |
| | `--font-margin` (`--fontmargin`) | `<size>` | 0 | Rand oben/unten in px für die automatische Fontgröße |
| `-w` | `--write-png` (`--writepng`) | `<file>` | – | PNG schreiben statt drucken |
| | `--force-tape-width` | `<px>` | 0 | Bandbreite in px vorgeben (ohne Drucker) |
| | `--copies` | `<number>` | 1 | Anzahl identischer Ausdrucke |
| | `--timeout` | `<seconds>` | 1 | Wartezeit auf Statusantwort, 0 = unendlich |

Zahlen werden wie `strtol(…, 10)` gelesen: ungültige Eingaben ergeben 0, führende Ziffern werden übernommen.

### FA-CLI-03 Druckbefehle (reihenfolgeabhängig)

| Kurz | Lang | Argument | Bedeutung | Spezifikation |
|---|---|---|---|---|
| `-t` | `--text` | `<text>` | Neuer Textblock | FA-TXT |
| `-n` | `--newline` | `<text>` | Zeile(n) an vorherigen Textblock anhängen | FA-TXT-02 |
| `-i` | `--image` | `<file>` | PNG-Bild, nicht skaliert | FA-IMG-01 |
| `-I` | `--image-scaled` | `<file>` | PNG-Bild, verkleinert falls höher als Band | FA-IMG-02 |
| `-c` | `--cutmark` | – | Gestrichelte Schnittmarke | FA-MRK-01 |
| `-p` | `--pad` | `<n>` | n px Leerraum | FA-MRK-02 |

### FA-CLI-04 Globale Druckschalter (nicht reihenfolgeabhängig, obwohl in Gruppe „print commands“)

| Kurz | Lang | Argument | Bedeutung | Spezifikation |
|---|---|---|---|---|
| `-m` | `--markdown` | – | Texte als Markdown interpretieren | FA-MD |
| `-M` | `--middlemark` | – | Mittenmarkierung oben/unten | FA-MRK-03 |
| `-C` | `--cut` | – | Sofort schneiden, sonst nichts | FA-CUT |
| | `--chain` | – | Kein Vorschub/Schnitt am Ende | FA-PRN-04 |
| | `--precut` | – | Schnitt vor dem Label | FA-PRN-03 |
| `-a` | `--align` | `l`/`left`, `c`/`center`, `r`/`right` | Ausrichtung mehrzeiliger Texte | FA-TXT-05 |

`-a` mit unbekanntem Wert: Meldung `unknown alignment, defaulting to left`, weiter mit links.

### FA-CLI-05 Weitere Befehle

| Kurz | Lang | Bedeutung |
|---|---|---|
| `-h`, `-?` | `--help` | Hilfe ausgeben, Exit 0. `-h` erscheint nicht als eigene Zeile in der Hilfe. |
| | `--usage` | Kurzübersicht, Exit 0 |
| `-V` | `--version` | `ptouch-print <VERSION>` (aus `git describe`), Exit 0 |
| | `--info` | Drucker- und Bandinfos ausgeben, Exit 0 (FA-INF) |
| | `--list-supported` | Unterstützte Drucker auflisten, sofort Exit 0 (FA-INF-02) |

Hilfe, Usage, Version und `--list-supported` werden sofort beim Parsen ausgeführt und haben damit Vorrang vor allen Validierungen.

Hilfetext-Kopf: `ptouch-print is a command line tool to print labels on Brother P-Touch printers on Linux.`; Bug-Adresse `Dominic Radermacher <dominic@familie-radermacher.ch>`.

### FA-CLI-06 Validierung nach dem Parsen
Alle Prüfungen laufen nach dem Einlesen aller Optionen (Reihenfolge unabhängig). Verstöße → Meldung `ptouch-print: <Text>: <strerror>` auf stderr, Exit 1.

| ID | Bedingung | Meldung |
|---|---|---|
| V1 | `--force-tape-width` ohne `-w` | `Option --writepng missing` |
| V2 | `--force-tape-width` mit `--info` | `Options --force_tape_width and --info can't be used together` |
| V3 | `-C` zusammen mit irgendeiner Option außer `--timeout`, `--debug` | `Option --cut can only be combined with --timeout and --debug` |
| V4 | `-m` und `--font` enthält `/` oder endet (case-insensitiv) auf `.ttf`, `.otf`, `.pfb` | `Option --markdown requires a font name, not a font file` |
| V5 | Ein Textblock hat mehr als 4 Textzeilen (mit `-m` zählen Trennlinien nicht mit) | `Only up to 4 lines are supported` |
| V6 | Ein Textblock hat mehr als 7 Einträge (schon beim Parsen) | wie V5 |

---

## 3. Text

### FA-TXT-01 Textblock
- `-t` erzeugt immer einen neuen Textblock.
- Der Text wird an `\n` (zwei Zeichen Backslash + n) und an echten Zeilenumbrüchen in Zeilen zerlegt; es gilt das jeweils zuerst vorkommende Trennzeichen.

### FA-TXT-02 Anhängen mit `-n`
- `-n` hängt seine Zeile(n) an den letzten Job an, wenn dieser ein Textblock ist; sonst entsteht ein neuer Textblock.
- Auch `-n` zerlegt an `\n`/Zeilenumbruch.

### FA-TXT-03 Font
- Der Font wird über fontconfig aufgelöst; `--font` darf ein Name/Muster (`DejaVuSans`, `DejaVuSans:bold`) oder ein Dateipfad sein.
- Ist fontconfig nicht verfügbar: Warnung `warning: font config not available`, weiter.
- Gerendert wird immer mit **180 dpi** (horizontal und vertikal), unabhängig von der Druckerauflösung, ohne Antialiasing, in Schwarz.

### FA-TXT-04 Fontgröße
- Mit `--font-size N > 0`: Größe N; Ausgabe `setting font size=N`. Ist zusätzlich `--font-margin` gesetzt: `ignoring setting font margin=M`.
- Sonst automatisch, für jede Zeile:
  - Zielhöhe `want = (print_width − 2·font_margin) / Zeilenanzahl` (Ganzzahldivision).
  - Messtext = Zeile + ``!"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\]^_`abcdefghijklmnoprqstuvwxyz{|}~``.
  - Beginnend bei 4 pt aufwärts: größte Größe, bei der die Höhe des Begrenzungsrechtecks des Messtexts ≤ `want` ist.
  - Passt keine Größe → `could not estimate needed font size`, Rendern scheitert.
- Verwendet wird das Minimum über alle Zeilen; Ausgabe `choosing font size=N`.

### FA-TXT-05 Layout (ohne Markdown)
- `max_height` = größte Höhe des Begrenzungsrechtecks der Zeilen (ohne Messzusatz).
- `max_height · Zeilen > print_width` → `Font size N too large for L lines`, Rendern scheitert.
- Bildlänge = größte Zeilenbreite (Breite des Begrenzungsrechtecks).
- `unused = print_width − max_height · Zeilen`.
- Grundlinie der Zeile i (0-basiert): `i · (print_width / Zeilen) + max_height − ofs + (unused / Zeilen) / 2`.
  - `ofs` = untere Kante des Zeilentexts minus untere Kante von `"z"` (Unterlängen-Korrektur).
- x-Start: `−brect_links + Ausrichtungsversatz`; Versatz: links 0, zentriert `(Länge − Zeilenbreite)/2`, rechts `Länge − Zeilenbreite`.
- Fehler → `could not render text`, Exit 1.

---

## 4. Markdown (`-m`)

### FA-MD-01 Geltungsbereich
- Gilt für alle Textblöcke (`-t`/`-n`), unabhängig von der Position von `-m`.
- Jede Zeile wird **für sich** geparst; Formatierungen reichen nie über Zeilen hinweg.
- Alles, was nicht in FA-MD-02…05 genannt ist, ist normaler Text (z. B. `# x`, `1. x`, `> x`, `` `x` ``, `[a](b)`).

### FA-MD-02 Inline-Formatierungen

| Syntax | Stil |
|---|---|
| `**x**`, `__x__` | fett |
| `*x*`, `_x_` | kursiv |
| `++x++` | unterstrichen |
| `~~x~~` | durchgestrichen |

- Stile sind Bitflags und frei kombinierbar/verschachtelbar (`***x***`, `**_x_**`, `~~**x**~~`).
- Erkennung von links nach rechts; an jeder Position werden die Marker in der Reihenfolge `**`, `__`, `~~`, `++`, `*`, `_` geprüft, der erste gültige gewinnt.
- **Öffnen** ist gültig, wenn: Zeichen danach existiert und kein Leerzeichen ist UND später (frühestens 1 Zeichen nach dem Marker) ein gültiger schließender gleicher Marker existiert (escapte Zeichen werden beim Suchen übersprungen).
- **Schließen** (Stil ist aktiv) ist gültig, wenn das Zeichen davor kein Leerzeichen ist (Zeilenanfang gilt als Leerzeichen).
- Für `_`/`__` zusätzlich: Öffnen nur, wenn das Zeichen davor nicht alphanumerisch ist; Schließen nur, wenn das Zeichen danach nicht alphanumerisch ist (`snake_case` bleibt Text).
- Ungültige Marker sind normaler Text (z. B. `**offen x`).

### FA-MD-03 Escapes
`\` gefolgt von einem Zeichen aus `` \ * _ ~ + ! [ ] ( ) `` ergibt das Zeichen als Text. Andere Backslashes bleiben erhalten.

### FA-MD-04 Trennlinie
- Eine Zeile, die (Leerzeichen ignoriert) aus mindestens 3 gleichen Zeichen `-`, `*` oder `_` besteht, ist eine Trennlinie.
- Sie belegt keinen Zeilenplatz; bis zu 4 Textzeilen + 3 Trennlinien.
- Trennlinie als erster oder letzter Eintrag oder zwei direkt hintereinander → `a horizontal rule must be placed between two lines of text`, Rendern scheitert.
- Zeichnung: zwischen Textzeile i und i+1 auf `y = (i+1) · (print_width / Zeilen)`, Zeilen `y−1` und `y`, über die ganze Bildlänge.

### FA-MD-05 Bilder
- Syntax `![alt](pfad)`; der Pfad reicht bis zur ersten `)`; Leerzeichen/Klammern im Pfad werden nicht unterstützt. Alt-Text wird ignoriert.
- Präfix `file://` wird entfernt. Enthält der Rest `://` → `only local image paths are supported: <pfad>`, Rendern scheitert.
- Laden wie FA-IMG-03; Fehler → `could not load image '<pfad>'`.
- Das Bild wird auf `max_height` skaliert (auch vergrößert, Seitenverhältnis bleibt) und in Schwarzweiß umgewandelt (FA-IMG-04).
- Das Bild steht mit der Unterkante auf der Grundlinie der Zeile.
- Unvollständige Syntax (`![a](x` ohne `)`) ist normaler Text.

### FA-MD-06 Rendering
- Stilvarianten über fontconfig: `<font>`, `<font>:bold`, `<font>:italic`, `<font>:bold:italic`.
- Automatische Fontgröße wie FA-TXT-04 auf Basis des reinen Texts der Zeile; enthält die Zeile fetten Text, wird mit der fetten Variante gemessen.
- `max_height` aus dem reinen Text mit der normalen Variante; enthalten alle Zeilen nur Bilder, gilt `max_height = print_width / Zeilen`.
- Abschnittsbreite = Vorschub inkl. Leerzeichen am Ende (gemessen als Breite von `text + "|"` minus Breite von `"|"`); beim letzten Abschnitt einer Zeile zählt die rechte Kante der sichtbaren Zeichen. Zeilenbreite = Summe; Bildlänge = größte Zeilenbreite.
- Grundlinie und Ausrichtung wie FA-TXT-05 (ohne `−brect_links`-Korrektur).
- Strichstärke `t = max(1, max_height / 15)`.
  - Unterstreichen: Rechteck von `Grundlinie + t` bis `Grundlinie + 2t − 1` über die Abschnittsbreite.
  - Durchstreichen: Rechteck ab `Grundlinie − xh/2 − t/2`, Höhe t; `xh` = Höhe des Begrenzungsrechtecks von `"x"`.

---

## 5. Bilder

### FA-IMG-01 `-i` / `--image`
Bild laden (FA-IMG-03), in Schwarzweiß umwandeln (FA-IMG-04), **ohne** Skalierung anhängen. Ist es höher als das Band, scheitert der Druck (FA-PRN-02); PNG-Ausgabe ist möglich.

### FA-IMG-02 `-I` / `--image-scaled`
Wie `-i`, aber ist das Bild höher als `print_width`, wird es auf `print_width` verkleinert (Seitenverhältnis bleibt, Breite mind. 1 px). Kleinere Bilder werden nicht vergrößert.

### FA-IMG-03 Laden
- Pfad `-` liest von stdin (ohne Formatprüfung).
- Sonst nur PNG (Signatur `89 50 4E 47 0D 0A 1A 0A` in den ersten 8 Bytes; Datei muss mind. 10 Bytes haben).
- Fehler → `failed to load image file`, Exit 1.

### FA-IMG-04 Schwarzweiß-Umwandlung
- Jedes PNG (Palette, Graustufen, RGB, mit/ohne Alpha) wird akzeptiert.
- Bei Skalierung zuerst hochwertiges Resampling (bilinear/bikubisch) in Echtfarben.
- Pro Pixel: transparente Palettenfarbe → weiß; sonst `lum = (299·R + 587·G + 114·B) / 1000`, Alpha auf Weiß verrechnet `lum = (lum·(127−a) + 255·a) / 127` (gd-Alpha 0 = deckend … 127 = transparent); `lum < 128` → schwarz.
- Ergebnis: 1-Bit-Bild (Index 0 weiß, 1 schwarz).

---

## 6. Markierungen und Leerraum

### FA-MRK-01 Cutmark `-c`
Bild 9 px lang; senkrechte gestrichelte Linie bei x = 5 über die ganze Bandbreite; Muster periodisch 6 px ab y = 0: 3 px weiß, 3 px schwarz (schwarz bei `y mod 6 ∈ {3,4,5}`).

### FA-MRK-02 Padding `-p n`
Weißes Bild der Länge n; n außerhalb 1…256 (inkl. nicht numerisch) → 1.

### FA-MRK-03 Mittenmarkierung `-M`
- Wird nach allen Jobs auf das fertige Bild gezeichnet; Position unabhängig von der Stelle auf der Kommandozeile.
- Länge `L = round(180 / 25.4) = 7` px (1 mm bei 180 dpi).
- x = Bildlänge / 2 (Ganzzahl). Linie von y = 0 bis L−1 und von `print_width − L` bis `print_width − 1`, Strichmuster wie FA-MRK-01 (Phase relativ zum Linienanfang).
- Ohne andere Jobs: eigenes weißes Bild der Länge L mit der Markierung.

---

## 7. Zusammensetzen und Ausgabe

### FA-OUT-01 Zusammensetzen
Jobs werden in Reihenfolge gerendert und horizontal aneinandergehängt. Höhe = Maximum der Teilbilder, oben ausgerichtet, Rest weiß.

### FA-OUT-02 PNG-Ausgabe `-w`
- Bild als 1-Bit/Palette-PNG schreiben; Auflösung = Drucker-dpi (ohne Drucker: Default der Bildbibliothek).
- Ausgabe `printing '<file>' requires X.X mm of tape` (Länge / Auflösung · 25.4).
- Schreibfehler → `writing image '<file>' failed`.
- Kein Bild (keine Jobs, kein `-M`) → nichts schreiben, Exit 0.

### FA-OUT-03 Druck
Für jede Kopie: FA-PRN-02 senden, dann finalisieren mit `chain = --chain ODER nicht letzte Kopie` (FA-PRN-04). Finalisierungsfehler → `ptouch_finalize(<chain>) failed`, Exit 2.

---

## 8. Druckerkommunikation

### FA-USB-01 Gerätesuche
- Alle USB-Geräte durchsuchen; erstes Gerät aus der Gerätetabelle (Anhang A) gewinnt. Ausgabe auf stderr: `<Name> found on USB bus <b>, device <d>`.
- P-Lite-Modus-Geräte → Hinweis (Schalter von EL auf E bzw. PLite-Taste ~2 s), Fehler.
- `FLAG_UNSUP_RASTER` → `Unfortunately, that printer currently is unsupported (it has a different raster data transfer)`, Fehler.
- Kein Gerät → `No P-Touch printer found on USB (remember to put switch to position E)`, Exit 5.
- Interface 0; aktiven Kernel-Treiber lösen; Interface beanspruchen. Bulk-OUT-Endpunkt `0x02`, Bulk-IN `0x81`. Pakete max. 128 Bytes; Schreiben ohne Timeout; unvollständiges Schreiben ist ein Fehler.

### FA-USB-02 Initialisierung
100 × `0x00` gefolgt von `1B 40` (ESC @), ein Paket (102 Bytes). Fehler nur als Meldung `ptouch_init() failed`, kein Abbruch.

### FA-USB-03 Status
- Senden `1B 69 53` (ESC i S); dann alle 100 ms bis zu 32 Bytes von `0x81` lesen, bis Daten kommen.
- Abbruch nach `timeout · 10` Versuchen (bei `timeout = 0` nie) → `timeout (N sec) while waiting for status response`.
- Gültig: 32 Bytes, Byte 0 = `0x80`, Byte 1 = `0x20`. Feldaufbau siehe Anhang C.
- Bandbreite in px aus Byte 10 (mm) über die Bandtabelle (Anhang B) je nach dpi (180 → `px`, 360 → `px360`, sonst Meldung `printer with N dpi not supported`), begrenzt auf `max_px`. Unbekannte Breite → `unknown tape width of Nmm, please report this.` (px = 0).
- 16 Bytes → Rohdaten ausgeben; andere Länge → `read error: got N instead of 32 bytes`; falsche Kennung → Rohdaten ausgeben, einmal nachlesen. Alle Fälle: `ptouch_getstatus() failed`, Exit 1.
- `print_width = min(Bandbreite px, max_px)`.

### FA-PRN-01 Rasterzeile kodieren
- Zeilenpuffer `max_px / 8` Bytes, alle 0.
- Druckpixel i (0 = unterste Bildzeile) setzt Bit `p = offset + i`: Byte `(Puffergröße − 1) − p/8`, Bit `p mod 8`. Pixel außerhalb des Puffers werden ignoriert.
- `offset = max_px/2 − Bildhöhe/2 + pin_offset`.
- Senden: Mit `FLAG_RASTER_PACKBITS`: `47 (len+1) 00 (len−1) <daten>` (ein unkomprimierter PackBits-Lauf); sonst `47 len 00 <daten>`.

### FA-PRN-02 Druckablauf (ein Bild)
1. Bildhöhe > Bandbreite → `image is too large (WpX x HpX)` + `maximum printing width for this tape is Npx`, Abbruch.
2. Ausgabe `image size (WpX x HpX)`.
3. `FLAG_RASTER_PACKBITS` → `4D 02`.
4. Rasterstart: mit `FLAG_P700_INIT` `1B 69 61 01` und danach einen Status (32 Bytes, 1 s Timeout) verwerfen; sonst `1B 69 52 01`.
5. `FLAG_USE_INFO_CMD` → `1B 69 7A n1…n10`: n3 (Byte 5) = Bandbreite mm aus Status, n5…n8 (Bytes 7–10) = Anzahl Rasterzeilen (Bildlänge) little endian, n9 (Byte 11) = `0x02` bei `FLAG_D460BT_MAGIC`, sonst 0.
6. `FLAG_D460BT_MAGIC` → `1B 69 64 01 00 4D 00`.
7. `FLAG_HAS_PRECUT` und `--precut` → `1B 69 4D 40`.
8. `FLAG_D460BT_MAGIC` und chain → `1B 69 4B 00 00` (5 Bytes, wie bisher).
9. Jede Bildspalte (x = 0 … Länge−1) als Rasterzeile (FA-PRN-01).

### FA-PRN-03 Precut
Nur wirksam bei `FLAG_HAS_PRECUT`, sonst ignoriert.

### FA-PRN-04 Finalisieren
`chain` und kein `FLAG_D460BT_MAGIC` → `0C` (drucken, nicht schneiden); sonst `1A` (drucken, Vorschub, schneiden).

### FA-CUT `-C` / `--cut`
Nach Statusabfrage: weißes Bild 1 × `print_width` drucken (FA-PRN-02 ohne chain/precut), dann `1A`. Fehler → `cut failed`, Exit 2. Danach Ende; Jobs werden nicht ausgeführt.

### FA-INF-01 `--info`
Ausgabe (danach Exit 0):
```
printer has <dpi> dpi, maximum printing width is <max_px> px
maximum printing width for this tape is <tape_px>px
media type = 0x<hh> (<Text>)
media width = <mm> mm
tape color = 0x<hh> (<Text>)
text color = 0x<hh> (<Text>)
error = 0x<hhhh>
```
Mit `--debug` zusätzlich die 32 Rohbytes (16 pro Zeile, `0x%02x`). Texte: Anhang D.

### FA-INF-02 `--list-supported`
Kopfzeile `Supported printers (some might have quirks)`, dann alle Gerätenamen außer P-Lite-Einträgen, 5 Spalten tab-getrennt (Namen < 8 Zeichen erhalten einen zusätzlichen Tab), abschließende Leerzeile.

---

## 9. Exit-Codes

| Code | Bedeutung |
|---|---|
| 0 | Erfolg (auch: nichts zu tun, Hilfe, Info) |
| 1 | Validierungsfehler; Status nicht lesbar; Bild/Text nicht renderbar |
| 2 | Finalisieren oder Schneiden fehlgeschlagen |
| 5 | Drucker nicht gefunden/öffnbar |
| 64 | Unbekannte Option / Syntaxfehler (EX_USAGE) |

---

## 10. Lokalisierung

- FA-I18N-01: Meldungen MÜSSEN übersetzbar sein; vorhanden sind Deutsch und Englisch (Quelle: `po/de.po`, `po/en.po`), Sprache aus der Umgebung (`LANG`/`LC_*`/`LANGUAGE`).
- FA-I18N-02: Hilfetexte der Optionen sind englisch und nicht übersetzt.

## 11. Installation

- FA-INS-01: Binary nach `/usr/bin`, Man-Page `ptouch-print.1` nach `man1`.
- FA-INS-02: udev-Regel `20-usb-ptouch-permissions.rules`: für jede VID/PID der Gerätetabelle `MODE="0660", TAG+="uaccess"`, damit kein root nötig ist.

---

## 12. Bekannte Eigenheiten der C-Version

Für jede Zeile ist festzulegen, ob die Rust-Version sie **übernimmt (Ü)** oder **korrigiert (K)**. Vorschlag in der letzten Spalte.

| # | Eigenheit | Vorschlag |
|---|---|---|
| E1 | Text wird immer mit 180 dpi gerendert, auch auf 360-dpi-Druckern (Label wird halb so groß) | K: mit Drucker-dpi rendern |
| E2 | Im PNG-Modus ohne Drucker wird die Auflösung nicht gesetzt; die mm-Angabe ist dann falsch | K: 180 dpi bzw. Render-dpi verwenden |
| E3 | Ausgabe `debug: called ptouch_get_dpi() with NULL ptdev` ohne `--debug` | K: entfernen |
| E4 | `max_pixels=…, offset=…` wird bei jedem Druck ausgegeben | K: nur mit `--debug` |
| E5 | Rückgabewert des Bilddrucks wird ignoriert; nach „image is too large“ wird trotzdem finalisiert | K: abbrechen, Exit 1 |
| E6 | Übersetzungen werden immer aus `/usr/share/locale` geladen, `TEXTDOMAINDIR` wird ignoriert | K: `TEXTDOMAINDIR` beachten |
| E7 | Man-Page nennt Exit 1 für Syntaxfehler, tatsächlich 64 | Ü (64), Doku korrigieren |
| E8 | `-a` gilt global, obwohl pro Textblock denkbar | Ü |
| E9 | PNG kürzer als 10 Bytes: Datei-Handle wird nicht geschlossen | K |
| E10 | Status-Lesen ohne USB-Timeout; nur die Schleife zählt Versuche | K: USB-Timeout 100 ms je Versuch |
| E11 | Chain-Befehl D460BT sendet 5 statt 4 Bytes | Ü (am Gerät verifiziert) |

---

## 13. Nichtfunktionale Anforderungen

### NFA-01 Kompatibilität
- Gleiche Optionen, Aliase, Abkürzungen, Validierungen, Meldungstexte und Exit-Codes wie oben (Ausnahmen nur gemäß Kapitel 12).
- Pixelgleichheit mit libgd ist **nicht** gefordert (anderer Rasterizer); gefordert ist gleiche Geometrie im Rahmen von ±1 px bei Layoutformeln und identische Bytefolgen im Druckerprotokoll für gleiche Bilder.

### NFA-02 Automatische Tests
- Jede FA-ID MUSS durch mindestens einen automatischen Test abgedeckt sein; Testnamen oder Kommentare referenzieren die ID.
- **Unit-Tests** (`#[cfg(test)]`): Markdown-Parser, Fontgrößen-Suche (mit Mess-Trait), Schwarzweiß-Umwandlung, Rasterkodierung, Bandtabellen, Status-Parsing, Statustexte.
- **Property-Tests** (`proptest`): Parser stürzt bei beliebigem UTF-8 nicht ab; Escapes sind idempotent; Rasterkodierung setzt genau so viele Bits wie schwarze Pixel im Druckbereich.
- **Protokolltests**: USB über ein Trait (`Transport`) abstrahiert; Mock zeichnet gesendete Bytes auf und liefert vorbereitete Statusantworten. Pro Geräteflag-Kombination wird die komplette Bytefolge geprüft (FA-USB-02/03, FA-PRN-*, FA-CUT).
- **Snapshot-Tests** (`insta`): erzeugte Bilder (als PNG oder ASCII-Raster) für repräsentative Kommandozeilen; Font im Repo mitliefern (z. B. DejaVuSans unter `tests/fonts/`), damit Tests systemunabhängig sind.
- **CLI-Tests** (`assert_cmd`, `predicates`, `tempfile`): alle Validierungen V1–V6, Exit-Codes, `--help`, `--list-supported`, PNG-Ausgabe mit `--force-tape-width`.
- **Hardware-Tests** optional, mit `#[ignore]` markiert, manuell auszuführen.
- CI (z. B. GitHub Actions) führt bei jedem Push aus: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, Coverage mit `cargo llvm-cov` (Ziel ≥ 80 % Zeilen ohne USB-Backend).

### NFA-03 Best Practices
- Aktuelle stabile Rust-Edition (2021 oder neuer), festgelegte MSRV in `Cargo.toml` (`rust-version`).
- Kein `unsafe` im eigenen Code (`#![forbid(unsafe_code)]`).
- Keine `unwrap()`/`expect()` außerhalb von Tests; Fehler als Typen mit `thiserror` in der Bibliothek, `anyhow` nur im Binary.
- Logging über `log` + `env_logger` (bzw. `tracing`); `--debug` setzt Level `debug`. Nutzerausgaben bleiben `println!`/`eprintln!` mit den spezifizierten Texten.
- Abhängigkeiten mit `cargo deny` (Lizenzen, Advisories) prüfen; Lizenz des Projekts bleibt GPL-3.0.
- Dokumentation: `///` für öffentliche API, README mit Build/Test, Man-Page weiterhin ausgeliefert (z. B. erzeugt mit `clap_mangen`).
- Versionsnummer aus `git describe` (z. B. `vergen` oder `build.rs`).

### NFA-04 Bibliotheken verwenden
Vorschlag; Alternativen sind zulässig, wenn sie die Anforderungen erfüllen:

| Zweck | Crate |
|---|---|
| CLI-Parsing, Hilfe, Abkürzungen (`infer_long_args`), Reihenfolge der Druckbefehle (`ArgMatches::indices_of`) | `clap` (derive + builder wo nötig) |
| USB | `rusb` |
| PNG lesen/schreiben, Resampling | `image` |
| Font finden (fontconfig-Muster wie `Name:bold`) | `fontconfig` (yeslogic) oder `font-kit` |
| Glyphen rendern/messen | `ab_glyph` oder `fontdue` (bzw. `cosmic-text`) |
| Markdown | Prüfen, ob `pulldown-cmark` oder `comrak` die Teilmenge aus FA-MD exakt abbilden (Zeilenweise, `++` Unterstreichen, Blöcke als Text). Falls nicht: eigenes, gekapseltes Parser-Modul mit vollständiger Testabdeckung. |
| Übersetzungen | `gettext-rs` (bestehende `.po`-Dateien weiterverwenden) |
| Fehler | `thiserror`, `anyhow` |
| Tests | `assert_cmd`, `predicates`, `tempfile`, `insta`, `proptest` |

### NFA-05 Clean Code / Architektur
- Cargo-Workspace mit zwei Crates:
  - `ptouch` (Bibliothek): Gerätetabelle, Bandtabelle, Statusmodell, Protokollbefehle, Rasterkodierung, `Transport`-Trait + `rusb`-Implementierung. Keine Abhängigkeit zu Rendering oder CLI.
  - `ptouch-print` (Binary): CLI, Job-Modell, Rendering (Text, Markdown, Bild, Markierungen), Zusammensetzen, Ausgabe.
- Ein Modul pro Verantwortung, z. B. `cli`, `job`, `render::{text, markdown, image, marks}`, `compose`, `output`.
- Reine Funktionen für Layout und Kodierung (Eingabe → Ausgabe, ohne I/O), damit sie direkt testbar sind; I/O nur an den Rändern (Datei, USB, stdout).
- Konfigurationswerte (Default-Font, 180 dpi, Markerlänge 1 mm, max. 4 Zeilen, Schwellwert 128) als benannte Konstanten.
- Gerätetabelle und Bandtabelle als deklarative, typisierte Daten (`const`-Arrays mit `bitflags` für Geräteflags).
- Kleine Funktionen mit sprechenden Namen; keine globalen veränderlichen Zustände (die C-Version nutzt globale `arguments`/`jobs`).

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
| 2085 | PT-P900Wc | 560 | 360 | PB P7 IC PC | −8 |
| 20af | PT-P710BT | 128 | 180 | PB PC | 0 |
| 20df | PT-D410 | 128 | 180 | IC PC DM | 0 |
| 20e0 | PT-D460BT | 128 | 180 | P7 IC PC DM | 0 |
| 20e1 | PT-D610BT | 128 | 180 | P7 IC PC DM | 0 |
| 2201 | PT-E310BT | 128 | 180 | P7 IC DM | 0 |
| 2203 | PT-E560BT | 128 | 180 | P7 IC DM | 0 |

Reihenfolge der Tabelle = Reihenfolge in `--list-supported`.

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
| 1 | Größe (`0x20`) |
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
