//! Wetten: Punkte darauf setzen, dass man die nächste Frage schafft, bevor man sie kennt.

use bauhaus_kit::{AppError, AppResult};

use super::{Game, Phase};

const BET_MS: i64 = 12_000;
/// Mehr als seine Punkte kann niemand setzen. 0 heißt: lieber nicht.
pub const STAKES: [u32; 4] = [0, 100, 250, 500];

/// Wann gewettet wird, `Rules::bets`.
pub const EVERY_CATEGORY: u8 = 1;
pub const EVERY_QUESTION: u8 = 2;

impl Game {
    /// Die nächste Frage, davor vielleicht eine Wette. Hat noch niemand Punkte, lohnt sie sich nicht.
    pub(super) fn begin_question(&mut self, now: i64) {
        for p in &mut self.players {
            p.bet = None;
        }
        let due = match self.rules.bets {
            EVERY_QUESTION => true,
            EVERY_CATEGORY => self.ends_category(),
            _ => false,
        };
        if !due || self.players.iter().all(|p| self.wrote(p.id) || p.score < STAKES[1]) {
            return self.open(now);
        }
        self.phase = Phase::Wette;
        self.opens_at = now;
        self.ends_at = now + BET_MS;
    }

    pub fn bet(&mut self, token: &str, step: u32, stake: u32, now: i64) -> AppResult<()> {
        self.running()?;
        if self.phase != Phase::Wette || self.step != step || now >= self.ends_at {
            return Err(AppError::Conflict("Zu spät, die Wetten sind zu.".into()));
        }
        let id = self.by_token(token).ok_or(AppError::NotFound)?.id;
        if self.wrote(id) {
            return Err(AppError::Conflict("Gleich kommt deine eigene Frage.".into()));
        }
        let player = self.player_mut(id).ok_or(AppError::NotFound)?;
        if !STAKES.contains(&stake) || stake > player.score {
            return Err(AppError::bad("So viel kannst du nicht setzen."));
        }
        if player.bet.is_some() {
            return Err(AppError::Conflict("Dein Einsatz steht schon.".into()));
        }
        player.bet = Some(stake);
        Ok(())
    }

    /// Zeit um, oder alle Verbundenen haben gesetzt.
    pub(super) fn bets_are_in(&self, now: i64) -> bool {
        self.phase == Phase::Wette
            && self.paused.is_none()
            && (now >= self.ends_at
                || (self.players.iter().any(|p| p.bet.is_some()) && self.players.iter().all(|p| self.wrote(p.id) || p.online == 0 || p.bet.is_some())))
    }

    /// Zahlt nach der Auswertung aus. `won` sagt, wer es geschafft hat.
    pub(super) fn settle(&mut self, won: impl Fn(u32) -> bool) {
        let author = self.question().map(|q| q.author);
        for p in &mut self.players {
            // Ein Einsatz auf die eigene Frage kann noch aus einer älteren Version stammen. Er gilt nicht.
            if Some(p.id) == author {
                p.bet = None;
            }
            let Some(stake) = p.bet.filter(|s| *s > 0) else { continue };
            p.bet_won = won(p.id);
            if p.bet_won {
                p.score += stake;
                p.bet_sum += i64::from(stake);
            } else {
                p.score = p.score.saturating_sub(stake);
                p.bet_sum -= i64::from(stake);
            }
        }
    }
}
