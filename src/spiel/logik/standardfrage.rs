//! Feste Fragen: Bei manchen Kategorien ist schon der Hinweis die Frage. Dann reichen vier Antworten.

use serde_json::Value;

use super::Category;

impl Category {
    /// Die feste Frage, wie sie am Abend allein auf dem Bildschirm steht, darum mit dem Namen des Autors.
    pub fn fixed_question(&self, name: &str) -> Option<String> {
        // Spiele von vor Version 0.1.3 kennen das Feld nicht. Für sie gilt die Frage aus dem Startsatz.
        let question = self.question.clone().or_else(|| supplied(&self.title))?;
        (!question.is_empty()).then(|| question.replace("{Name}", name))
    }

    /// Hier passt eine Schätzfrage am besten, das Handy schlägt sie gleich vor.
    pub fn is_about_prices(&self) -> bool {
        ["Preis schätzen", "Guess the price"].contains(&self.title.as_str())
    }
}

fn supplied(title: &str) -> Option<String> {
    let cards: Vec<Value> = serde_json::from_str(include_str!("../../texte/karten.json")).ok()?;
    cards.iter().find(|c| c["kind"] == "kategorie" && c["title"] == title)?["question"].as_str().map(String::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feste_fragen_auch_in_alten_spielen() {
        let category = |title: &str, question: Option<&str>| Category { title: title.into(), hint: String::new(), question: question.map(String::from) };
        let asks = |title, question| category(title, question).fixed_question("Anna");
        assert_eq!(asks("Bettgeflüster", None).as_deref(), Some("Was passiert bei Anna, wenn das Licht aus ist?"));
        assert_eq!(asks("Bettgeflüster", Some("")), None, "abgeschaltet");
        assert_eq!(asks("Eigene", Some("Was mag {Name}?")).as_deref(), Some("Was mag Anna?"));
        assert_eq!(asks("Zitate aus der Runde", None), None);
    }

    #[test]
    fn vorhandene_karten_bekommen_dieselben_fragen() {
        let update = include_str!("../../../migrations/0006_feste_frage.sql");
        let cards: Vec<Value> = serde_json::from_str(include_str!("../../texte/karten.json")).unwrap();
        let fixed: Vec<_> = cards.iter().filter(|c| c["question"].is_string()).collect();
        assert_eq!(fixed.len(), update.matches("WHEN").count());
        for c in fixed {
            assert!(update.contains(&format!("WHEN '{}' THEN '{}'", c["title"].as_str().unwrap(), c["question"].as_str().unwrap())), "{c}");
        }
    }
}
