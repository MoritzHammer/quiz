-- chosen: beim nächsten Spiel dabei. Der Spielleiter sucht vor jedem Spiel aus, die Auswahl bleibt für das nächste Mal.
ALTER TABLE cards ADD COLUMN chosen INTEGER NOT NULL DEFAULT 1;

-- Zehn neue Kategorien für alle, die den alten Startsatz haben. Dessen Kategorien bleiben zur Auswahl, eigene und bearbeitete unverändert.
CREATE TABLE tausch (alt TEXT, alt_hint TEXT, neu TEXT, neu_hint TEXT) STRICT;
INSERT INTO tausch VALUES
    ('Peinlich, aber wahr', 'Eine peinliche Geschichte von dir oder jemandem hier. Was ist wirklich passiert?', 'Peinlicher geht’s nicht', 'Der Moment, in dem du im Boden versinken wolltest. Was ist passiert, und wer hat es gesehen?'),
    ('Wer von uns war das?', 'Vier Namen aus der Runde, einer stimmt. Zum Beispiel: Wer hat sich schon mal selbst ausgesperrt?', 'Wer von uns würde eher …?', 'Am besten als Abstimmung: Wer von uns würde am ehesten auf der Party den Ex küssen?'),
    ('Drei Lügen, eine Wahrheit', 'Vier Behauptungen über dich, nur eine stimmt.', 'Lügen, mit denen ich durchkam', 'Krankmeldung, Alibi, erfundener Notfall. Was hast du erzählt, und wer hat es geglaubt?'),
    ('Unser Jahr 2026', 'Was habt ihr dieses Jahr zusammen erlebt? Urlaub, Umzug, Pannen, Partys.', 'Red Flags', 'Was hast du beim Schwarm eiskalt übersehen? Oder: Welche Red Flag bist du selbst?'),
    ('Zitate aus der Runde', 'Wer hat das gesagt? Oder: Wie ging der Satz weiter?', 'Chatverlauf des Grauens', 'Falscher Chat, Nachricht um drei Uhr nachts, Sprachnachricht mit Reue. Was stand drin?'),
    ('Wie gut kennt ihr mich?', 'Lieblingsessen, Ängste, Macken. Was wissen die anderen wirklich über dich?', 'Bettgeflüster', 'Schnarchen, Decke klauen, peinliche Störungen. Was passiert, wenn das Licht aus ist? Nur so viel, wie du magst.'),
    ('So fing alles an', 'Wie habt ihr euch kennengelernt, was war der erste Eindruck?', 'Dating-Desaster', 'Das schlimmste Date, der mieseste Anmachspruch, die beste Flucht. Wie ging es aus?'),
    ('Jugendsünden', 'Frisuren, Schwärmereien, Schulverweise. Was hast du früher angestellt?', 'Dinge, die Mama nie erfahren darf', 'Du hast es überlebt, sie weiß bis heute nichts. Was war es?'),
    ('Partygeschichten', 'Eine Nacht, an die sich nicht mehr alle erinnern. Was ist da passiert?', 'Betrunkene Entscheidungen', 'Tattoo, Kurztrip, Nachricht an den Ex. Was kam dir mit drei Promille wie eine gute Idee vor?'),
    ('Verborgene Talente', 'Was kann jemand aus der Runde, das kaum einer weiß? Oder: Was kann jemand gar nicht?', 'Fast verhaftet', 'Polizei, Türsteher, Hausverbot. Wie knapp war es, und was war die Ausrede?');
INSERT INTO cards (user_id, kind, title, hint)
SELECT user_id, 'kategorie', neu, neu_hint FROM (SELECT DISTINCT user_id FROM cards WHERE kind = 'kategorie' AND deleted_at IS NULL) u, tausch
WHERE NOT EXISTS (SELECT 1 FROM cards c WHERE c.user_id = u.user_id AND kind = 'kategorie' AND title = neu)
ORDER BY user_id, tausch.rowid;
UPDATE cards SET chosen = 0 FROM tausch WHERE kind = 'kategorie' AND title = alt AND hint = alt_hint;

-- Auch im offenen Spiel, solange noch geschrieben wird: Jede alte Kategorie tauscht den Platz mit einer neuen und steht danach
-- hinten zur Auswahl. Gibt es zu ihr schon eine Frage, behält sie ihren Platz, und die neue kommt nach hinten.
UPDATE games SET state = json_set(state, '$.categories', json((
    WITH plan AS (
        SELECT c.key AS place, c.value ->> 'title' AS title, c.value ->> 'hint' AS hint, neu, neu_hint, EXISTS (
            SELECT 1 FROM json_each(games.state, '$.players') p, json_each(p.value, '$.tasks') t
            WHERE t.value ->> 'category' = c.key AND t.value ->> 'question' IS NOT NULL) AS written
        FROM json_each(games.state, '$.categories') c LEFT JOIN tausch ON alt = c.value ->> 'title' AND alt_hint = c.value ->> 'hint'
    )
    SELECT json_group_array(json_object('title', title, 'hint', hint)) FROM (
        SELECT 0 AS later, place, iif(neu IS NULL OR written, title, neu) AS title, iif(neu IS NULL OR written, hint, neu_hint) AS hint FROM plan
        UNION ALL
        SELECT 1, place, iif(written, neu, title), iif(written, neu_hint, hint) FROM plan WHERE neu IS NOT NULL
        ORDER BY later, place)
)))
WHERE state ->> 'phase' IN ('lobby', 'erklaerung', 'teams', 'schreiben');
DROP TABLE tausch;
