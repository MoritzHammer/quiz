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

## Auf dem Server

`.env.example` nach `.env` kopieren, anpassen, `docker compose up -d`. Das Image entsteht, sobald auf GitHub ein Release veröffentlicht ist. Der Reverse Proxy leitet mit Authelia weiter und muss `Remote-User` selbst setzen.

Die Gäste haben kein Konto. Dafür braucht Authelia eine Ausnahme, vor der Regel für die ganze Domain:

```yaml
access_control:
  rules:
    - domain: quiz.example.org
      resources: ['^/(mit|kit)([/?].*)?$']
      policy: bypass
```

Alles andere, auch die Spielleitung, bleibt hinter der Anmeldung.

## Ohne Internet

Ein Laptop mit Docker ist der Server, alle Handys sind im selben WLAN. Das WLAN braucht keine Verbindung nach draußen, ein Router ohne Netz oder der Hotspot des Laptops reicht.

**Vorher, solange es Internet gibt:**

```bash
git clone https://github.com/MoritzHammer/quiz && cd quiz
LAPTOP_IP=127.0.0.1 docker compose -f docker-compose.offline.yml build
```

**Am Abend:**

1. Laptop ins WLAN, seine IP nachsehen: Windows `ipconfig`, Mac `ipconfig getifaddr en0`, Linux `hostname -I`.
2. `LAPTOP_IP=192.168.178.20 docker compose -f docker-compose.offline.yml up -d` mit der eigenen IP. In der Windows-PowerShell: `$env:LAPTOP_IP="192.168.178.20"; docker compose -f docker-compose.offline.yml up -d`.
3. Auf dem Laptop http://127.0.0.1:8080 öffnen. Der QR-Code zeigt auf die IP des Laptops.

Fragt die Firewall, den Zugriff im privaten Netz erlauben. Öffnet sich am Handy nichts, sind Geräte im WLAN oft voneinander getrennt, typisch für Gastnetze. Dann das normale WLAN oder den Hotspot nehmen. Einmal vorher mit einem Handy testen.

## Prüfen

```bash
node kit/check.mjs
cargo test
(cd tests/e2e && npm ci && npm test)
```
