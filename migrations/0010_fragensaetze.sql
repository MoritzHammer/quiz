-- Gespeicherte Fragen eines Quiz, zum Wiederverwenden in einem anderen.
CREATE TABLE question_sets (
    id INTEGER PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    data TEXT NOT NULL,
    images TEXT NOT NULL, -- JSON-Liste der Fotos, damit sie nicht aufgeräumt werden
    created_at INTEGER NOT NULL
) STRICT;
CREATE INDEX question_sets_user ON question_sets (user_id, created_at);
