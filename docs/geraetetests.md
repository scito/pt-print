# Gerätetests PT-P710BT

Diese Tests klären die offenen Fragen aus Kapitel 16 der Spezifikation, die nur am Gerät beantwortet werden können: Q-03 (Druckbereich, E13), Q-36 (Schnitt und Kette, E19/E20), Q-37 (Gültigkeitsflags von `ESC i z`, E18), Q-39 (Rand, E25) und Q-40 (Mindestlänge, E26).

Werkzeug: `tools/device-test/pt_devtest.py`. Es baut die Druckjobs von Hand nach der Brother-Referenz (Kap. 2.1, 4) und gehört nicht zu `pt-print`. Es braucht Python 3 und Pillow (nur für die Beschriftung).

## Vorbereitung

1. Drucker per USB anschliessen und einschalten. Er erscheint als `/dev/usb/lp0` (Kernel-Treiber `usblp`).
2. Schreibrecht für den eigenen Benutzer geben (gilt bis zum Abziehen des Druckers):

   ```sh
   sudo setfacl -m u:$USER:rw /dev/usb/lp0
   ```

3. Status prüfen:

   ```sh
   cd tools/device-test
   ./pt_devtest.py status
   ```

   Erwartet: `type=reply to status request, width=<mm>mm, …` ohne `errors`.

4. Testfälle anzeigen: `./pt_devtest.py list`

Bandverbrauch: etwa 20 Labels zu mindestens 24,5 mm, also rund 60 cm. Die Tests W1 und W2 idealerweise mit jeder vorhandenen Bandbreite wiederholen (9, 12, 18 mm). Alle anderen Tests reichen mit einer Bandbreite.

Gerät in einem Fehlerzustand (z. B. nach Z3): Deckel öffnen und schliessen oder den Drucker aus- und einschalten, dann `status` erneut aufrufen.

Ohne Drucker lassen sich die Bytefolgen ansehen: `./pt_devtest.py dump --tape 12 W1 C2 /tmp/jobs` schreibt `.bin`-Dateien (z. B. mit `xxd` ansehen).

## Gemeinsamer Aufbau der Jobs

Wenn ein Test nichts anderes angibt (Ref. 2.1):

| Schritt | Bytes |
|---|---|
| Invalidate, Initialize | `00` × 100, `1B 40` |
| Raster-Modus | `1B 69 61 01` |
| Automatische Statusmeldung | `1B 69 21 00` |
| Print information | `1B 69 7A 84 <Typ> <mm> 00 <Zeilen LE, 4 Bytes> <Seite> 00` |
| Various mode | `1B 69 4D 40` (Auto-Cut) |
| Advanced mode | `1B 69 4B 08` (keine Kette) |
| Rand | `1B 69 64 0E 00` (14 Dots) |
| Kompression | `4D 00` (keine) |
| Rasterzeilen | `47 10 00` + 16 Bytes |
| Ende | `1A` |

Das Bild wird wie in der C-Version um die Mitte des Druckkopfs (Pin 64) zentriert. Nach dem Senden wartet das Werkzeug auf "Printing completed" und gibt alle Statusmeldungen aus.

## Tests und Ergebnisse

Die Spalte "Ergebnis" bitte nach dem Test ausfüllen: Beobachtung und, wo verlangt, gemessene Längen. Die Ausgabe des Werkzeugs (Statusmeldungen) hilft beim Auswerten.

### W: Druckbereich (Q-03, E13)

```sh
./pt_devtest.py run W1 W2
```

| Test | Inhalt | Worauf achten | Ergebnis |
|---|---|---|---|
| W1 | Drei schwarze Blöcke: Druckbereich laut Referenz (R, z. B. 70 Pins bei 12 mm), Breite der C-Version (C, 76 Pins), alle 128 Pins | Lässt R einen schmalen weissen Rand? Sind C und 128 gleich hoch wie R (Pins ausserhalb gehen verloren) oder höher bzw. schmieren sie an die Bandkante? | |
| W2 | Haarlinien an den äussersten Pins von R, dann von C | Sind beide R-Linien sichtbar? Sind die C-Linien sichtbar (C druckt in den Rand) oder fehlen sie? | |

