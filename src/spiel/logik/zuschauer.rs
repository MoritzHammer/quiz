//! Was die Zuschauer beitragen: Emojis für den großen Bildschirm und Beweisfotos von Pflichtaufgaben.

use bauhaus_kit::{AppError, AppResult};
use serde::{Deserialize, Serialize};

use super::{Game, Penalty, Phase};

/// So viele Emojis gibt es, die Zeichen selbst stehen in `web/mit/reaktion.js`.
const EMOJIS: u8 = 12;
/// So viele behält das Spiel, damit der Bildschirm bei großem Andrang keines verpasst.
const KEPT: usize = 20;
const COOLDOWN_MS: i64 = 500;
const PHOTOS_PER_DARE: usize = 3;
const PHOTOS_PER_GAME: usize = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Reaction {
    /// Laufende Nummer. Der Bildschirm zeigt nur, was er noch nicht hatte.
    pub n: u32,
    pub id: u32,
    pub emoji: u8,
}

/// Eine gewählte Pflicht und ihre Beweisfotos.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Proof {
    pub step: u32,
    pub name: String,
    pub text: String,
    pub images: Vec<String>,
}

impl Game {
    /// Wer zu schnell drückt, wird still übergangen.
    pub fn react(&mut self, token: &str, emoji: u8, now: i64) -> AppResult<()> {
        let on = self.rules.reactions;
        let p = self.by_token_mut(token).ok_or(AppError::NotFound)?;
        if !on || emoji >= EMOJIS {
            return Err(AppError::bad("Das geht gerade nicht."));
        }
        if now - p.reacted_at < COOLDOWN_MS {
            return Ok(());
        }
        p.reacted_at = now;
        let id = p.id;
        self.reacted += 1;
        self.reactions.push(Reaction { n: self.reacted, id, emoji });
        if self.reactions.len() > KEPT {
            self.reactions.remove(0);
        }
        Ok(())
    }

    /// Merkt sich eine gewählte Pflicht, damit Fotos dazu passen.
    pub(super) fn expect_proof(&mut self) {
        let (Some(victim), Some(choice)) = (self.victim(), &self.choice) else { return };
        if !self.rules.proofs || choice.kind != Penalty::Pflicht {
            return;
        }
        let proof = Proof { step: self.step, name: victim.name.clone(), text: choice.text.clone(), images: Vec::new() };
        self.proofs.retain(|p| !p.images.is_empty());
        self.proofs.push(proof);
    }

    /// Die Pflicht, zu der gerade noch ein Foto passt. Hochladen dauert, deshalb gilt sie bis zur nächsten Pflicht.
    pub fn open_proof(&self, step: u32) -> AppResult<usize> {
        let taken: usize = self.proofs.iter().map(|p| p.images.len()).sum();
        let i = self.proofs.len().checked_sub(1).filter(|i| self.proofs[*i].step == step && self.rules.proofs && self.phase != Phase::Ende);
        let i = i.ok_or_else(|| AppError::Conflict("Dafür ist es zu spät.".into()))?;
        if self.proofs[i].images.len() >= PHOTOS_PER_DARE || taken >= PHOTOS_PER_GAME {
            return Err(AppError::Conflict("Es gibt schon genug Fotos davon.".into()));
        }
        Ok(i)
    }

    pub fn prove(&mut self, step: u32, image: String) -> AppResult<()> {
        let i = self.open_proof(step)?;
        if !self.proofs[i].images.contains(&image) {
            self.proofs[i].images.push(image);
        }
        Ok(())
    }

    /// Die Diashow: je Foto, wer dabei was gemacht hat.
    pub fn slides(&self) -> impl Iterator<Item = (&Proof, &String)> {
        self.proofs.iter().flat_map(|p| p.images.iter().map(move |i| (p, i)))
    }
}
