//! Eine Frage: öffnen, Antworten annehmen, schließen und werten.

use bauhaus_kit::{AppError, AppResult};

use super::{shuffle, Answer, Game, Penalty, Phase, Player, AUTHOR, READING_MS};

impl Game {
    /// Eine Antwort gilt einmal und nur für die Frage, die gerade offen ist. Die eigene Frage beantwortet man nicht.
    pub fn answer(&mut self, token: &str, step: u32, value: usize, now: i64) -> AppResult<()> {
        self.running()?;
        if self.phase != Phase::Frage || self.step != step || now >= self.ends_at {
            return Err(AppError::Conflict("Zu spät, die Zeit ist um.".into()));
        }
        if now < self.opens_at {
            return Err(AppError::Conflict("Noch nicht, erst lesen.".into()));
        }
        if value >= 4 {
            return Err(AppError::bad("Diese Antwort gibt es nicht."));
        }
        let author = self.questions[self.index].author;
        let player = self.by_token_mut(token).ok_or(AppError::NotFound)?;
        if player.id == author {
            return Err(AppError::Conflict("Das ist deine eigene Frage.".into()));
        }
        if player.answer.is_some() {
            return Err(AppError::Conflict("Du hast schon geantwortet.".into()));
        }
        player.answer = Some(Answer { value, at: now });
        Ok(())
    }

    /// Zeit abgelaufen, oder alle Verbundenen haben geantwortet. Wessen Handy schläft, der hält niemanden auf.
    pub fn is_due(&self, now: i64) -> bool {
        let Some(q) = self.question().filter(|_| self.phase == Phase::Frage && self.paused.is_none()) else { return false };
        now >= self.ends_at
            || (self.players.iter().any(|p| p.answer.is_some()) && self.players.iter().all(|p| p.id == q.author || p.online == 0 || p.answer.is_some()))
    }

    pub(super) fn open(&mut self, now: i64) {
        self.phase = Phase::Frage;
        self.opens_at = now + READING_MS;
        self.ends_at = self.opens_at + self.rules.seconds * 1000;
        self.victims.clear();
        self.clear_penalty();
        for p in &mut self.players {
            p.answer = None;
            p.right = false;
            p.gained = 0;
            p.sips_now = 0;
            p.task_now.clear();
        }
    }

    /// Richtig: 500 bis 1000 Punkte je nach Tempo, dazu 100 je weiterer richtiger Antwort in Folge, höchstens 500.
    /// Die letzte Frage zählt doppelt, wenn es so eingestellt ist.
    pub fn close(&mut self) {
        let (correct, author) = (self.questions[self.index].correct, self.questions[self.index].author);
        let (opens_at, limit) = (self.opens_at, (self.ends_at - self.opens_at).max(1) as f64);
        let factor = if self.is_double() { 2 } else { 1 };
        for p in self.players.iter_mut().filter(|p| p.id != author) {
            match p.answer.filter(|a| a.value == correct) {
                Some(a) => {
                    let left = 1.0 - (a.at - opens_at) as f64 / limit;
                    p.right = true;
                    p.gained = factor * (500 + (500.0 * left.clamp(0.0, 1.0)).round() as u32 + 100 * p.streak.min(5));
                    p.streak += 1;
                    p.best_streak = p.best_streak.max(p.streak);
                    p.best_ms = Some(p.best_ms.unwrap_or(i64::MAX).min(a.at - opens_at));
                }
                None => p.streak = 0,
            }
        }
        let right = self.players.iter().filter(|p| p.right).count();
        // Es trifft zuerst, wen es bisher am seltensten getroffen hat, dann entscheidet der Zufall.
        let mut wrong: Vec<(u32, u32)> = self.players.iter().filter(|p| !p.right && p.id != author).map(|p| (p.id, p.punished)).collect();
        shuffle(&mut wrong);
        wrong.sort_by_key(|w| w.1);
        let index = self.index;
        self.questions[index].asked = (right + wrong.len()) as u32;
        self.questions[index].wrong = wrong.len() as u32;
        if right > 0 && !wrong.is_empty() {
            if let Some(p) = self.players.iter_mut().find(|p| p.id == author) {
                p.gained = factor * AUTHOR;
            }
        }
        let rest: Vec<u32> = wrong.split_off(self.rules.losers.min(wrong.len())).into_iter().map(|w| w.0).collect();
        self.victims = wrong.into_iter().map(|w| w.0).collect();
        for p in &mut self.players {
            p.score += p.gained;
            if self.victims.contains(&p.id) {
                p.punished += 1;
            }
            if rest.contains(&p.id) && p.alcohol {
                p.sips_now = self.rules.rest_sips;
                p.sips += p.sips_now;
            }
        }
        if self.rules.rest_sips > 0 {
            for id in rest {
                if self.player(id).is_some_and(|p| !p.alcohol) {
                    let task = self.draw(Penalty::Ersatz, id);
                    if let Some(p) = self.player_mut(id) { p.task_now = task; }
                }
            }
        }
        self.phase = Phase::Ergebnis;
        self.step += 1;
    }

    /// Wer die Frage gewonnen hat: der Schnellste unter den Richtigen.
    pub fn winner(&self) -> Option<&Player> {
        self.players.iter().filter(|p| p.right).min_by_key(|p| p.answer.map(|a| a.at))
    }

    /// Wer auf diese Antwort getippt hat.
    pub fn votes_for(&self, option: usize) -> Vec<u32> {
        self.players.iter().filter(|p| p.answer.is_some_and(|a| a.value == option)).map(|p| p.id).collect()
    }
}
