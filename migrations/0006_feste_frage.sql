-- Feste Frage einer Kategorie: Dann schreibt man nur noch die vier Antworten. {Name} wird zum Namen der Person.
ALTER TABLE cards ADD COLUMN question TEXT NOT NULL DEFAULT '';

UPDATE cards SET question = CASE title
    WHEN 'Peinlicher geht’s nicht' THEN 'Was davon ist {Name} wirklich passiert?'
    WHEN 'Lügen, mit denen ich durchkam' THEN 'Mit welcher Lüge ist {Name} durchgekommen?'
    WHEN 'Chatverlauf des Grauens' THEN 'Welche Nachricht aus dem Leben von {Name} ist echt?'
    WHEN 'Bettgeflüster' THEN 'Was passiert bei {Name}, wenn das Licht aus ist?'
    WHEN 'Dating-Desaster' THEN 'Welches Date hat {Name} wirklich erlebt?'
    WHEN 'Dinge, die Mama nie erfahren darf' THEN 'Was davon darf die Mama von {Name} nie erfahren?'
    WHEN 'Betrunkene Entscheidungen' THEN 'Was hat {Name} betrunken wirklich gemacht?'
    WHEN 'Fast verhaftet' THEN 'Was davon hat {Name} wirklich erlebt?'
    WHEN 'Drei Lügen, eine Wahrheit' THEN 'Was davon stimmt über {Name}?'
    WHEN 'Jugendsünden' THEN 'Welche Jugendsünde gehört zu {Name}?'
    WHEN 'Verborgene Talente' THEN 'Was kann {Name} wirklich?'
    ELSE '' END
WHERE kind = 'kategorie';
