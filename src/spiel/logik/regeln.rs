//! Was der Spielleiter einstellen kann. Fehlt etwas in einem alten Spielstand, gilt der Standard.

use bauhaus_kit::{AppError, AppResult};
use serde::{Deserialize, Serialize};

use super::MAX_PLAYERS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rules {
    /// So viele Kategorien werden gespielt, die ersten der Liste. Siehe `choose_categories`.
    pub rounds: usize,
    /// So viele Fragen denkt sich jeder aus, jede in einer anderen Kategorie. Keine geht nur mit gespeicherten Fragen.
    pub per_player: usize,
    /// So viele Fragen werden höchstens gespielt, 0 heißt alle.
    pub questions: usize,
    /// So viele Falschtipper bekommen je Frage eine Strafe, ausgelost. `MAX_PLAYERS` heißt: alle.
    pub losers: usize,
    /// So viel trinkt, wer Wahrheit und Pflicht nicht will.
    pub sips: u32,
    /// So viel trinken die übrigen Falschtipper sofort.
    pub rest_sips: u32,
    pub seconds: i64,
    /// Gruppen-Urteil: Die anderen stimmen ab, ob Wahrheit oder Pflicht geschafft ist.
    pub vote: bool,
    /// Jeder darf einmal am Abend seine Strafe weitergeben.
    pub joker: bool,
    /// Die letzte Frage zählt doppelt.
    pub finale: bool,
    pub prizes: bool,
    /// Pause mit Countdown kurz vor Mitternacht.
    pub midnight: bool,
    /// Fragen schon vor dem Abend schreiben: Wer beitritt, bekommt gleich seine Aufträge.
    pub early: bool,
    /// Statt vier Antworten darf man auch nach einer Zahl fragen.
    pub estimates: bool,
    /// Abstimmungen: Alle wählen jemanden aus der Runde, wer die meisten Stimmen hat, trinkt und bekommt Punkte.
    pub polls: bool,
    /// Im Schnitt alle so viele Fragen eine Überraschung, 0 heißt nie. Welche, sagen `duels` und `events`.
    pub surprises: u32,
    pub duels: bool,
    pub events: bool,
    /// Je Kategorie zwei Trinkpartner: Trinkt der eine, trinkt der andere mit.
    pub partners: bool,
    /// Wetten: 0 nie, 1 einmal je Kategorie, 2 vor jeder Frage.
    pub bets: u8,
    /// Emojis vom Handy fliegen über den großen Bildschirm.
    pub reactions: bool,
    /// So viele Teams, 0 heißt jeder für sich.
    pub teams: u8,
    /// Beweisfotos von Pflichtaufgaben, am Ende eine Diashow.
    pub proofs: bool,
    /// Jeder lädt ein Foto zu einer Schlagzeile hoch, die anderen geben zwischen den Fragen Daumen hoch oder runter.
    pub headlines: bool,
    /// Ein Quiz ganz ohne Trinken: Alle bekommen kleine Aufgaben, egal was sie beim Beitreten gewählt haben.
    pub dry: bool,
    /// Das Admin-Handy wandert nach jeder Kategorie zum Nächsten.
    pub admin_moves: bool,
}

impl Default for Rules {
    fn default() -> Self {
        Self { rounds: 10, per_player: 2, questions: 0, losers: 2, sips: 2, rest_sips: 1, seconds: 15, vote: true, joker: true, finale: true, prizes: true, midnight: true, early: false, estimates: true, polls: true, surprises: 5, duels: true, events: true, partners: true, bets: 1, reactions: true, teams: 0, proofs: false, headlines: true, dry: false, admin_moves: false }
    }
}

impl Rules {
    pub(super) fn check(self, categories: usize) -> AppResult<Self> {
        let ok = (1..=categories).contains(&self.rounds) && self.per_player <= 5 && self.questions <= 200 && self.losers <= MAX_PLAYERS && (1..=5).contains(&self.sips) && self.rest_sips <= 5 && (5..=120).contains(&self.seconds) && self.surprises <= 50 && self.bets <= 2 && matches!(self.teams, 0 | 2..=4);
        if ok { Ok(self) } else { Err(AppError::bad("Diese Regeln gehen nicht.")) }
    }
}
