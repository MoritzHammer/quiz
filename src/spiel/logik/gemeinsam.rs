//! Zu mehreren: Trinkpartner auf Zeit und Teams für den ganzen Abend.

use serde::Serialize;

use super::{random, shuffle, Game, Phase};

/// Eine Gruppe mit ihrem Stand. Gezählt wird im Schnitt je Kopf, damit große Teams keinen Vorteil haben.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Team {
    pub id: u8,
    pub score: i64,
    /// Punkte in der laufenden Kategorie.
    pub gained: i64,
}

impl Game {
    /// Neue Kategorie: Punktestand für die Teams merken und zwei Trinkpartner auslosen. Es trifft zuerst, wer noch nicht dran war.
    pub(super) fn start_category(&mut self) {
        self.phase = Phase::Kategorie;
        self.pair.clear();
        for p in &mut self.players {
            p.before = p.score;
        }
        // Zu zweit wäre es immer dasselbe Paar.
        if !self.rules.partners || self.players.len() < 3 {
            return;
        }
        let mut order: Vec<(u32, u32)> = self.players.iter().map(|p| (p.paired, p.id)).collect();
        shuffle(&mut order);
        order.sort_by_key(|o| o.0);
        self.pair = order.into_iter().take(2).map(|o| o.1).collect();
        for p in self.players.iter_mut().filter(|p| self.pair.contains(&p.id)) {
            p.paired += 1;
        }
        self.phase = Phase::Partner;
    }

    pub fn mate(&self, id: u32) -> Option<u32> {
        self.pair.iter().find(|_| self.pair.contains(&id)).and_then(|_| self.pair.iter().copied().find(|m| *m != id))
    }

    /// Wer trinkt, zieht seinen Trinkpartner mit, außer der hat schon etwas im Glas.
    pub(super) fn drag_along(&mut self, id: u32, sips: u32) {
        let Some(mate) = self.mate(id) else { return };
        if sips == 0 || self.player(mate).is_none_or(|p| p.sips_now > 0 || !p.task_now.is_empty()) {
            return;
        }
        self.fill(mate, sips);
        if let Some(p) = self.player_mut(mate) {
            p.joined = true;
        }
    }

    /// Lost die Teams aus, gleich groß, so gut es geht.
    pub(super) fn draw_teams(&mut self) {
        let count = usize::from(self.rules.teams).min(self.players.len()).max(2);
        let mut order: Vec<usize> = (0..self.players.len()).collect();
        shuffle(&mut order);
        for (turn, i) in order.into_iter().enumerate() {
            self.players[i].team = Some((turn % count) as u8);
        }
    }

    /// Wer später kommt, verstärkt das kleinste Team.
    pub(super) fn smallest_team(&self) -> Option<u8> {
        let size = |t: u8| self.players.iter().filter(|p| p.team == Some(t)).count();
        let count = self.players.iter().filter_map(|p| p.team).max()? + 1;
        let first = random(count.into()) as u8;
        (0..count).map(|t| (t + first) % count).min_by_key(|t| size(*t))
    }

    /// Alle Teams, das beste zuerst.
    pub fn teams(&self) -> Vec<Team> {
        let mut all: Vec<Team> = (0..self.rules.teams)
            .filter_map(|id| {
                let members: Vec<_> = self.players.iter().filter(|p| p.team == Some(id)).collect();
                let n = members.len() as i64;
                let mean = |sum: i64| if n == 0 { None } else { Some(sum / n) };
                Some(Team {
                    id,
                    score: mean(members.iter().map(|p| i64::from(p.score)).sum())?,
                    gained: mean(members.iter().map(|p| i64::from(p.score) - i64::from(p.before)).sum())?,
                })
            })
            .collect();
        all.sort_by_key(|t| -t.score);
        all
    }

    /// Das schwächste Team dieser Kategorie. Sind alle gleich gut, trinkt keines.
    pub fn team_losers(&self) -> Vec<u8> {
        let teams = self.teams();
        let (Some(worst), Some(best)) = (teams.iter().map(|t| t.gained).min(), teams.iter().map(|t| t.gained).max()) else { return Vec::new() };
        if worst == best { return Vec::new() }
        teams.iter().filter(|t| t.gained == worst).map(|t| t.id).collect()
    }

    pub fn team_sips(&self) -> u32 {
        self.rules.rest_sips.max(1)
    }

    pub(super) fn end_category(&mut self) {
        self.phase = Phase::Rangliste;
        let losers = self.team_losers();
        let ids: Vec<u32> = self.players.iter().filter(|p| p.team.is_some_and(|t| losers.contains(&t))).map(|p| p.id).collect();
        for id in ids {
            self.fill(id, self.team_sips());
        }
    }
}
