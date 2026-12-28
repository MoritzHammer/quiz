-- Neue Art „schlagzeile“. SQLite kann die Prüfung nicht ändern, also neu anlegen.
CREATE TABLE cards_neu (
    id INTEGER PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK (kind IN ('kategorie', 'wahrheit', 'pflicht', 'ersatz', 'schlagzeile')),
    title TEXT NOT NULL,
    hint TEXT NOT NULL DEFAULT '', -- nur bei Kategorien
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    deleted_at TEXT,
    chosen INTEGER NOT NULL DEFAULT 1,
    question TEXT NOT NULL DEFAULT ''
) STRICT;
INSERT INTO cards_neu (id, user_id, kind, title, hint, created_at, deleted_at, chosen, question) SELECT id, user_id, kind, title, hint, created_at, deleted_at, chosen, question FROM cards;
DROP TABLE cards;
ALTER TABLE cards_neu RENAME TO cards;
CREATE INDEX cards_user ON cards (user_id, kind);

-- Wer schon Karten hat, bekommt die neuen dazu. „Preis schätzen“ ist nicht ausgewählt.
INSERT INTO cards (user_id, kind, title, hint, chosen)
SELECT user_id, 'kategorie', 'Preis schätzen', 'Was hat das wirklich gekostet? Vom Döner bis zum absurdesten Teil auf Amazon. Am besten mit Foto, der Preis in ganzen Euro.', 0
FROM (SELECT DISTINCT user_id FROM cards) u
WHERE NOT EXISTS (SELECT 1 FROM cards c WHERE c.user_id = u.user_id AND kind = 'kategorie' AND title = 'Preis schätzen');
WITH neu(title) AS (VALUES
    ('Dieser Mann ist der sexieste Mann des Jahres 2026'),
    ('Diese Frau ist die sexieste Frau des Jahres 2026'),
    ('Das ist der heißeste Mensch des Jahres 2026'),
    ('Was macht dieser Trash-TV-Star in seiner Freizeit?'),
    ('Nach drei Gläsern Wein: {Name} packt aus'),
    ('Skandal! Hier eskaliert die Nacht völlig'),
    ('Heiße Affäre? Diese Blicke verraten alles'),
    ('Ungeschminkt: So sieht {Name} ohne Filter aus'),
    ('Betrunken und stolz: Dieses Foto sollte nie an die Öffentlichkeit'),
    ('Liebes-Aus! Nur der Döner blieb'),
    ('Paparazzi erwischen {Name} auf frischer Tat'),
    ('Filmriss! Davon weiß {Name} heute nichts mehr'),
    ('Schock im Schlafzimmer: Damit hat niemand gerechnet'),
    ('Forscher warnen: Dieser Blick macht willenlos'),
    ('Promille-Beichte: „Ich hatte nur ein Bier“'),
    ('Ab ins Reality-TV: Mit diesem Foto hat sich {Name} beworben'),
    ('Geheime Leidenschaft enthüllt: Das treibt {Name} nach Mitternacht'),
    ('Sexsymbol wider Willen: Die ganze Stadt redet über dieses Foto'),
    ('Verbotene Liebe: Die beiden dürfen nicht zusammen sein'),
    ('Das Dating-Profil, vor dem deine Mutter dich gewarnt hat'),
    ('Luxus, Lust und Leberkäse: Das geheime Leben von {Name}'),
    ('Absturz des Jahres: Wie konnte es so weit kommen?'),
    ('Zu heiß fürs Fernsehen: Diese Szene wurde herausgeschnitten'),
    ('Ex packt aus: „Das war der Moment, in dem ich ging“'),
    ('Traumkörper ohne Sport? {Name} verrät das Geheimnis'),
    ('Kater-Alarm! Das erste Foto vom Morgen danach'),
    ('Erotik auf dem Teller: Dieses Essen macht alle schwach'),
    ('One-Night-Stand mit Folgen: Das kam am nächsten Morgen mit nach Hause'),
    ('Stylisten in Tränen: Dieses Outfit ist ein Verbrechen'),
    ('Polizei ratlos: Wer kennt diese Person?'),
    ('Flirt-Profi verrät: Mit diesem Blick klappt es immer'),
    ('Vom Shootingstar zum Schnapsstar: Der tiefe Fall von {Name}'),
    ('Orgie der Geschmacklosigkeit: So sah es wirklich aus'),
    ('Verkatert, verliebt, verloren: Das wildeste Wochenende des Jahres')
)
INSERT INTO cards (user_id, kind, title) SELECT user_id, 'schlagzeile', title FROM (SELECT DISTINCT user_id FROM cards) u, neu;
