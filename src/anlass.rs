//! Anlässe: passende Kategorien und Einstellungen für Silvester, Geburtstag und mehr. Sie gelten nur für das eine Quiz.

use std::sync::LazyLock;

use bauhaus_kit::{AppError, AppResult};
use serde::{Deserialize, Serialize};

use crate::spiel::logik::{Category, Penalty};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Occasion {
    pub key: String,
    label: String,
    /// So heißt das Quiz, wenn niemand einen Namen eingibt.
    pub quiz: String,
    /// Mit Countdown zum Jahreswechsel.
    #[serde(default)]
    pub countdown: bool,
    #[serde(default)]
    pub dry: bool,
    #[serde(default)]
    pub seconds: Option<i64>,
    /// Passende Kategorien aus den Karten, nach Titel.
    pub categories: Vec<String>,
    /// Kategorien, die es nur hier gibt.
    pub own: Vec<Category>,
    /// Eigene Strafen und Schlagzeilen ersetzen die Karten. Leer heißt: Es gelten die Karten.
    #[serde(default, skip_serializing)]
    truths: Vec<String>,
    #[serde(default, skip_serializing)]
    dares: Vec<String>,
    #[serde(default, skip_serializing)]
    pub headlines: Vec<String>,
}

static ALL: LazyLock<Vec<Occasion>> = LazyLock::new(|| serde_json::from_str(include_str!("anlaesse.json")).expect("anlaesse.json ist gültig"));

pub fn all() -> &'static [Occasion] {
    &ALL
}

/// Leer heißt: ohne besonderen Anlass.
pub fn find(key: &str) -> AppResult<Option<&'static Occasion>> {
    if key.is_empty() {
        return Ok(None);
    }
    ALL.iter().find(|o| o.key == key).map(Some).ok_or_else(|| AppError::bad("Diesen Anlass gibt es nicht."))
}

impl Occasion {
    /// Nimmt die eigenen Kategorien dazu und tauscht die Strafen, wenn der Anlass eigene hat.
    pub fn apply(&self, categories: &mut Vec<Category>, dares: &mut Vec<(Penalty, String)>) {
        for own in &self.own {
            if !categories.iter().any(|c| c.title == own.title) {
                categories.push(own.clone());
            }
        }
        for (kind, texts) in [(Penalty::Wahrheit, &self.truths), (Penalty::Pflicht, &self.dares)] {
            if !texts.is_empty() {
                dares.retain(|d| d.0 != kind);
                dares.extend(texts.iter().map(|t| (kind, t.clone())));
            }
        }
    }

    pub fn titles(&self) -> Vec<String> {
        self.own.iter().map(|c| &c.title).chain(&self.categories).cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anlaesse_passen_zu_den_karten() {
        let start = include_str!("karten.json");
        assert_eq!(all().len(), 5);
        for o in all() {
            assert_eq!(o.titles().len(), 10, "{}", o.key);
            assert!(o.categories.iter().all(|t| start.contains(&format!("\"title\": \"{t}\""))), "{}", o.key);
            assert!(o.quiz.chars().count() <= 30);
            for c in &o.own {
                assert!(c.title.chars().count() <= 40 && c.hint.chars().count() <= 160, "{}", c.title);
                assert!(c.question.as_ref().is_none_or(|q| q.chars().count() <= 120 && q.contains("{Name}")), "{}", c.title);
            }
        }
    }
}
