# Quiz

Ein Partyspiel wie Kahoot, nur dass Fragen und Strafen von den Gästen kommen. Ein großer Bildschirm zeigt das Spiel, bis zu 20 Leute spielen per QR-Code am Handy mit. Gebaut mit dem [Bauhaus-Kit](https://github.com/MoritzHammer/Bauhaus-Kit): Rust, SQLite und Vanilla-JS in einem Programm.

## So läuft ein Abend

1. **Beitreten:** Alle scannen den QR-Code, geben ihren Namen ein und wählen einen Avatar oder ein Foto.
2. **Erklärung:** Der große Bildschirm erklärt die Regeln Punkt für Punkt.
3. **Überlegungsphase:** Jeder schreibt Fragen zu zufälligen Kategorien, dazu eine Wahrheit und eine Pflicht. Außerdem lädt jeder ein eigenes Foto zu einer frechen Schlagzeile hoch.
4. **Spielphase, Kategorie für Kategorie:** tippen, Lösung, dann die Strafen der Reihe nach, zum Schluss trinken die übrigen Falschtipper. Wer die Frage geschrieben hat, setzt aus.
5. **Preise und Siegerehrung:** Schluckspecht des Abends, gemeinste Frage und mehr. Dann fährt die Tabelle von unten nach oben.

- **Gruppen-Urteil:** Alle stimmen am Handy ab, ob Wahrheit oder Pflicht geschafft ist. Wenn nicht, wird getrunken.
- **Joker:** Jeder darf einmal am Abend seine Strafe weitergeben.
- **Ohne Alkohol:** Beim Beitritt wählbar, statt zu trinken gibt es eine kleine Aufgabe.
- **Pause und Countdown:** Pause geht jederzeit im Menü. Drei Minuten vor dem Jahreswechsel hält das Spiel von selbst an und zählt herunter, eine offene Frage geht vorher zu Ende. Im Menü lässt sich der Countdown auf jeden anderen Moment stellen, mit eigenem Glückwunsch, oder abschalten.
- **Anlässe:** Silvester, Geburtstag, Junggesellenabschied, WG-Abend oder Familie. Jeder bringt eigene Kategorien und passende Einstellungen mit, Familie auch eigene Strafen und Schlagzeilen und kein Trinken.
- **Deutsch oder Englisch:** Beim Eröffnen wählbar. Handys, großer Bildschirm, Kategorien, Strafen und Regeln sind dann englisch, Menü und Einstellungen bleiben deutsch. Eigene Karten erscheinen so, wie du sie geschrieben hast.
- **Farbe und Logo:** Im Menü für jedes Quiz einstellbar, für den Bildschirm und alle Handys.
- **Fragen wiederverwenden:** Im Menü unter „Gespeicherte Fragen“ aufheben und in ein anderes Quiz mitnehmen, auf Wunsch ganz ohne neue Fragen.
- **Ganz ohne Trinken:** Ein Schalter in den Einstellungen macht aus allen Schlucken kleine Aufgaben, auch in den Texten.
- **Mit PIN beitreten:** Im Menü eine PIN festlegen, dann steht das Quiz mit Namen in der Liste der laufenden Quizze, zum Beispiel auf der [Startseite](https://github.com/MoritzHammer/Landingpage). Wer darauf tippt und die PIN kennt, spielt mit. Ohne PIN erscheint es dort nicht.
- **Eigener Name:** Jedes Quiz heißt, wie du willst, einstellbar beim Eröffnen und im Menü. Ohne Namen einfach „Quiz“.
- **Kurz erklärt:** Beim ersten Öffnen des Links steht am Handy, wie es geht, passend zu den Einstellungen. Danach über das Fragezeichen oben.
- **Schlagzeilen:** Zwischen den Fragen kommt immer wieder ein Foto mit seiner Überschrift auf den Bildschirm, alle anderen geben Daumen hoch oder runter. Hoch bringt 500 Punkte, runter kostet 500 und heißt trinken, bei Gleichstand wird nur getrunken. Die Überschriften stehen unter „Karten“, abschalten geht in den Einstellungen. Im Rückblick zum Teilen sind diese Fotos nicht.
- **Zwei bis vier Antworten:** Jede Frage kann eine oder mehrere richtige Antworten haben. Bei mehreren zählt nur, wer genau alle richtigen wählt.
- **Preis schätzen (aus, bis man sie aussucht):** Kategorie für „Was hat das wirklich gekostet?“, das Handy schlägt gleich eine Schätzfrage in Euro vor.
- **Feste Fragen:** Wo die Kategorie schon die Frage ist, schreibt man nur noch die Antworten. Unter Karten für jede Kategorie einstellbar.
- **Eigenes Bild:** Ein Gesicht aussuchen oder ein Foto zuschneiden, auch noch nach dem Beitreten.
- **Fotofragen:** Zu jeder Frage passt ein Foto vom Handy.
- **Geheimer Link:** Unter „Karten, Kategorien“ einschalten und verschicken. Damit bearbeiten andere deine Kategorien ohne Anmeldung, löschen können sie nichts. Abschalten geht jederzeit.
- **Vorab schreiben:** In den Einstellungen einschalten und den Link aus dem Menü verschicken. Alle schreiben ihre Fragen in Ruhe vor dem Abend, nach zwei Wochen ohne Änderung wandert das Spiel ins Archiv. Auf dem Bildschirm und am Handy steht mit Namen, wer schon fertig ist.
- **Schätzfragen:** Statt Antworten zur Auswahl ist eine Zahl gesucht. Wer am nächsten dran ist, bekommt die meisten Punkte, wer am weitesten daneben liegt, trinkt.
- **Überraschungen:** Zwischendurch kommt ein Duell im Schnelltippen, eine Runde für alle, eine Regel für zehn Minuten oder doppelte Strafen.
- **Abstimmungen:** „Wer von uns würde am ehesten …?“ Alle wählen jemanden aus der Runde. Wer die meisten Stimmen bekommt, trinkt und kassiert 500 Punkte.
- **Zurück:** Zu früh auf „Weiter“ getippt? „Zurück“ stellt den Schritt davor wieder her, am Bildschirm und am Admin-Handy, mit Punkten, Strafen und Antworten von da. Läuft dort eine Zeit, wartet sie in der Pause. Ändert sich danach nichts, führt „Weiter“ genau wieder dorthin, wo ihr wart. Das geht bis zu 40 Schritte weit, nach einem Neustart des Servers beginnt der Verlauf neu.
- **Admin-Handy:** Im Menü unter „Admin-Handy festlegen“ bekommt ein Mitspieler die Fernbedienung, auch mitten im Spiel. Damit geht alles, was im Spiel am großen Bildschirm geht: weiter, zurück, Pause, zehn Sekunden mehr Zeit, überspringen, für jemanden eine Strafe wählen, Mitspieler, Countdown, Aussehen, Ton und mit Rückfrage auch das Beenden, dazu einmal je Kategorie jemanden trinken lassen. Karten, Archiv und andere Quizze gehören zum Konto und bleiben am großen Bildschirm. Einen Spickzettel gibt es auf Knopfdruck, ohne Lösung. Die Rolle lässt sich abgeben oder wandert auf Wunsch nach jeder Kategorie weiter.
- **Trinkpartner:** Je Kategorie werden zwei ausgelost. Trinkt einer, trinkt der andere mit.
- **Wetten:** Vor der letzten Frage jeder Kategorie, auf Wunsch vor jeder, setzt man Punkte darauf, dass man richtig liegt.
- **Emojis:** Vom Handy geschickt, steigen sie am Rand des großen Bildschirms auf.
- **Teams (aus, bis man sie einschaltet):** Zwei bis vier ausgeloste Teams, nach jeder Kategorie trinkt das schwächste.
- **Beweisfotos (aus, bis man sie einschaltet):** Bei einer Pflicht macht jemand ein Foto, vor den Preisen läuft die Diashow. Im Rückblick zum Teilen sind diese Fotos nicht.
- **Archiv:** Jedes Quiz wird von selbst gesichert, alle zehn Minuten, vor dem Start, vor dem Entfernen eines Mitspielers und beim Beenden. Mit Spielstand, Mitspielern, Fragen und Fotos. Zurückholen und von Hand sichern geht im Menü unter „Sichern und zurückholen“, nach dem Beenden auf der Startseite. Die Handys sind dann von selbst wieder dabei. Automatische Stände verschwinden nach einem Monat, beendete und von Hand gesicherte bleiben, bis du sie löschst.
- **Rückblick:** Nach der Siegerehrung gibt es eine Seite mit Rangliste, Preisen und den besten Fragen, zum Teilen per Link ohne Anmeldung. Löschen geht auf der Startseite.
- **Ton:** Der große Bildschirm tickt, trommelt und jubelt, abschaltbar im Menü.
- **Akku leer:** Mit einem anderen Handy den QR-Code scannen und auf den eigenen Namen tippen. Die Punkte bleiben.

Fast alles davon lässt sich vor dem Start unter „Menü, Einstellungen“ ändern oder abschalten, dazu Timer, Zahl der Fragen, wie viele eine Strafe bekommen und wie viel getrunken wird. Welche Kategorien drankommen, suchst du beim Eröffnen aus. Bis zum Start lässt sich das unter „Menü, Kategorien aussuchen“ ändern, schon geschriebene Fragen bleiben. Kategorien, Strafen und kleine Aufgaben stehen unter „Karten“. Mit der Taste W geht es weiter. Dieselbe Seite am eigenen Handy geöffnet ist eine Fernbedienung.

## Ausprobieren

```bash
AUTH_MODE=none DATA_DIR=./data cargo run   # http://127.0.0.1:8080
```

Auf dem eigenen Server oder ohne Internet auf einem Laptop: [SETUP.md](SETUP.md).

## Prüfen

```bash
node kit/check.mjs
cargo test
(cd tests/e2e && npm ci && npm test)
```
