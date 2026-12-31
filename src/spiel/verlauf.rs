//! Zurück und wieder vor: die letzten Schritte jedes Spiels, nur im Speicher. Nach einem Neustart fängt der Verlauf neu an,
//! das Spiel selbst geht davon nicht verloren.

use bauhaus_kit::{AppError, AppResult};

use super::{logik::{Game, Phase}, now, Entry, Spiele};

const KEPT: usize = 40;

#[derive(Default)]
pub struct Verlauf {
    past: Vec<(Game, i64)>,
    /// Was man mit „Zurück“ verlassen hat. Gilt, solange sich danach nichts am Spiel ändert.
    future: Vec<(Game, i64)>,
}

impl Verlauf {
    pub fn clear(&mut self) {
        self.past.clear();
        self.future.clear();
    }

    /// Fotos, die es nur noch in einem früheren Stand gibt.
    pub fn images(&self) -> impl Iterator<Item = &String> {
        self.past.iter().chain(&self.future).flat_map(|(g, _)| g.images())
    }
}

impl Entry {
    /// Nach jeder Änderung: Ging es einen Schritt weiter, kommt `before` in den Verlauf. `forward` heißt, es war ein einfaches
    /// „Weiter“. Direkt nach einem „Zurück“ gilt dann wieder genau das, was schon war, und nichts wird neu ausgelost.
    pub(super) fn record(&mut self, before: Game, forward: bool, now: i64) {
        let gone = before.players.iter().any(|p| self.game.player(p.id).is_none());
        let still = before.moment() == self.game.moment() || (before.phase == Phase::Lobby && self.game.phase == Phase::Lobby);
        if gone {
            // Wer entfernt wurde, soll mit „Zurück“ nicht wiederkommen.
            self.verlauf.clear();
        } else if still {
            if !self.verlauf.future.is_empty() && self.game.differs(&before) {
                self.verlauf.future.clear();
            }
        } else {
            match self.verlauf.future.pop().filter(|_| forward) {
                Some((mut again, at)) => {
                    again.step_again(&before, at, now);
                    self.game = again;
                }
                None => self.verlauf.future.clear(),
            }
            self.verlauf.past.push((before, now));
            if self.verlauf.past.len() > KEPT {
                self.verlauf.past.remove(0);
            }
            self.game.remote.landed = false;
        }
        self.game.remote.back = !self.verlauf.past.is_empty();
    }

    fn back(&mut self, now: i64) -> AppResult<()> {
        let (mut game, at) = self.verlauf.past.pop().ok_or_else(|| AppError::Conflict("Weiter zurück geht es nicht.".into()))?;
        game.step_back(&self.game, at);
        game.remote.back = !self.verlauf.past.is_empty();
        game.remote.landed = true;
        self.verlauf.future.push((std::mem::replace(&mut self.game, game), now));
        self.dirty = true;
        self.changed.send_replace(());
        Ok(())
    }
}

impl Spiele {
    /// Einen Schritt zurück. Kommt der Druck zu spät oder doppelt, passiert nichts, wie bei „Weiter“.
    pub(super) fn back(&self, code: &str, step: u32, allowed: impl FnOnce(&Game) -> AppResult<()>) -> AppResult<()> {
        let mut games = self.lock();
        let e = games.get_mut(code).ok_or(AppError::NotFound)?;
        allowed(&e.game)?;
        if e.game.step != step {
            return Ok(());
        }
        e.back(now())
    }

    /// Dasselbe vom Admin-Handy. Regeln, Fotos und Preise blättert der Bildschirm selbst zurück, solange einer offen ist.
    pub(super) fn back_by_phone(&self, code: &str, token: &str, step: u32) -> AppResult<()> {
        if self.read(code, |g| Some(g.check_admin(token).is_ok() && g.turned_by_screen())).unwrap_or_default() {
            return self.flash(code, |g| {
                if g.step == step {
                    g.remote.pulled = g.remote.pulled.wrapping_add(1);
                }
                Ok(())
            });
        }
        self.back(code, step, |g| g.check_admin(token).map(|_| ()))
    }
}
