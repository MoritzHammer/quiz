-- Neue Art „ersatz“: kleine Aufgaben für alle, die ohne Alkohol spielen. SQLite kann die Prüfung nicht ändern, also neu anlegen.
CREATE TABLE cards_neu (
    id INTEGER PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK (kind IN ('kategorie', 'wahrheit', 'pflicht', 'ersatz')),
    title TEXT NOT NULL,
    hint TEXT NOT NULL DEFAULT '', -- nur bei Kategorien
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    deleted_at TEXT
) STRICT;
INSERT INTO cards_neu (id, user_id, kind, title, hint, created_at, deleted_at) SELECT id, user_id, kind, title, hint, created_at, deleted_at FROM cards;
DROP TABLE cards;
ALTER TABLE cards_neu RENAME TO cards;
CREATE INDEX cards_user ON cards (user_id, kind);
