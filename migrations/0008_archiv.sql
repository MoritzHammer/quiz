-- Sicherungen ganzer Quizze mit Spielstand, Mitspielern und Fragen. Beendete und von Hand gesicherte bleiben, bis man sie löscht.
CREATE TABLE archive (
    id INTEGER PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    code TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('auto', 'hand', 'beendet')),
    note TEXT NOT NULL, -- woher der Stand kommt, zum Beispiel „Vor dem Start“
    name TEXT NOT NULL,
    phase TEXT NOT NULL,
    players INTEGER NOT NULL,
    questions INTEGER NOT NULL,
    state TEXT NOT NULL,
    images TEXT NOT NULL, -- JSON-Liste der Fotos, damit sie nicht aufgeräumt werden
    created_at INTEGER NOT NULL
) STRICT;
CREATE INDEX archive_user ON archive (user_id, code, created_at);
