//! Der Aushang: Mit einer PIN steht das Quiz öffentlich in der Liste der laufenden Quizze, und wer sie kennt, kann beitreten.
//! Die Liste nennt nie den Code oder die PIN, nur eine eigene Nummer, die sonst nichts öffnet.

use bauhaus_kit::{AppError, AppResult};
use serde::{Deserialize, Serialize};

use super::{Game, Phase};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Aushang {
    pub id: String,
    pub pin: String,
}

impl Game {
    /// Leere PIN: Das Quiz verschwindet aus der Liste. `id` gilt nur, wenn es noch nicht darin steht.
    pub fn set_pin(&mut self, pin: &str, id: String) -> AppResult<()> {
        let pin = pin.trim();
        if pin.is_empty() {
            self.aushang = None;
            return Ok(());
        }
        if !(4..=8).contains(&pin.len()) || !pin.bytes().all(|b| b.is_ascii_digit()) {
            return Err(AppError::bad("Die PIN hat 4 bis 8 Ziffern."));
        }
        let id = self.aushang.take().map_or(id, |a| a.id);
        self.aushang = Some(Aushang { id, pin: pin.into() });
        Ok(())
    }

    /// Steht das Quiz gerade in der Liste? Ein beendetes nicht mehr.
    pub fn listed(&self) -> Option<&Aushang> {
        self.aushang.as_ref().filter(|_| self.phase != Phase::Ende)
    }
}
