-- Mehrere Quizze je Nutzer: Der Code ist jetzt der Schlüssel. Offene Spiele ziehen unverändert um.
CREATE TABLE games_neu (
    code TEXT PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    state TEXT NOT NULL,
    updated_at INTEGER NOT NULL
) STRICT;
INSERT INTO games_neu (code, user_id, state, updated_at) SELECT json_extract(state, '$.code'), user_id, state, updated_at FROM games;
DROP TABLE games;
ALTER TABLE games_neu RENAME TO games;
CREATE INDEX games_user ON games (user_id);
