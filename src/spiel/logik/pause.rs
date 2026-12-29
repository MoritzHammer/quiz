//! Pause von Hand und der Countdown, ab Werk zu Mitternacht an Silvester. Solange Pause ist, läuft keine Zeit und kein Knopf wirkt.

use bauhaus_kit::{AppError, AppResult};
use serde::{Deserialize, Serialize};

use super::{text, Game, Phase};

/// So lange vorher beginnt der Countdown. Eine offene Frage darf noch zu Ende gehen, aber nicht länger als `LATEST_MS`.
const EARLY_MS: i64 = 3 * 60 * 1000;
const LATEST_MS: i64 = 60 * 1000;
const FARTHEST_MS: i64 = 366 * 24 * 60 * 60 * 1000;
/// Dauer der Probe.
const TRIAL_MS: i64 = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pause {
    pub at: i64,
    /// Ziel des Countdowns. `None` ist eine Pause von Hand.
    pub until: Option<i64>,
    pub trial: bool,
}

impl Game {
    pub(super) fn running(&self) -> AppResult<()> {
        if self.paused.is_some() { Err(AppError::Conflict("Gerade ist Pause.".into())) } else { Ok(()) }
    }

    /// Ist schon Pause, bleibt es dabei. `trial` zeigt den Countdown zur Probe.
    pub fn pause(&mut self, trial: bool, now: i64) {
        let until = trial.then_some(now + TRIAL_MS);
        self.paused.get_or_insert(Pause { at: now, until, trial });
    }

    /// Weiter, wo es aufgehört hat: Die Frage behält ihre Restzeit.
    pub fn resume(&mut self, now: i64) {
        let Some(pause) = self.paused.take() else { return };
        // Wer den Countdown beendet, will ihn nicht gleich wieder haben.
        if pause.until.is_some() && !pause.trial {
            self.midnight = None;
        }
        let delay = (now - pause.at).max(0);
        self.opens_at += delay;
        self.ends_at += delay;
        for a in self.players.iter_mut().filter_map(|p| p.answer.as_mut()) {
            a.at += delay;
        }
    }

    /// Stellt den Countdown auf einen anderen Moment, `None` schaltet ihn ab.
    pub fn set_countdown(&mut self, at: Option<i64>, wish: &str, now: i64) -> AppResult<()> {
        if at.is_some_and(|t| t <= now || t - now > FARTHEST_MS) {
            return Err(AppError::bad("Der Moment muss in der Zukunft liegen, höchstens ein Jahr entfernt."));
        }
        self.wish = if wish.trim().is_empty() { String::new() } else { text(wish, 40, "Der Glückwunsch")? };
        self.midnight = at;
        self.rules.midnight = at.is_some();
        Ok(())
    }

    /// Startet den Countdown, wenn es so weit ist. Aus einer Pause von Hand wird dabei der Countdown.
    pub fn count_down(&mut self, now: i64) -> bool {
        let Some(midnight) = self.midnight.filter(|m| self.rules.midnight && now < *m && self.paused.is_none_or(|p| p.until.is_none())) else { return false };
        let lead = if self.phase == Phase::Frage && self.paused.is_none() { LATEST_MS } else { EARLY_MS };
        if midnight - now > lead {
            return false;
        }
        let at = self.paused.map_or(now, |p| p.at);
        self.paused = Some(Pause { at, until: Some(midnight), trial: false });
        true
    }
}
