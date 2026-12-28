//! Überraschungen zwischen zwei Fragen: ein Duell im Schnelltippen oder ein Zufallsereignis.

use bauhaus_kit::{AppError, AppResult};
use serde::{Deserialize, Serialize};

use super::{random, shuffle, Game, Lang, Penalty, Phase, Player, READING_MS};

const DUEL_MS: i64 = 8_000;
/// So lange dürfen die letzten Tipper noch unterwegs sein.
const GRACE_MS: i64 = 600;
/// Schneller tippt kein Mensch. Mehr zählt nicht.
const TAPS_PER_SECOND: i64 = 20;
pub const DUEL_POINTS: u32 = 300;
const RULE_MS: i64 = 10 * 60 * 1000;

/// Regeln, die auch ohne Trinken etwas taugen.
const DRY_RULES: [&str; 6] = [
    "Niemand sagt „ja“ oder „nein“.",
    "Niemand nennt jemanden beim Namen.",
    "Gegessen und getrunken wird nur mit der linken Hand.",
    "Alle sprechen sich mit „Sie“ an.",
    "Wer aufsteht, verbeugt sich vor der Runde.",
    "Jeder Satz endet mit „meine Damen und Herren“.",
];
const NEW_RULES: [&str; 10] = [
    "Niemand sagt „ja“ oder „nein“.",
    "Niemand nennt jemanden beim Namen.",
    "Getrunken wird nur mit der linken Hand.",
    "Wer flucht, trinkt einen Schluck.",
    "Wer aufs Handy schaut, obwohl keine Frage läuft, trinkt.",
    "Vor jedem Schluck wird angestoßen.",
    "Wer „trinken“ sagt, trinkt.",
    "Wer lacht, während jemand eine Strafe macht, trinkt mit.",
    "Alle sprechen sich mit „Sie“ an.",
    "Wer zuletzt aufsteht, wenn jemand „Prost“ ruft, trinkt.",
];

