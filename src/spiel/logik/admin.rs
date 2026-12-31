//! Das Admin-Handy: Ein Mitspieler steuert das Spiel von seinem Platz aus, wie mit einer Fernbedienung.

use bauhaus_kit::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::{Game, Penalty, Phase, Player};

const EXTRA_MS: i64 = 10_000;
/// So lange steht auf dem Handy, dass man trinken muss.
const DEAL_MS: i64 = 30_000;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Remote {
    pub admin: Option<u32>,
    /// Zugegebene Zeit, alles zusammen. Daran erkennen die Seiten, dass dieselbe Frage nur länger läuft.
    pub extra: i64,
    /// Wen das Admin-Handy zuletzt trinken ließ, und in der wievielten Kategorie.
    pub deal: Option<Deal>,
    pub dealt: Option<usize>,
    /// Wie oft es geblättert hat und wie viele große Bildschirme offen sind. Gilt nur im laufenden Programm.
    #[serde(skip)]
    pub pressed: u32,
    #[serde(skip)]
    pub screens: u32,
    /// Dasselbe fürs Zurückblättern, und wie oft es den Ton am Bildschirm umgeschaltet hat.
    #[serde(skip)]
    pub pulled: u32,
    #[serde(skip)]
    pub sound: u32,
    /// Ob es einen Schritt zurück gibt, und ob man gerade so hergekommen ist. Setzt `verlauf.rs`.
    #[serde(skip)]
    pub back: bool,
    #[serde(skip)]
    pub landed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Deal {
    /// Laufende Nummer. Der Bildschirm zeigt nur, was er noch nicht hatte.
    pub n: u32,
    pub by: String,
    pub until: i64,
    pub glasses: Vec<Glass>,
}

/// Schlucke, oder ohne Alkohol eine kleine Aufgabe.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Glass {
    pub id: u32,
    pub sips: u32,
    pub task: String,
}

impl Deal {
    pub fn for_player(&self, id: u32) -> Option<Value> {
        let glass = self.glasses.iter().find(|g| g.id == id)?;
        Some(json!({ "n": self.n, "by": self.by, "until": self.until, "sips": glass.sips, "task": glass.task }))
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(tag = "tun", rename_all = "lowercase")]
pub enum Command {
    /// Wie der Knopf am großen Bildschirm. `paused` sagt, ob dort „Weiterspielen“ stand.
    Weiter { paused: bool },
    Pause,
    Zeit,
    Ueberspringen,
    Trinken { to: u32 },
    Abgeben { to: u32 },
    /// Am großen Bildschirm.
    Ton,
}

impl Game {
    /// Höchstens einer. `None` nimmt es wieder weg.
    pub fn set_admin(&mut self, id: Option<u32>) -> AppResult<()> {
        if id.is_some_and(|id| self.player(id).is_none()) {
            return Err(AppError::NotFound);
        }
        self.remote.admin = id;
        Ok(())
    }

    pub fn is_admin(&self, player: &Player) -> bool {
        self.remote.admin == Some(player.id)
    }

    pub fn check_admin(&self, token: &str) -> AppResult<&Player> {
        self.by_token(token).filter(|p| self.is_admin(p)).ok_or_else(|| AppError::Conflict("Dein Handy ist nicht mehr das Admin-Handy.".into()))
    }

    /// Kommt ein Druck zu spät oder doppelt, passiert nichts, wie bei `next`.
    pub fn command(&mut self, token: &str, step: u32, command: Command, now: i64) -> AppResult<()> {
        let me = self.check_admin(token)?;
        let (id, name) = (me.id, me.name.clone());
        if self.step != step {
            return Ok(());
        }
        match command {
            Command::Weiter { paused: true } => self.resume(now),
            Command::Weiter { .. } => return self.press(now),
            Command::Pause => self.pause(false, now),
            Command::Zeit => {
                self.running()?;
                if !matches!(self.phase, Phase::Frage | Phase::Wette) {
                    return Err(AppError::Conflict("Gerade läuft keine Zeit.".into()));
                }
                self.ends_at += EXTRA_MS;
                self.remote.extra += EXTRA_MS;
            }
            Command::Ueberspringen => return self.skip(now),
            Command::Trinken { to } => return self.deal(id, name, to, now),
            Command::Abgeben { to } => return self.set_admin(Some(to)),
            Command::Ton => self.remote.sound = self.remote.sound.wrapping_add(1),
        }
        Ok(())
    }

