//! Ein gesicherter Stand geht weiter, als wäre dazwischen nur Pause gewesen.

use super::{Game, Phase};

impl Game {
    /// Geschriebene Fragen, vor dem Start aus den Aufgaben, danach aus dem Spiel.
    pub fn question_count(&self) -> usize {
        if self.questions.is_empty() { (0..self.categories.len()).map(|i| self.written(i)).sum() } else { self.questions.len() }
    }

    /// Macht aus einer Sicherung von `at` das laufende Spiel. `before` ist der Stand, den es mit demselben Code ersetzt.
    pub fn come_back(&mut self, before: Option<&Game>, at: i64) {
        // Läuft gerade etwas, geht es in der Pause los. Die Restzeit ist die vom Moment der Sicherung.
        if !matches!(self.phase, Phase::Lobby | Phase::Schreiben | Phase::Ende) {
            self.pause(false, at);
        }
        let Some(before) = before else { return };
        // Jedes Gerät zeichnet nur bei neuer Schrittzahl neu, und ein alter Knopfdruck darf nicht mehr wirken.
        let step = self.step.max(before.step) + 1;
        for proof in self.proofs.iter_mut().filter(|p| p.step == self.step) {
            proof.step = step;
        }
        self.step = step;
        self.remote.screens = before.remote.screens;
        // Die PIN von jetzt gilt weiter, auch wenn sie erst nach der Sicherung kam oder ging.
        self.aushang.clone_from(&before.aushang);
        self.remote.pressed = before.remote.pressed;
        for p in &mut self.players {
            p.online = before.by_token(&p.token).map_or(0, |b| b.online);
        }
    }
}