const DRY_RULES_EN: [&str; 6] = [
    "Nobody says “yes” or “no”.",
    "Nobody calls anyone by their name.",
    "Eating and drinking with your left hand only.",
    "Everyone speaks like royalty.",
    "Whoever stands up takes a bow.",
    "Every sentence ends with “ladies and gentlemen”.",
];
const NEW_RULES_EN: [&str; 10] = [
    "Nobody says “yes” or “no”.",
    "Nobody calls anyone by their name.",
    "Drinking with your left hand only.",
    "Whoever swears takes a sip.",
    "Whoever looks at their phone when there is no question on drinks.",
    "Clink glasses before every sip.",
    "Whoever says “drink” drinks.",
    "Whoever laughs while someone takes their penalty drinks too.",
    "Everyone speaks like royalty.",
    "Whoever is last to stand up when someone shouts “cheers” drinks.",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Event {
    /// Alle trinken.
    Runde,
    /// Eine Regel für zehn Minuten.
    Regel,
    /// Bei der nächsten Frage zählen alle Strafen doppelt.
    Doppelt,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HouseRule {
    pub text: String,
    pub until: i64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Duelist {
    pub id: u32,
    pub taps: u32,
}

impl Game {
    /// Kommt jetzt eine Überraschung? Im Schnitt alle `surprises` Fragen, nie zwei direkt hintereinander.
    pub(super) fn surprise(&mut self, now: i64) -> bool {
        let gap = self.rules.surprises;
        self.calm += 1;
        if gap == 0 || self.calm < 2 || (self.calm < gap * 2 && random(gap as usize) > 0) {
            return false;
        }
        let mut online: Vec<u32> = self.players.iter().filter(|p| p.online > 0).map(|p| p.id).collect();
        let duel = self.rules.duels && online.len() >= 2;
        if !duel && !self.rules.events {
            return false;
        }
        self.calm = 0;
        if duel && (!self.rules.events || random(2) == 0) {
            shuffle(&mut online);
            self.duel = online.into_iter().take(2).map(|id| Duelist { id, taps: 0 }).collect();
            self.phase = Phase::Duell;
        } else {
            // Eine Runde für alle gibt es nur, wo getrunken wird.
            let events = [Event::Regel, Event::Doppelt, Event::Runde];
            let event = events[random(if self.rules.dry { 2 } else { 3 })];
            self.happen(event, now);
        }
        true
    }

    pub(super) fn happen(&mut self, event: Event, now: i64) {
        match event {
            Event::Runde => {
                for p in self.players.iter_mut().filter(|p| p.alcohol) {
                    p.sips += 1;
                }
            }
            Event::Regel => {
                let pool: &[&str] = match (self.lang, self.rules.dry) { (Lang::De, true) => &DRY_RULES, (Lang::De, false) => &NEW_RULES, (Lang::En, true) => &DRY_RULES_EN, (Lang::En, false) => &NEW_RULES_EN };
                self.house_rule = Some(HouseRule { text: pool[random(pool.len())].into(), until: now + RULE_MS });
            }
            Event::Doppelt => self.doubled = true,
        }
        self.event = Some(event);
        self.phase = Phase::Ereignis;
    }

    pub(super) fn start_duel(&mut self, now: i64) {
        self.phase = Phase::Tippen;
        self.opens_at = now + READING_MS;
        self.ends_at = self.opens_at + DUEL_MS;
    }

    /// Das Handy zählt selbst und meldet immer wieder den Stand. Er kann nur wachsen.
    pub fn tap(&mut self, token: &str, step: u32, taps: u32, now: i64) -> AppResult<()> {
        self.running()?;
        let id = self.by_token(token).ok_or(AppError::NotFound)?.id;
        let most = ((now - self.opens_at).clamp(0, DUEL_MS) * TAPS_PER_SECOND / 1000) as u32;
        let mine = self.duel.iter_mut().find(|d| d.id == id);
        match mine {
            Some(d) if self.phase == Phase::Tippen && self.step == step => d.taps = d.taps.max(taps.min(most)),
            _ => return Err(AppError::Conflict("Das Duell ist vorbei.".into())),
        }
        Ok(())
    }

    pub(super) fn duel_is_over(&self, now: i64) -> bool {
        self.phase == Phase::Tippen && self.paused.is_none() && now >= self.ends_at + GRACE_MS
    }

    /// Wer weniger getippt hat. Bei Gleichstand beide.
    pub fn duel_losers(&self) -> Vec<u32> {
        let best = self.duel.iter().map(|d| d.taps).max().unwrap_or_default();
        let tie = self.duel.iter().all(|d| d.taps == best);
        self.duel.iter().filter(|d| tie || d.taps < best).map(|d| d.id).collect()
    }

    pub(super) fn close_duel(&mut self) {
        let (losers, sips) = (self.duel_losers(), self.sips());
        for d in self.duel.clone() {
            if !losers.contains(&d.id) {
                if let Some(p) = self.player_mut(d.id) { p.score += DUEL_POINTS }
                continue;
            }
            self.pour(d.id, sips);
        }
        self.phase = Phase::Duellende;
    }

    /// Lässt jemanden sofort trinken, und seinen Trinkpartner mit.
    pub(super) fn pour(&mut self, id: u32, sips: u32) {
        self.fill(id, sips);
        self.drag_along(id, sips);
    }

    /// Füllt ein Glas, ohne Alkohol gibt es eine kleine Aufgabe. Doppelt trinkt niemand, es zählt das größere.
    pub(super) fn fill(&mut self, id: u32, sips: u32) {
        let Some(alcohol) = self.player(id).map(|p| self.drinks(p)) else { return };
        if sips == 0 {
            return;
        }
        let task = if alcohol || self.player(id).is_some_and(|p| !p.task_now.is_empty()) { None } else { Some( self.draw(Penalty::Ersatz, id)) };
        if let Some(p) = self.player_mut(id) {
            p.joined = false;
            if let Some(task) = task { p.task_now = task }
            if alcohol {
                p.sips += sips.saturating_sub(p.sips_now);
                p.sips_now = p.sips_now.max(sips);
            }
        }
    }

    /// Trinkt diese Person, oder macht sie stattdessen kleine Aufgaben?
    pub fn drinks(&self, p: &Player) -> bool {
        p.alcohol && !self.rules.dry
    }

    pub(super) fn clear_glasses(&mut self) {
        for p in &mut self.players {
            Player::empty_glass(p);
        }
    }

    /// So viel trinkt gerade, wer Wahrheit und Pflicht nicht will, und wer sonst falsch lag.
    pub fn sips(&self) -> u32 {
        self.rules.sips * self.sip_factor()
    }

    pub fn rest_sips(&self) -> u32 {
        self.rules.rest_sips * self.sip_factor()
    }

    pub fn sip_factor(&self) -> u32 {
        if self.doubled { 2 } else { 1 }
    }
}
