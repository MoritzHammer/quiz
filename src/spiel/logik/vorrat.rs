//! Fragen aus einem früheren Quiz: aus dem Spiel herauslesen, in ein anderes übernehmen.

use bauhaus_kit::{AppError, AppResult};
use serde::{Deserialize, Serialize};

use super::{Category, Draft, Game, Phase};

/// So viele gespeicherte Fragen passen in ein Quiz.
const MOST: usize = 200;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Stored {
    pub category: Category,
    pub author: String,
    pub draft: Draft,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct QuestionSet {
    /// Nummer in der Datenbank, 0 vor dem Speichern.
    #[serde(default)]
    pub id: i64,
    pub name: String,
    pub questions: Vec<Stored>,
    pub truths: Vec<String>,
    pub dares: Vec<String>,
}

impl QuestionSet {
    pub fn images(&self) -> impl Iterator<Item = &String> {
        self.questions.iter().filter_map(|q| q.draft.image.as_ref())
    }
}

impl Game {
    /// Alles, was in diesem Quiz geschrieben wurde, samt dem, was schon von früher kam.
    pub fn as_set(&self) -> AppResult<QuestionSet> {
        let mut set = QuestionSet { name: self.name.clone(), ..QuestionSet::default() };
        for p in &self.players {
            for t in &p.tasks {
                if let Some(draft) = &t.question {
                    set.questions.push(Stored { category: self.categories[t.category].clone(), author: p.name.clone(), draft: draft.clone() });
                }
            }
            set.truths.extend(Some(&p.truth).filter(|t| !t.is_empty()).cloned());
            set.dares.extend(Some(&p.dare).filter(|t| !t.is_empty()).cloned());
        }
        for old in &self.stock {
            set.questions.extend(old.questions.iter().cloned());
            set.truths.extend(old.truths.iter().cloned());
            set.dares.extend(old.dares.iter().cloned());
        }
        if set.questions.is_empty() {
            return Err(AppError::Conflict("Es gibt noch keine einzige Frage.".into()));
        }
        Ok(set)
    }

    pub(super) fn stocked(&self) -> impl Iterator<Item = &Stored> {
        self.stock.iter().flat_map(|s| &s.questions)
    }

    /// Nimmt gespeicherte Fragen dazu, samt ihren Kategorien. Nur in der Lobby.
    pub fn add_set(&mut self, set: QuestionSet) -> AppResult<()> {
        if self.phase != Phase::Lobby {
            return Err(AppError::Conflict("Das geht nur, bevor das Spiel startet.".into()));
        }
        if self.stock.iter().any(|s| s.id == set.id) {
            return Err(AppError::Conflict("Diese Fragen sind schon dabei.".into()));
        }
        if self.stocked().count() + set.questions.len() > MOST {
            return Err(AppError::Conflict(format!("Mehr als {MOST} gespeicherte Fragen passen nicht in ein Quiz.")));
        }
        for q in &set.questions {
            if !self.categories.iter().any(|c| c.title == q.category.title) {
                self.categories.push(q.category.clone());
            }
        }
        self.stock.push(set);
        self.keep_categories()
    }

    pub fn drop_set(&mut self, id: i64) -> AppResult<()> {
        if self.phase != Phase::Lobby {
            return Err(AppError::Conflict("Das geht nur, bevor das Spiel startet.".into()));
        }
        self.stock.retain(|s| s.id != id);
        if self.stock.is_empty() {
            self.rules.per_player = self.rules.per_player.max(1);
        }
        self.keep_categories()
    }

    /// Dieselbe Auswahl noch einmal: Kategorien mit gespeicherten Fragen kommen dabei von selbst dazu.
    fn keep_categories(&mut self) -> AppResult<()> {
        let chosen: Vec<String> = self.categories.iter().take(self.rules.rounds).map(|c| c.title.clone()).collect();
        self.choose_categories(&chosen)
    }
}
