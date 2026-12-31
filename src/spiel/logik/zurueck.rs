//! Ein früherer Stand geht weiter: aus dem Archiv oder einen Schritt zurück und wieder vor.

use super::{Game, Pause, Penalty, Phase, Player};

/// So viel Zeit bleibt mindestens, wenn eine Frage noch einmal läuft.
const AGAIN_MS: i64 = 10_000;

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
        self.follow(before);
        // Die PIN von jetzt gilt weiter, auch wenn sie erst nach der Sicherung kam oder ging.
        self.aushang.clone_from(&before.aushang);
        for p in &mut self.players {
            p.online = before.by_token(&p.token).map_or(0, |b| b.online);
        }
    }

    /// Jedes Gerät zeichnet nur bei neuer Schrittzahl neu, und ein alter Knopfdruck darf nicht mehr wirken.
    fn follow(&mut self, before: &Game) {
        let step = self.step.max(before.step) + 1;
        for proof in self.proofs.iter_mut().filter(|p| p.step == self.step) {
            proof.step = step;
        }
        self.step = step;
        self.remote.screens = before.remote.screens;
        self.remote.pressed = before.remote.pressed;
        self.remote.pulled = before.remote.pulled;
        self.remote.sound = before.remote.sound;
    }

    /// Woran man erkennt, dass es weiterging: der Schritt, und ob bei einer Strafe schon gewählt ist.
    pub fn moment(&self) -> (u32, Option<Penalty>) {
        (self.step, self.choice.as_ref().map(|c| c.kind))
    }

    /// Hier läuft etwas von selbst ab, die Zeit oder das Warten auf den Letzten.
    fn runs_out(&self) -> bool {
        matches!(self.phase, Phase::Wette | Phase::Frage | Phase::Tippen | Phase::Schlagzeile)
    }

    /// Einen Schritt zurück: Der Stand von `at` löst `now` ab, mit Punkten, Strafen und Antworten von damals.
    /// Was von selbst abliefe, wartet in der Pause, sonst wäre es gleich wieder vorbei.
    pub fn step_back(&mut self, now: &Game, at: i64) {
        self.take_over(now);
        // Die Pause vom letzten „Zurück“ ist mit dem nächsten erledigt, eine von Hand und der Countdown nicht.
        self.paused = now.paused.filter(|p| p.until.is_some() || !(now.remote.landed && now.runs_out()));
        if self.runs_out() {
            let pause = now.paused.unwrap_or(Pause { at, until: None, trial: false });
            self.paused = Some(Pause { at: self.with_time(at), ..pause });
        }
    }

    /// Wieder vor: Der Stand, den man mit „Zurück“ verlassen hat, gilt genau so weiter.
    pub fn step_again(&mut self, before: &Game, at: i64, now: i64) {
        let at = self.with_time(self.paused.map_or(at, |p| p.at));
        self.paused = Some(Pause { at, until: None, trial: false });
        self.resume(now);
        self.take_over(before);
    }

    fn with_time(&self, at: i64) -> i64 {
        at.min((self.ends_at - AGAIN_MS).max(self.opens_at))
    }

    /// Was nichts mit dem Spielverlauf zu tun hat, bleibt, wie es jetzt ist: Namen, Fotos, Geräte, Aussehen, Countdown,
    /// Admin-Handy, wer inzwischen dazukam und alles Geschriebene.
    fn take_over(&mut self, now: &Game) {
        self.follow(now);
        self.next_id = self.next_id.max(now.next_id);
        let writing = now.questions.is_empty();
        for new in &now.players {
            if self.player(new.id).is_none() {
                // Punkte aus Fragen, die jetzt wieder offen sind, zählen noch nicht.
                self.players.push(Player { id: new.id, token: new.token.clone(), name: new.name.clone(), alcohol: new.alcohol, team: new.team, ..Player::default() });
            }
            if let Some(p) = self.player_mut(new.id).filter(|_| writing) {
                (p.tasks, p.truth, p.dare, p.headline) = (new.tasks.clone(), new.truth.clone(), new.dare.clone(), new.headline.clone());
            }
        }
        self.wear(now);
        if self.is_writing() {
            (0..self.players.len()).for_each(|i| self.assign(i));
        }
        // Fotos kommen oft erst an, wenn es schon weiterging.
        for proof in &mut self.proofs {
            if let Some(late) = now.proofs.iter().find(|p| p.name == proof.name && p.text == proof.text && p.images.len() > proof.images.len()) {
                proof.images.clone_from(&late.images);
            }
        }
        // Der Bildschirm zeigt nur Runden mit höherer Nummer. Nummern dürfen sich nicht wiederholen.
        if now.remote.deal.as_ref().map(|d| d.n) > self.remote.deal.as_ref().map(|d| d.n) {
            self.remote.deal.clone_from(&now.remote.deal);
        }
    }

    /// Alles, was man jederzeit ändern kann, ohne dass es am Verlauf etwas ändert.
    fn wear(&mut self, now: &Game) {
        self.name.clone_from(&now.name);
        self.color.clone_from(&now.color);
        self.logo.clone_from(&now.logo);
        self.wish.clone_from(&now.wish);
        self.midnight = now.midnight;
        self.rules.midnight = now.rules.midnight;
        self.aushang.clone_from(&now.aushang);
        self.remote.admin = now.remote.admin;
        for new in &now.players {
            let Some(p) = self.player_mut(new.id) else { continue };
            p.token.clone_from(&new.token);
            p.image.clone_from(&new.image);
            p.uploads.clone_from(&new.uploads);
            (p.avatar, p.online, p.reacted_at) = (new.avatar, new.online, new.reacted_at);
        }
    }

    /// Hat sich seit `before` etwas am Verlauf geändert, also mehr als Aussehen, Geräte und Uhr?
    pub fn differs(&self, before: &Game) -> bool {
        let mut old = before.clone();
        old.wear(self);
        (old.opens_at, old.ends_at, old.paused, old.remote.extra, old.recap_saved) = (self.opens_at, self.ends_at, self.paused, self.remote.extra, self.recap_saved);
        for new in &self.players {
            if let Some((a, b)) = old.player_mut(new.id).and_then(|p| p.answer.as_mut()).zip(new.answer) {
                a.at = b.at;
            }
        }
        serde_json::to_string(&old).ok() != serde_json::to_string(self).ok()
    }
}