Wiederholen mit: 9 mm ☐ 12 mm ☐ 18 mm ☐

### C: Schnitt und Kette (Q-36, E19, E20)

```sh
./pt_devtest.py run C1
./pt_devtest.py run C2
./pt_devtest.py run C3 C2
./pt_devtest.py run C4
./pt_devtest.py run C5 C2
```

| Test | Inhalt | Worauf achten | Ergebnis |
|---|---|---|---|
| C1 | Auto-Cut aus (`4D 00`), keine Kette, Ende `1A` | Wird geschnitten? (So druckt C ohne `--precut`.) | |
| C2 | Auto-Cut ein (`4D 40`), keine Kette, Ende `1A` | Vorschub und Schnitt wie erwartet? | |
| C3 + C2 | C3: Kette (`4B 00`), Ende `1A`; danach C2 | Bleibt C3 im Drucker (kein Vorschub, kein Schnitt) und kommt mit C2 heraus? Wird zwischen C3 und C2 geschnitten? Wie viel Band spart das gegenüber zwei C2? | |
| C4 | Zwei Seiten in einem Job: `0C` nach Seite 1, `1A` nach Seite 2 | Schnitt zwischen den Seiten? Zweimal "printing completed"? | |
| C5 + C2 | Eine Seite, Ende nur `0C` (C mit `--chain`); danach C2 | Wird C5 gedruckt, vorgeschoben, geschnitten, oder wartet der Drucker? | |

### Z: Gültigkeitsflags von `ESC i z` (Q-37, E18)

```sh
./pt_devtest.py run Z1 Z2 Z3
# nach Z3 ggf. Fehler zurücksetzen (siehe Vorbereitung)
./pt_devtest.py run Z4
```

| Test | Inhalt | Worauf achten | Ergebnis |
|---|---|---|---|
| Z1 | Flags `84` (Breite, Recover), richtige Breite | Druckt normal | |
| Z2 | Flags `86` (zusätzlich Medientyp), richtiger Typ und richtige Breite | Druckt normal, kein Fehlalarm | |
| Z3 | Flags `86` mit falscher Breite | Fehler "wrong media", kein Druck (Schutz wirkt) | |
| Z4 | Flags `80` (nur Recover) mit falscher Breite | Druckt trotzdem (ohne `PI_WIDTH` keine Prüfung) | |

### M: Rand (Q-39, E25)

```sh
./pt_devtest.py run M1 M2 M3 M4
```

Jedes Label hat eine Beschriftung und danach einen schwarzen Block von 200 Dots (28,2 mm). Gemessen werden das Band vor der Beschriftung, die Blocklänge und das Band nach dem Block bis zum Schnitt.

| Test | Rand | Vor dem Text (mm) | Nach dem Block (mm) | Gesamtlänge (mm) | Bemerkung |
|---|---|---|---|---|---|
| M1 | kein `ESC i d` (wie C) | | | | |
| M2 | 14 Dots (2 mm, Minimum der Referenz) | | | | |
| M3 | 0 Dots (wie Label Maker, unter dem Minimum) | | | | |
| M4 | 60 Dots (8,5 mm) | | | | |

### L: Mindestlänge (Q-40, E26)

```sh
./pt_devtest.py run L1 L2 L3 L4
```

| Test | Inhalt | Worauf achten | Ergebnis |
|---|---|---|---|
| L1 | Schwarzer Block, 10 Rasterzeilen (unter dem Minimum von 31) | Fehlerstatus oder Druck? Bandlänge? | |
| L2 | Schwarzer Block, 31 Rasterzeilen (Minimum) | Druck, Band etwa 24,5 mm | |
| L3 | 1 leere Rasterzeile (so schneidet C mit `--cut`) | Fehlerstatus oder Vorschub und Schnitt? | |
| L4 | 31 leere Rasterzeilen (Vorschlag für `--cut`) | Vorschub und Schnitt ohne Fehler | |

## Auswertung

Die Ergebnisse fliessen in Kapitel 13 (E13, E18–E20, E25, E26 von "Vorschlag" auf "Entschieden") und in die Fragen Q-03, Q-36, Q-37, Q-39 und Q-40 ein. Abweichungen von der Referenz werden dort mit Testdatum festgehalten.