    /// Regeln, Teamstand, Beweisfotos und Preise blättert der große Bildschirm selbst durch, erst danach kommt der nächste Schritt.
    fn has_turns(&self) -> bool {
        matches!(self.phase, Phase::Erklaerung | Phase::Diashow | Phase::Preise) || (self.phase == Phase::Rangliste && self.rules.teams > 0)
    }

    /// Ist gerade kein Bildschirm offen, kann auch keiner blättern.
    pub fn turned_by_screen(&self) -> bool {
        self.paused.is_none() && self.has_turns() && self.remote.screens > 0
    }

    fn press(&mut self, now: i64) -> AppResult<()> {
        if self.turned_by_screen() {
            self.remote.pressed = self.remote.pressed.wrapping_add(1);
            return Ok(());
        }
        self.next(self.step, now)
    }

    /// Frage, Foto oder Strafe weglassen, ohne Punkte und ohne Trinken.
    fn skip(&mut self, now: i64) -> AppResult<()> {
        self.running()?;
        match self.phase {
            Phase::Frage | Phase::Wette => {
                let index = self.index;
                self.questions[index].skipped = true;
                for p in &mut self.players {
                    p.answer = None;
                    p.bet = None;
                }
                self.go_on(now);
            }
            Phase::Schlagzeile => {
                let shown = self.spotlight;
                if let Some(h) = self.players.iter_mut().find(|p| Some(p.id) == shown).and_then(|p| p.headline.as_mut()) {
                    h.played = true;
                }
                self.go_on(now);
            }
            Phase::Strafe => {
                // Auch das Beweisfoto davon soll niemand mehr sehen.
                let step = self.step;
                self.proofs.retain(|p| p.step != step);
                self.clear_penalty();
                if !self.victims.is_empty() {
                    let spared = self.victims.remove(0);
                    if let Some(p) = self.player_mut(spared) {
                        p.punished = p.punished.saturating_sub(1);
                    }
                }
                if self.victims.is_empty() {
                    self.after_penalties(now);
                }
            }
            _ => return Err(AppError::Conflict("Hier gibt es nichts zu überspringen.".into())),
        }
        self.step += 1;
        Ok(())
    }

    /// Einmal je Kategorie, und nicht, solange alle auf die Zeit achten.
    pub fn can_deal(&self) -> bool {
        let playing = !matches!(self.phase, Phase::Lobby | Phase::Erklaerung | Phase::Teams | Phase::Schreiben | Phase::Wette | Phase::Frage | Phase::Tippen | Phase::Ende);
        playing && self.paused.is_none() && self.remote.dealt != Some(self.round().0)
    }

    /// Jemanden trinken lassen, und seinen Trinkpartner mit.
    fn deal(&mut self, me: u32, by: String, to: u32, now: i64) -> AppResult<()> {
        if !self.can_deal() {
            return Err(AppError::Conflict("Das geht einmal je Kategorie, und nicht während einer Frage.".into()));
        }
        if to == me || self.player(to).is_none() {
            return Err(AppError::bad("An diese Person geht es nicht."));
        }
        let sips = self.rules.sips;
        let mut glasses = Vec::new();
        for id in [Some(to), self.mate(to)].into_iter().flatten() {
            if self.player(id).is_some_and(|p| self.drinks(p)) {
                if let Some(p) = self.player_mut(id) {
                    p.sips += sips;
                }
                glasses.push(Glass { id, sips, task: String::new() });
            } else {
                glasses.push(Glass { id, sips: 0, task: self.draw(Penalty::Ersatz, id) });
            }
        }
        let n = self.remote.deal.as_ref().map_or(0, |d| d.n) + 1;
        self.remote.deal = Some(Deal { n, by, until: now + DEAL_MS, glasses });
        self.remote.dealt = Some(self.round().0);
        Ok(())
    }

