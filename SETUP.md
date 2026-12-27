# Einrichtung

Derselbe Weg wie bei [library](https://github.com/MoritzHammer/library): Portainer zieht ein fertiges Image, der Nginx Proxy Manager schützt es mit Authelia.

## 1. Portainer

**Stacks, Add stack, Repository:**

- Repository URL: `https://github.com/MoritzHammer/quiz`
- Repository reference: `refs/heads/main`
- Compose path: `docker-compose.yml`
- Environment variables: `TRUSTED_PROXIES=<IP des Proxys>/32`, derselbe Wert wie bei library

Dann **Deploy the stack**. Alles andere hat einen Standard, siehe [.env.example](.env.example). Der Port ist 8090. Beim allerersten Mal muss das Image auf GitHub unter **Packages, quiz, Package settings** auf öffentlich stehen.

## 2. Nginx Proxy Manager

Neuer Proxy Host für die Domain: Schema `http`, Port `8090`, **Force SSL** an. In den Tab **Advanced** kommt [deploy/nginx-authelia.conf](deploy/nginx-authelia.conf), darin `authelia:9091` und `auth.example.com` wie bei library anpassen.

Die Gäste brauchen kein Konto. Die Datei lässt `/mit` und `/kit` ohne Anmeldung durch, alles andere bleibt geschützt.

## 3. Authelia

Wie bei library eine Regel für die Domain, mehr nicht:

```yaml
access_control:
  rules:
    - domain: "quiz.example.org"
      policy: two_factor
```

## Neue Version

1. Version in `Cargo.toml`, `Cargo.lock` und beiden Compose-Dateien anheben und auf `main` pushen.
2. Auf GitHub ein Release mit dem Tag `vX.Y.Z` veröffentlichen. GitHub Actions prüft und lädt das Image hoch, mit den Tags `X.Y.Z`, `X.Y` und `latest`.
3. In Portainer beim Stack **Pull and redeploy**.

Ein Push auf `main` prüft nur. Unter **Actions, Run workflow** entsteht ein Testbuild mit dem Tag `sha-<commit>`.

## Ohne Internet

Ein Laptop mit Docker ist der Server, alle Handys sind im selben WLAN. Das WLAN braucht keine Verbindung nach draußen, ein Router ohne Netz oder der Hotspot des Laptops reicht.

**Vorher, solange es Internet gibt:**

```bash
git clone https://github.com/MoritzHammer/quiz && cd quiz
LAPTOP_IP=127.0.0.1 docker compose -f docker-compose.offline.yml pull
```

**Am Abend:**

1. Laptop ins WLAN, seine IP nachsehen: Windows `ipconfig`, Mac `ipconfig getifaddr en0`, Linux `hostname -I`.
2. `LAPTOP_IP=192.168.178.20 docker compose -f docker-compose.offline.yml up -d` mit der eigenen IP. In der Windows-PowerShell: `$env:LAPTOP_IP="192.168.178.20"; docker compose -f docker-compose.offline.yml up -d`.
3. Auf dem Laptop http://127.0.0.1:8080 öffnen. Der QR-Code zeigt auf die IP des Laptops.

Fragt die Firewall, den Zugriff im privaten Netz erlauben. Öffnet sich am Handy nichts, sind Geräte im WLAN oft voneinander getrennt, typisch für Gastnetze. Dann das normale WLAN oder den Hotspot nehmen. Einmal vorher mit einem Handy testen.
