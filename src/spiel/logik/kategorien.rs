//! Auswahl der Kategorien vor dem Start.

use bauhaus_kit::{AppError, AppResult};

use super::{Category, Game, Phase};

impl Game {
    /// Fragen, die es zu dieser Kategorie schon gibt.
    pub fn written(&self, category: usize) -> usize {
        self.players.iter().flat_map(|p| &p.tasks).filter(|t| t.category == category && t.question.is_some()).count() + self.stocked().filter(|s| s.category.title == self.categories[category].title).count()
    }

    /// Nimmt neue Karten hinten in die Liste auf und übernimmt geänderte Hinweise und feste Fragen.
    pub fn add_categories(&mut self, cards: Vec<Category>) {
        for card in cards {
            match self.categories.iter_mut().find(|c| c.title == card.title) {
                Some(c) => *c = card,
                None => self.categories.push(card),
            }
        }
    }

    /// Welche Kategorien drankommen, nach Titel. Sie stehen danach vorn in der Liste. Wozu es schon Fragen gibt, das bleibt dabei.
    pub fn choose_categories(&mut self, titles: &[String]) -> AppResult<()> {
        if self.phase != Phase::Lobby {
            return Err(AppError::Conflict("Die Kategorien stehen fest, das Spiel läuft schon.".into()));
        }
        let (mut order, rest): (Vec<usize>, Vec<usize>) = (0..self.categories.len()).partition(|i| titles.contains(&self.categories[*i].title) || self.written(*i) > 0);
        if order.is_empty() {
            return Err(AppError::bad("Such mindestens eine Kategorie aus."));
        }
        self.rules.rounds = order.len();
        order.extend(rest);
        self.categories = order.iter().map(|i| self.categories[*i].clone()).collect();
        for t in self.players.iter_mut().flat_map(|p| &mut p.tasks) {
            t.category = order.iter().position(|i| *i == t.category).unwrap_or(0);
        }
        if self.rules.early {
            (0..self.players.len()).for_each(|i| self.assign(i));
            self.step += 1;
        }
        Ok(())
    }
}
