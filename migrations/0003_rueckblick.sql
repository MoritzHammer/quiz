-- Rückblick auf ein beendetes Spiel. Wer den Link mit dem Schlüssel hat, darf ihn ohne Anmeldung sehen.
CREATE TABLE recaps (
    token TEXT PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    data TEXT NOT NULL,
    images TEXT NOT NULL, -- JSON-Liste der Fotos, damit sie nicht aufgeräumt werden
    players INTEGER NOT NULL,
    created_at INTEGER NOT NULL
) STRICT;
CREATE INDEX recaps_user ON recaps (user_id, created_at);