    /// Nach jeder Kategorie bekommt es der Nächste, dessen Handy verbunden ist.
    pub(super) fn move_admin(&mut self) {
        let Some(at) = self.players.iter().position(|p| self.is_admin(p)).filter(|_| self.rules.admin_moves) else { return };
        let next = self.players.iter().cycle().skip(at + 1).take(self.players.len() - 1).find(|p| p.online > 0).map(|p| p.id);
        self.remote.admin = next.or(self.remote.admin);
    }

    /// Der Spickzettel: die nächste Frage ohne Antworten und wer noch eine Strafe vor sich hat.
    pub fn cheat_sheet(&self) -> Value {
        let ahead = usize::from(!matches!(self.phase, Phase::Partner | Phase::Kategorie | Phase::Wette));
        let next = self.questions.get(self.index + ahead).filter(|_| self.phase != Phase::Ende);
        let waiting = self.victims.iter().skip(usize::from(self.phase == Phase::Strafe));
        json!({
            "next": next.map(|q| json!({ "category": self.categories[q.category].title, "title": q.title, "author": q.author_name, "estimate": q.number.is_some(), "poll": q.poll, "photo": q.image.is_some() })),
            "left": self.questions.len().saturating_sub(self.index + ahead),
            "started": !self.questions.is_empty(),
            "victims": waiting.filter_map(|id| self.player(*id)).map(|p| &p.name).collect::<Vec<_>>(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{lobby, playing, step, to_penalties, to_question};
    use super::*;

    fn tell(g: &mut Game, token: &str, command: Command) -> AppResult<()> {
        let step = g.step;
        g.command(token, step, command, 0)
    }
    const WEITER: Command = Command::Weiter { paused: false };

    #[test]
    fn admin_handy_schaltet_weiter() {
        let mut g = lobby(3);
        assert!(tell(&mut g, "t1", WEITER).is_err(), "noch hat es niemand");
        assert!(g.set_admin(Some(99)).is_err());
        g.set_admin(Some(1)).unwrap();
        assert!(tell(&mut g, "t2", WEITER).is_err(), "nur einer");
        tell(&mut g, "t1", WEITER).unwrap();
        assert_eq!(g.phase, Phase::Erklaerung);
        // Die Regeln blättert der Bildschirm, der Schritt bleibt.
        g.remote.screens = 1;
        tell(&mut g, "t1", WEITER).unwrap();
        assert_eq!((g.phase, g.remote.pressed), (Phase::Erklaerung, 1));
        g.command("t1", g.step - 1, WEITER, 0).unwrap();
        assert_eq!(g.remote.pressed, 1, "zu spät gedrückt");
        // Ohne offenen Bildschirm geht es trotzdem weiter.
        g.remote.screens = 0;
        tell(&mut g, "t1", WEITER).unwrap();
        assert_eq!(g.phase, Phase::Schreiben);
        tell(&mut g, "t1", Command::Pause).unwrap();
        assert!(tell(&mut g, "t1", WEITER).is_err());
        tell(&mut g, "t1", Command::Weiter { paused: true }).unwrap();
        assert!(g.paused.is_none());
        // Ein anderes Handy auf demselben Platz behält die Rolle, wer rausfliegt nicht.
        g.release(1, "neu".into()).unwrap();
        assert!(g.check_admin("neu").is_ok());
        tell(&mut g, "neu", Command::Abgeben { to: 2 }).unwrap();
        assert!(g.check_admin("neu").is_err() && g.check_admin("t2").is_ok());
        g.kick(2, 0).unwrap();
        assert_eq!(g.remote.admin, None);
    }

    #[test]
    fn mehr_zeit_und_ueberspringen() {
        let mut g = playing(4, 2);
        let author = g.question().unwrap().author;
        let admin = g.players.iter().find(|p| p.id != author).map(|p| (p.id, p.token.clone())).unwrap();
        g.set_admin(Some(admin.0)).unwrap();
        let ends = g.ends_at;
        tell(&mut g, &admin.1, Command::Zeit).unwrap();
        assert_eq!(g.ends_at, ends + EXTRA_MS);
        let (points, sips): (u32, u32) = g.players.iter().map(|p| (p.score, p.sips)).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
        let step_before = g.step;
        tell(&mut g, &admin.1, Command::Ueberspringen).unwrap();
        assert!(g.questions[0].skipped && g.step == step_before + 1 && g.phase != Phase::Ergebnis);
        assert_eq!(g.players.iter().map(|p| (p.score, p.sips)).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1)), (points, sips), "keine Punkte, kein Trinken");
        // Eine Strafe: Der Nächste ist dran.
        to_question(&mut g);
        g.close(0);
        to_penalties(&mut g, 0);
        g.victims = vec![admin.0, if admin.0 == 1 { 2 } else { 1 }];
        g.victims.reverse();
        let brave = g.players.iter().map(|p| p.brave).sum::<u32>();
        g.choose(g.step, Penalty::Wahrheit).unwrap();
        tell(&mut g, &admin.1, Command::Ueberspringen).unwrap();
        assert_eq!((g.victims.clone(), g.choice.is_none()), (vec![admin.0], true));
        assert_eq!(g.players.iter().map(|p| p.brave).sum::<u32>(), brave);
    }

    #[test]
    fn einmal_je_kategorie_trinken_lassen() {
        let mut g = playing(4, 2);
        g.set_admin(Some(1)).unwrap();
        let trinken = |to| Command::Trinken { to };
        assert!(tell(&mut g, "t1", trinken(2)).is_err(), "nicht während der Frage");
        g.close(0);
        assert!(tell(&mut g, "t1", trinken(1)).is_err(), "nicht sich selbst");
        g.pair = vec![2, 3];
        g.players[2].alcohol = false;
        let before = g.players[1].sips;
        tell(&mut g, "t1", trinken(2)).unwrap();
        assert_eq!(g.players[1].sips, before + g.rules.sips);
        let deal = g.remote.deal.clone().unwrap();
        assert_eq!(deal.glasses.iter().map(|x| (x.id, x.sips, x.task.is_empty())).collect::<Vec<_>>(), [(2, g.rules.sips, true), (3, 0, false)]);
        assert!(deal.for_player(4).is_none());
        tell(&mut g, "t1", Command::Abgeben { to: 4 }).unwrap();
        assert!(tell(&mut g, "t4", trinken(2)).is_err(), "auch der Nächste nicht in derselben Kategorie");
    }

    #[test]
    fn rolle_wandert_und_der_spickzettel_verraet_keine_loesung() {
        let mut g = playing(3, 2);
        g.rules.admin_moves = true;
        g.set_admin(Some(1)).unwrap();
        g.players[2].online = 1;
        let sheet = g.cheat_sheet();
        assert_eq!(sheet["next"]["title"], json!(g.questions[1].title));
        assert!(g.questions[1].options.iter().all(|o| !sheet["next"].as_object().unwrap().values().any(|v| v == o)));
        while g.phase != Phase::Rangliste { step(&mut g, 0); }
        step(&mut g, 0);
        assert_eq!(g.remote.admin, Some(3), "der Zweite ist nicht verbunden");
        g.players[2].online = 0;
        g.move_admin();
        assert_eq!(g.remote.admin, Some(3), "sonst niemand da");
    }
}
