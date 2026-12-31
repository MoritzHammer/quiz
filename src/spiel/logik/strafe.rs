//! Strafen: wählen, urteilen, weitergeben, erledigen.

use std::collections::HashMap;

use bauhaus_kit::{AppError, AppResult};

use super::{shuffle, Choice, Game, Penalty, Phase, COURAGE};

impl Game {
    fn in_penalty(&self, step: u32) -> AppResult<()> {
        self.running()?;
        if self.phase != Phase::Strafe || self.step != step {
            return Err(AppError::Conflict("Diese Strafe ist schon vorbei.".into()));
        }
        Ok(())
    }

    pub(super) fn clear_penalty(&mut self) {
        self.choice = None;
        self.votes.clear();
        self.failed = false;
        self.passed_by = None;
    }

    /// Wahrheit, Pflicht oder Trinken. Von Wahrheit und Pflicht kann man nur noch zum Trinken wechseln.
    pub fn choose(&mut self, step: u32, kind: Penalty) -> AppResult<()> {
        self.in_penalty(step)?;
        if kind == Penalty::Ersatz {
            return Err(AppError::bad("Diese Strafe kann man nicht wählen."));
        }
        if self.choice.as_ref().is_some_and(|c| kind != Penalty::Trinken || c.kind == Penalty::Trinken) {
            return Err(AppError::Conflict("Die Wahl steht schon fest.".into()));
        }
        self.set_choice(kind);
        Ok(())
    }

    fn set_choice(&mut self, kind: Penalty) {
        let victim = self.victims.first().copied().unwrap_or_default();
        let text = match kind {
            Penalty::Trinken if self.victim().is_none_or(|p| self.drinks(p)) => String::new(),
            Penalty::Trinken => self.draw(Penalty::Ersatz, victim),
            _ => self.draw(kind, victim),
        };
        self.votes.clear();
        self.choice = Some(Choice { kind, text });
        self.expect_proof();
    }

    /// Läuft gerade ein Gruppen-Urteil?
    pub fn is_voting(&self) -> bool {
        self.rules.vote && self.phase == Phase::Strafe && self.choice.as_ref().is_some_and(|c| c.kind != Penalty::Trinken)
    }

    /// Geschafft oder nicht? Bis alle geurteilt haben, darf man seine Meinung ändern.
    pub fn vote(&mut self, token: &str, step: u32, ok: bool) -> AppResult<()> {
        if self.phase == Phase::Schlagzeile {
            return self.thumb(token, step, ok);
        }
        self.in_penalty(step)?;
        let id = self.by_token(token).ok_or(AppError::NotFound)?.id;
        if !self.is_voting() || self.victims.first() == Some(&id) {
            return Err(AppError::Conflict("Hier gibt es für dich nichts zu urteilen.".into()));
        }
        self.votes.retain(|v| v.0 != id);
        self.votes.push((id, ok));
        Ok(())
    }

    /// Bei Gleichstand gilt es als geschafft, ohne Urteile auch.
    fn is_rejected(&self) -> bool {
        self.is_voting() && self.votes.iter().filter(|v| !v.1).count() * 2 > self.votes.len()
    }

    /// Das Urteil, sobald alle Verbundenen abgestimmt haben. Schlafende Handys halten niemanden auf.
    pub fn verdict(&self) -> Option<bool> {
        let voted = |id: u32| self.votes.iter().any(|v| v.0 == id);
        let all = self.players.iter().all(|p| p.online == 0 || self.victims.first() == Some(&p.id) || voted(p.id));
        (self.is_voting() && !self.votes.is_empty() && all).then(|| !self.is_rejected())
    }

    /// Joker: die Strafe an jemand anderen weitergeben, bevor man gewählt hat. Zurück an den Absender geht nicht.
    pub fn pass(&mut self, token: &str, step: u32, to: u32) -> AppResult<()> {
        self.in_penalty(step)?;
        let me = self.by_token(token).ok_or(AppError::NotFound)?;
        let id = me.id;
        if !self.rules.joker || me.joker_used || self.choice.is_some() || self.victims.first() != Some(&id) {
            return Err(AppError::Conflict("Dein Joker geht gerade nicht.".into()));
        }
        if to == id || self.passed_by == Some(to) || self.player(to).is_none() {
            return Err(AppError::bad("An diese Person geht es nicht."));
        }
        for p in &mut self.players {
            if p.id == id {
                p.joker_used = true;
                p.punished = p.punished.saturating_sub(1);
            }
            if p.id == to {
                p.punished += 1;
            }
        }
        self.victims[0] = to;
        self.passed_by = Some(id);
        self.step += 1;
        Ok(())
    }

