# AGENTS.md: Quiz

Vor jeder Änderung `kit/RULES.md` lesen. Dort stehen die festen Werte, die Navigation, die Einstellungen und die Regeln. Vor Änderungen an Aufbau, Anmeldung, Daten oder Auslieferung zusätzlich `kit/ARCHITEKTUR.md`.

## Aufbau

- `kit/` und `web/kit/`: Kopie des Bauhaus-Kits. **Nie hier ändern**, sondern im Kit und dann neu einspielen.
- `src/spiel/logik.rs`: alle Regeln ohne Netz und Datenbank, Tests daneben in `logik/tests.rs`. Neue Regeln zuerst hier.
- `src/spiel/mod.rs`: laufende Spiele im Speicher, Takt, Sicherung in `games`, Live-Verbindung (Server-Sent Events).
- `src/spiel/host.rs`: großer Bildschirm unter `/api/spiel`. `src/spiel/gast.rs`: Handys unter `/mit`.
- `src/spiel/aushang.rs`: öffentliche Liste laufender Quizze (`/mit/api/aushang`, fertige Listenzeilen für die Startseite) und Beitritt mit PIN über `web/mit/pin.html`. Code und PIN dürfen nie in der Liste stehen.
- `src/karten.rs`: Kategorien und Vorrat an Strafen, Startsatz in `src/texte/`, deutsch und englisch.
- `web/mit/sprache.js`: Texte für Mitspieler und Bühne stehen deutsch im Code (`html` und `t` von dort), das Englische dazu in `web/mit/englisch.js`. Was dort fehlt, bleibt deutsch.
- `web/js/`: der große Bildschirm, `spiel.js` hat je Phase einen Eintrag. `web/mit/`: die Handys und was beide brauchen.
- `migrations/`: nur ergänzen, nie ändern.

## Abweichungen vom Kit, mit Grund

- **Ohne Anmeldung ist auch `/mit` erreichbar**, nicht nur `/ext`. Dort gelten 120 Anfragen je Minute und Adresse, und auf einer Party hängen 20 Handys an einer Adresse. Jedes Handy weist sich mit einem zufälligen Cookie aus und sieht nur seine eigene Sicht.
- **Größere Schrift am großen Bildschirm** (`--stage-*` in `web/app.css`): Er wird aus mehreren Metern gelesen.
- **Mitspieler sind keine Nutzer.** Sie stehen nur im Spiel und sind nach dessen Ende weg.

## Regeln für das Spiel

- Lösung und Autor gehen erst an die Browser, wenn die Frage geschlossen ist.
- Jeder Knopfdruck nennt den Schritt (`step`), den er meint. Sonst überspringt ein doppelter Druck etwas.
- Nichts aus dem Internet laden. Der Abend muss auch ohne Netz gehen, ein Browser-Test prüft das.

## Prüfen, vor jedem Commit

```bash
node kit/check.mjs
cargo test
(cd tests/e2e && npm ci && npm test)
```

Lokal starten: `AUTH_MODE=none DATA_DIR=./data cargo run`, dann http://127.0.0.1:8080.

## Neue Ansicht

1. Route in `web/js/app.js`, eigene Datei für die Ansicht.
2. Adresse in `designTests([...])` in `tests/e2e/app.spec.mjs` eintragen.
3. Neuer Bereich am Server: Pflichttest mit zwei Nutzern wie in `src/karten.rs`.
4. Neue Tabelle mit `deleted_at`: in `TRASH` in `src/main.rs` eintragen, sonst fehlt sie im Papierkorb.
5. Jede Tabelle mit `user_id` braucht `REFERENCES users(id) ON DELETE CASCADE`, sonst lässt sich das Konto nicht löschen.
6. Zugangsschlüssel nutzt diese App nicht.
7. Eintragen und Ändern mit `sendOrKeep` aus `outbox.js`, wenn es auch Stunden später noch richtig ist.
8. Sollen Daten offline lesbar sein, den Pfad in `web/sw.js` unter `apiCache` eintragen.
