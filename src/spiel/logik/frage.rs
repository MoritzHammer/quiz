//! Eine Frage: öffnen, Antworten annehmen, schließen und werten.

use bauhaus_kit::{AppError, AppResult};

use super::{shuffle, Answer, Game, Lang, Phase, Player, Question, AUTHOR, MAX_NUMBER, READING_MS};

/// Eine Zahl zu tippen oder jemanden aus der Runde zu suchen, dauert länger als ein Druck.
const TYPING_MS: i64 = 10_000;
/// Haben alle geantwortet, wartet die Frage noch kurz, damit sich auch der Letzte umentscheiden kann.
const CHANGE_MS: i64 = 3_000;

impl Question {
    /// Alle richtigen Antworten.
    pub fn corrects(&self) -> Vec<usize> {
        let mut all: Vec<usize> = self.also.iter().copied().chain([self.correct]).collect();
        all.sort();
        all
    }

    pub fn is_multi(&self) -> bool {
        !self.also.is_empty()
    }

    /// Die richtigen Antworten in Worten.
    pub fn solution(&self, lang: Lang) -> String {
        self.corrects().iter().filter_map(|i| self.options.get(*i)).map(String::as_str).collect::<Vec<_>>().join(lang.pick(" und ", " and "))
    }

    /// Was jemand gewählt hat, in Worten.
    pub fn said(&self, value: i64, lang: Lang) -> String {
        let chosen = |i: usize| if self.is_multi() { value & (1 << i) != 0 } else { value == i as i64 };
        self.options.iter().enumerate().filter(|(i, _)| chosen(*i)).map(|(_, o)| o.as_str()).collect::<Vec<_>>().join(lang.pick(" und ", " and "))
    }

    fn is_answer(&self, value: i64) -> bool {
        let n = self.options.len();
        if self.is_multi() { (1..1 << n).contains(&value) } else { (0..n as i64).contains(&value) }
    }

    /// Bei mehreren richtigen zählt nur genau diese Auswahl.
    fn is_right(&self, value: i64) -> bool {
        let wanted = if self.is_multi() { self.corrects().iter().map(|i| 1 << i).sum() } else { self.correct as i64 };
        value == wanted
    }
}

impl Player {
    /// Abgeschickt, nicht nur angetippt.
    pub fn has_answered(&self) -> bool {
        self.answer.is_some_and(|a| !a.open)
    }
}

impl Game {
    /// Eine Antwort gilt nur für die Frage, die gerade offen ist. Bis die Zeit um ist, darf man sie ändern, das Tempo zählt dann ab der letzten Änderung. Die eigene Frage beantwortet man nicht.
    pub fn answer(&mut self, token: &str, step: u32, value: i64, now: i64) -> AppResult<()> {
        self.running()?;
        if self.phase != Phase::Frage || self.step != step || now >= self.ends_at {
            return Err(AppError::Conflict("Zu spät, die Zeit ist um.".into()));
        }
        if now < self.opens_at {
            return Err(AppError::Conflict("Noch nicht, erst lesen.".into()));
        }
        let q = &self.questions[self.index];
        let ok = if q.poll { self.players.iter().any(|p| i64::from(p.id) == value) } else if q.number.is_some() { value.abs() <= MAX_NUMBER } else { q.is_answer(value) };
        if !ok {
            return Err(AppError::bad("Diese Antwort gibt es nicht."));
        }
        let id = self.by_token(token).ok_or(AppError::NotFound)?.id;
        if self.sits_out(id) {
            return Err(AppError::Conflict("Das ist deine eigene Frage.".into()));
        }
        let player = self.by_token_mut(token).ok_or(AppError::NotFound)?;
        // Dasselbe noch einmal, etwa das Abschicken nach dem Antippen, kostet kein Tempo.
        let at = player.answer.filter(|a| a.value == value).map_or(now, |a| a.at);
        player.answer = Some(Answer { value, at, open: false });
        Ok(())
    }

    /// Bei mehreren richtigen kommt jedes Antippen gleich an. So gilt die Auswahl auch, wenn niemand mehr „Abschicken“ drückt.
    pub fn pick(&mut self, token: &str, step: u32, value: i64, now: i64) -> AppResult<()> {
        if !self.question().is_some_and(Question::is_multi) {
            return Err(AppError::bad("Hier gilt nur eine Antwort."));
        }
        // Alles wieder abgewählt.
        let clear = value == 0;
        self.answer(token, step, if clear { 1 } else { value }, now)?;
        if let Some(p) = self.by_token_mut(token) {
            p.answer = p.answer.filter(|_| !clear).map(|a| Answer { open: true, ..a });
        }
        Ok(())
    }

