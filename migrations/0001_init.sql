-- Migrationen nur ergänzen, nie ändern. Die Tabelle users legt das Kit an.
-- Vorbereitetes für das Spiel: Kategorien mit Hinweis und Strafen, falls die der Mitspieler ausgehen.
CREATE TABLE cards (
    id INTEGER PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK (kind IN ('kategorie', 'wahrheit', 'pflicht')),
    title TEXT NOT NULL,
    hint TEXT NOT NULL DEFAULT '', -- nur bei Kategorien
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    deleted_at TEXT
) STRICT;
CREATE INDEX cards_user ON cards (user_id, kind);

-- Das laufende Spiel, damit ein Neustart des Servers die Party nicht beendet. Höchstens eines je Nutzer.
CREATE TABLE games (
    user_id INTEGER PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    state TEXT NOT NULL,
    updated_at INTEGER NOT NULL
) STRICT;