    /// Tauscht mitgelieferte kleine Aufgaben gegen neue, auch mitten im Spiel. Wie oft jede dran war, bleibt. Sagt, ob sich etwas geändert hat.
    pub fn relax(&mut self, new: &HashMap<String, String>) -> bool {
        let mut changed = false;
        for d in self.dares.iter_mut().filter(|d| d.kind == Penalty::Ersatz) {
            if let Some(text) = new.get(&d.text) {
                d.text = text.clone();
                changed = true;
            }
        }
        changed
    }

    /// Zuerst das Selbstgeschriebene, dann der Vorrat, dann von vorn. Nie das Eigene, außer es gibt sonst nichts.
    pub(super) fn draw(&mut self, kind: Penalty, victim: u32) -> String {
        let mut order: Vec<usize> = (0..self.dares.len()).filter(|i| self.dares[*i].kind == kind).collect();
        shuffle(&mut order);
        order.sort_by_key(|i| {
            let d = &self.dares[*i];
            (d.by == Some(victim), d.used, d.by.is_none())
        });
        match order.first() {
            Some(i) => {
                self.dares[*i].used += 1;
                self.dares[*i].text.clone()
            }
            None => "Die Runde denkt sich etwas aus.".into(),
        }
    }

    /// Strafe erledigt, der Nächste ist dran. Ohne Wahl wird übersprungen. Sagt die Gruppe „nicht geschafft“, wird erst getrunken.
    pub(super) fn punish(&mut self, now: i64) {
        if self.is_rejected() {
            self.set_choice(Penalty::Trinken);
            self.failed = true;
            return;
        }
        let (choice, sips) = (self.choice.take(), self.sips());
        let courage = COURAGE * self.sip_factor();
        let victim = self.victims.first().copied().unwrap_or_default();
        let dry = self.rules.dry;
        if choice.as_ref().is_some_and(|c| c.kind == Penalty::Trinken) {
            self.drag_along(victim, sips);
        }
        if let (Some(p), Some(choice)) = (self.player_mut(victim), choice) {
            if choice.kind != Penalty::Trinken {
                p.score += courage;
                p.brave += 1;
            } else if p.alcohol && !dry {
                p.sips += sips;
            }
        }
        self.clear_penalty();
        if !self.victims.is_empty() {
            self.victims.remove(0);
        }
        if self.victims.is_empty() {
            self.after_penalties(now);
        }
    }

    /// Alle Strafen sind durch: Jetzt trinken die übrigen Falschtipper, dann geht es weiter.
    pub(super) fn after_penalties(&mut self, now: i64) {
        if self.somebody_drinks() { self.phase = Phase::Prost } else { self.go_on(now) }
    }

    /// Vielleicht ein Foto mit Schlagzeile, vielleicht eine Überraschung, dann gleich die nächste Frage, am Ende der Kategorie die Rangliste. Nach der allerletzten Frage verrät keine Rangliste den Sieger.
    pub(super) fn go_on(&mut self, now: i64) {
        if self.show_headline() {
            return;
        }
        if self.is_last() {
            if self.slides().next().is_some() { self.phase = Phase::Diashow } else { self.award() }
            return;
        }
        self.doubled = false;
        self.clear_glasses();
        if !self.surprise(now) {
            self.proceed(now);
        }
    }

    pub(super) fn award(&mut self) {
        if self.prizes().is_empty() { self.finish() } else { self.phase = Phase::Preise }
    }

    pub(super) fn proceed(&mut self, now: i64) {
        self.event = None;
        self.duel.clear();
        self.clear_glasses();
        if self.ends_category() {
            self.end_category();
        } else {
            self.index += 1;
            self.begin_question(now);
        }
    }
}