    /// Zeit abgelaufen, oder alle Verbundenen haben geantwortet und niemand hat eben noch geändert. Wessen Handy schläft, der hält niemanden auf.
    pub fn is_due(&self, now: i64) -> bool {
        if self.duel_is_over(now) || self.bets_are_in(now) || self.is_judged() {
            return true;
        }
        if self.phase != Phase::Frage || self.paused.is_some() {
            return false;
        }
        now >= self.ends_at
            || (self.players.iter().filter_map(|p| p.answer).map(|a| a.at).max().is_some_and(|last| now >= last + CHANGE_MS) && self.players.iter().all(|p| self.sits_out(p.id) || p.online == 0 || p.has_answered()))
    }

    pub(super) fn open(&mut self, now: i64) {
        self.phase = Phase::Frage;
        self.opens_at = now + READING_MS;
        self.ends_at = self.opens_at + self.rules.seconds * 1000;
        if self.question().is_some_and(|q| q.number.is_some() || q.poll) {
            self.ends_at += TYPING_MS;
        }
        self.victims.clear();
        self.clear_penalty();
        for p in &mut self.players {
            p.answer = None;
            p.right = false;
            p.gained = 0;
            p.empty_glass();
        }
    }

    /// Richtig: 500 bis 1000 Punkte je nach Tempo, dazu 100 je weiterer richtiger Antwort in Folge, höchstens 500.
    /// Die letzte Frage zählt doppelt, wenn es so eingestellt ist.
    pub fn close(&mut self, now: i64) {
        self.step += 1;
        if self.phase == Phase::Wette {
            return self.open(now);
        }
        if self.phase == Phase::Tippen {
            return self.close_duel();
        }
        if self.phase == Phase::Schlagzeile {
            return self.close_headline();
        }
        self.phase = Phase::Ergebnis;
        if self.question().is_some_and(|q| q.poll) {
            return self.close_poll();
        }
        if let Some(solution) = self.question().and_then(|q| q.number.as_ref()).map(|n| n.value) {
            return self.close_estimate(solution);
        }
        let question = self.questions[self.index].clone();
        let author = question.author;
        let (opens_at, limit) = (self.opens_at, (self.ends_at - self.opens_at).max(1) as f64);
        let factor = if self.is_double() { 2 } else { 1 };
        for p in self.players.iter_mut().filter(|p| p.id != author) {
            match p.answer.filter(|a| question.is_right(a.value)) {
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
        }
        let winners: Vec<u32> = self.players.iter().filter(|p| p.right).map(|p| p.id).collect();
        self.settle(|id| winners.contains(&id));
        for id in rest {
            self.pour(id, self.rest_sips());
        }
    }

    /// Schätzfrage: 1000 Punkte für den, der am nächsten dran ist, dann gleichmäßig weniger. Wer am weitesten daneben
    /// liegt, trinkt. Gar nichts zu schätzen ist noch weiter daneben.
    fn close_estimate(&mut self, solution: i64) {
        let author = self.questions[self.index].author;
        let factor = if self.is_double() { 2 } else { 1 };
        let off = |p: &Player| p.answer.map_or(i64::MAX, |a| (a.value - solution).abs());
        let mut all: Vec<i64> = self.players.iter().filter(|p| p.id != author).map(off).collect();
        all.sort();
        let (Some(&nearest), Some(&farthest)) = (all.first(), all.last()) else { return };
        let guessed = nearest < i64::MAX;
        let mut far = Vec::new();
        // Allein am nächsten zu sein, wäre für eine Wette zu viel verlangt: Es reicht die bessere Hälfte.
        let better_half: Vec<u32> = self.players.iter().filter(|p| p.id != author && off(p) < i64::MAX && all.iter().filter(|o| **o < off(p)).count() * 2 < all.len()).map(|p| p.id).collect();
        for p in &mut self.players {
            let mine = off(p);
            if p.id == author {
                p.gained = if guessed && nearest < farthest { factor * AUTHOR } else { 0 };
            } else {
                p.right = guessed && mine == nearest;
                if mine < i64::MAX {
                    let better = all.iter().filter(|o| **o < mine).count();
                    p.gained = factor * (1000 * (all.len() - better) / all.len()) as u32;
                }
                if mine == farthest && !p.right {
                    far.push(p.id);
                }
            }
            p.score += p.gained;
        }
        self.settle(|id| better_half.contains(&id));
        for id in far {
            self.pour(id, self.sips());
        }
    }

    /// Wer die Frage gewonnen hat: der Schnellste unter den Richtigen.
    pub fn winner(&self) -> Option<&Player> {
        self.players.iter().filter(|p| p.right).min_by_key(|p| p.answer.map(|a| a.at))
    }
}
