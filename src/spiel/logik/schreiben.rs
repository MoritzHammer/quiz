//! Überlegungsphase: Aufträge verteilen, Fragen und Strafen annehmen, am Ende einsammeln.

use bauhaus_kit::{AppError, AppResult};

use super::{shuffle, text, Dare, Draft, Game, Penalty, Phase, Player, Question, Task};

impl Game {
    /// Verschiedene Kategorien für einen Spieler, zuerst die, zu denen es bisher am wenigsten Fragen gibt.
    pub(super) fn tasks(&self) -> Vec<Task> {
        let load = |c: usize| self.players.iter().flat_map(|p| &p.tasks).filter(|t| t.category == c).count();
        let mut order: Vec<usize> = (0..self.rules.rounds).collect();
        shuffle(&mut order);
        order.sort_by_key(|c| load(*c));
        order.truncate(self.rules.per_player);
        order.into_iter().map(|category| Task { category, question: None }).collect()
    }

    pub(super) fn writing(&mut self, token: &str) -> AppResult<&mut Player> {
        if self.phase != Phase::Schreiben {
            return Err(AppError::Conflict("Die Überlegungsphase ist vorbei.".into()));
        }
        self.by_token_mut(token).ok_or(AppError::NotFound)
    }

    pub fn write_question(&mut self, token: &str, slot: usize, draft: Draft) -> AppResult<()> {
        let player = self.writing(token)?;
        let task = player.tasks.get_mut(slot).ok_or(AppError::NotFound)?;
        let options = draft.options.iter().map(|o| text(o, 60, "Jede Antwort")).collect::<AppResult<Vec<_>>>()?;
        if options.len() != 4 || draft.correct >= 4 {
            return Err(AppError::bad("Es braucht vier Antworten, und eine davon ist richtig."));
        }
        let mut distinct: Vec<String> = options.iter().map(|o| o.to_lowercase()).collect();
        distinct.sort();
        distinct.dedup();
        if distinct.len() != 4 {
            return Err(AppError::bad("Zwei Antworten sind gleich."));
        }
        task.question = Some(Draft { title: text(&draft.title, 160, "Die Frage")?, options, correct: draft.correct });
        Ok(())
    }

    pub fn write_penalty(&mut self, token: &str, truth: &str, dare: &str) -> AppResult<()> {
        let player = self.writing(token)?;
        let (truth, dare) = (text(truth, 160, "Die Wahrheit")?, text(dare, 160, "Die Pflicht")?);
        player.truth = truth;
        player.dare = dare;
        Ok(())
    }

    /// Sammelt ein, was fertig ist, nach Kategorien geordnet und darin gemischt.
    pub(super) fn collect(&mut self) -> AppResult<()> {
        let mut questions = Vec::new();
        for p in &self.players {
            let mut written: Vec<&Task> = p.tasks.iter().filter(|t| t.question.is_some()).collect();
            shuffle(&mut written);
            for (turn, t) in written.into_iter().enumerate() {
                let Some(d) = &t.question else { continue };
                // Die meisten schreiben die richtige Antwort zuerst hin.
                let mut order = [0, 1, 2, 3];
                shuffle(&mut order);
                questions.push((turn, Question {
                    category: t.category, author: p.id, author_name: p.name.clone(), title: d.title.clone(),
                    options: order.iter().map(|i| d.options[*i].clone()).collect(),
                    correct: order.iter().position(|i| *i == d.correct).unwrap_or(0),
                    asked: 0, wrong: 0,
                }));
            }
        }
        if questions.is_empty() {
            return Err(AppError::Conflict("Es gibt noch keine einzige Frage.".into()));
        }
        shuffle(&mut questions);
        // Wird nur ein Teil gespielt, kommt von jedem erst eine Frage dran, dann von jedem die zweite.
        questions.sort_by_key(|(turn, _)| *turn);
        if self.rules.questions > 0 {
            questions.truncate(self.rules.questions);
        }
        let mut questions: Vec<Question> = questions.into_iter().map(|(_, q)| q).collect();
        shuffle(&mut questions);
        questions.sort_by_key(|q| q.category);
        for p in &self.players {
            for (kind, text) in [(Penalty::Wahrheit, &p.truth), (Penalty::Pflicht, &p.dare)] {
                if !text.is_empty() {
                    self.dares.push(Dare { kind, text: text.clone(), by: Some(p.id), used: 0 });
                }
            }
        }
        self.questions = questions;
        self.index = 0;
        self.phase = Phase::Kategorie;
        Ok(())
    }
}
