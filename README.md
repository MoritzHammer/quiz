# Silvesterquiz

Ein Partyspiel wie Kahoot, nur dass Fragen und Strafen von den Gästen kommen. Ein großer Bildschirm zeigt das Spiel, bis zu 20 Leute spielen per QR-Code am Handy mit. Gebaut mit dem [Bauhaus-Kit](https://github.com/MoritzHammer/Bauhaus-Kit): Rust, SQLite und Vanilla-JS in einem Programm.

## So läuft ein Abend

1. **Beitreten:** Alle scannen den QR-Code, geben ihren Namen ein und wählen einen Avatar oder ein Foto.
2. **Erklärung:** Der große Bildschirm erklärt die Regeln Punkt für Punkt.
3. **Überlegungsphase:** Jeder schreibt Fragen zu zufälligen Kategorien, dazu eine Wahrheit und eine Pflicht.
4. **Spielphase, Kategorie für Kategorie:** tippen, Auswertung, dann die Strafen der Reihe nach. Wer die Frage geschrieben hat, setzt aus.
5. **Siegerehrung:** Die Tabelle deckt sich von unten nach oben auf.

Vor dem Start einstellbar: Timer, Zahl der Kategorien, Fragen je Person, Zahl der gespielten Fragen, wie viele eine Strafe bekommen und wie viel getrunken wird. Kategorien und Ersatzstrafen stehen unter „Karten“. Mit der Taste W geht es weiter. Dieselbe Seite am eigenen Handy geöffnet ist eine Fernbedienung.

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
