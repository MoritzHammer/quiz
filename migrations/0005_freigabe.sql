-- Geheimer Link zu den Kategorien eines Nutzers, höchstens einer. Ausschalten löscht ihn, danach gibt es einen neuen Schlüssel.
CREATE TABLE card_links (
    user_id INTEGER PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    token TEXT NOT NULL UNIQUE
) STRICT;
