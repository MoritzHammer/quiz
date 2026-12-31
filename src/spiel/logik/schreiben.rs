//! Überlegungsphase: Aufträge verteilen, Fragen und Strafen annehmen, am Ende einsammeln.

use bauhaus_kit::{AppError, AppResult};

use super::{shuffle, text, Dare, Draft, Game, Number, Penalty, Phase, Player, Question, Task, MAX_NUMBER};

/// Autor, Name und was er geschrieben hat, je mit Kategorie.
type Source<'a> = (u32, &'a str, Vec<(usize, &'a Draft)>);

impl Player {
    pub fn is_ready(&self) -> bool {
        self.tasks.iter().all(|t| t.question.is_some()) && !self.truth.is_empty() && !self.dare.is_empty() && self.headline.as_ref().is_none_or(|h| h.image.is_some())
    }
}

impl Game {
    /// Gibt einem Spieler so viele Aufträge, wie eingestellt sind: verschiedene Kategorien, zuerst die, zu denen es bisher am
    /// wenigsten Fragen gibt. Was schon geschrieben ist, bleibt.
    pub(super) fn assign(&mut self, i: usize) {
        let want = self.rules.per_player.min(self.rules.rounds);
        let rounds = self.rules.rounds;
        let mut tasks = std::mem::take(&mut self.players[i].tasks);
        tasks.retain(|t| t.question.is_some() || t.category < rounds);
        while tasks.len() > want {
            let Some(open) = tasks.iter().rposition(|t| t.question.is_none()) else { break };
            tasks.remove(open);
        }
        let load = |c: usize| self.players.iter().flat_map(|p| &p.tasks).filter(|t| t.category == c).count();
        let mut free: Vec<usize> = (0..rounds).filter(|c| tasks.iter().all(|t| t.category != *c)).collect();
        shuffle(&mut free);
        free.sort_by_key(|c| load(*c));
        let missing = want.saturating_sub(tasks.len());
        tasks.extend(free.into_iter().take(missing).map(|category| Task { category, question: None }));
        self.players[i].tasks = tasks;
        self.give_headline(i);
    }

    /// Schreiben geht in der Überlegungsphase, auf Wunsch auch schon vorher aus der Lobby.
    pub fn is_writing(&self) -> bool {
        self.phase == Phase::Schreiben || (self.phase == Phase::Lobby && self.rules.early)
    }

    pub(super) fn writing(&mut self, token: &str) -> AppResult<&mut Player> {
        if !self.is_writing() {
            return Err(AppError::Conflict("Gerade kann man nichts schreiben.".into()));
        }
        self.by_token_mut(token).ok_or(AppError::NotFound)
    }

    pub fn write_question(&mut self, token: &str, slot: usize, draft: Draft) -> AppResult<()> {
        let (estimates, polls) = (self.rules.estimates, self.rules.polls);
        let categories = self.categories.clone();
        let player = self.writing(token)?;
        if draft.image.as_ref().is_some_and(|i| !player.uploads.contains(i)) {
            return Err(AppError::bad("Dieses Foto ist nicht angekommen. Nimm es noch einmal."));
        }
        let task = player.tasks.get_mut(slot).ok_or(AppError::NotFound)?;
        if draft.poll {
            if !polls {
                return Err(AppError::bad("Abstimmungen sind heute ausgeschaltet."));
            }
            task.question = Some(Draft { title: text(&draft.title, 160, "Die Frage")?, image: draft.image, poll: true, ..Draft::default() });
            return Ok(());
        }
        if let Some(n) = draft.number {
            if !estimates {
                return Err(AppError::bad("Schätzfragen sind heute ausgeschaltet."));
            }
            if n.value.abs() > MAX_NUMBER {
                return Err(AppError::bad("Diese Zahl ist zu groß."));
            }
            let unit = if n.unit.trim().is_empty() { String::new() } else { text(&n.unit, 20, "Die Einheit")? };
            let title = text(&draft.title, 160, "Die Frage")?;
            task.question = Some(Draft { title, image: draft.image, number: Some(Number { value: n.value, unit }), ..Draft::default() });
            return Ok(());
        }
        let options = draft.options.iter().map(|o| text(o, 120, "Jede Antwort")).collect::<AppResult<Vec<_>>>()?;
        let n = options.len();
        let mut right: Vec<usize> = draft.also.iter().copied().chain([draft.correct]).collect();
        right.sort();
        right.dedup();
        if !(2..=4).contains(&n) || right.iter().any(|i| *i >= n) {
            return Err(AppError::bad("Es braucht zwei bis vier Antworten, und mindestens eine davon ist richtig."));
        }
        let mut distinct: Vec<String> = options.iter().map(|o| o.to_lowercase()).collect();
        distinct.sort();
        distinct.dedup();
        if distinct.len() != n {
            return Err(AppError::bad("Zwei Antworten sind gleich."));
        }
        // Manche Kategorien bringen ihre Frage schon mit.
        let ready = categories[task.category].fixed_question(&player.name).filter(|_| draft.title.trim().is_empty());
        task.question = Some(Draft { title: text(ready.as_deref().unwrap_or(&draft.title), 160, "Die Frage")?, options, correct: right[0], also: right[1..].to_vec(), image: draft.image, ..Draft::default() });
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
        // Gespeicherte Fragen zählen je Autor von früher. Sitzt jemand mit diesem Namen in der Runde, setzt er dabei aus.
        let mut sources: Vec<Source> = self.players.iter().map(|p| (p.id, p.name.as_str(), p.tasks.iter().filter_map(|t| Some((t.category, t.question.as_ref()?))).collect())).collect();
        for s in self.stocked() {
            let category = self.categories.iter().position(|c| c.title == s.category.title).unwrap_or(0);
            match sources.iter_mut().find(|(_, name, _)| name.to_lowercase() == s.author.to_lowercase()) {
                Some((_, _, written)) => written.push((category, &s.draft)),
                None => sources.push((0, &s.author, vec![(category, &s.draft)])),
            }
        }
        for (author, name, mut written) in sources {
            shuffle(&mut written);
            for (turn, (category, d)) in written.into_iter().enumerate() {
                // Die meisten schreiben die richtige Antwort zuerst hin.
                let mut order: Vec<usize> = (0..d.options.len()).collect();
                shuffle(&mut order);
                let place = |old: &usize| order.iter().position(|i| i == old).unwrap_or(0);
                questions.push((turn, Question {
                    category, author, author_name: name.into(), title: d.title.clone(), image: d.image.clone(), number: d.number.clone(), poll: d.poll, elected: Vec::new(),
                    options: order.iter().map(|i| d.options[*i].clone()).collect(),
                    correct: place(&d.correct),
                    also: d.also.iter().map(place).collect(),
                    asked: 0, wrong: 0, skipped: false,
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
        for s in &self.stock {
            for (kind, texts) in [(Penalty::Wahrheit, &s.truths), (Penalty::Pflicht, &s.dares)] {
                self.dares.extend(texts.iter().map(|text| Dare { kind, text: text.clone(), by: None, used: 0 }));
            }
        }
        self.questions = questions;
        self.index = 0;
        self.start_category();
        Ok(())
    }
}
