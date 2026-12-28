//! Schlagzeilen: Jeder lädt ein Foto zu einer reißerischen Überschrift hoch. Die Fotos kommen einzeln zwischen den Fragen,
//! gleichmäßig über den Abend verteilt, und alle anderen geben Daumen hoch oder runter.

use bauhaus_kit::{AppError, AppResult};
use serde::{Deserialize, Serialize};

use super::{shuffle, text, Game, Phase, Player};

/// So viele Punkte bringt oder kostet das Urteil. Unter null geht es nie.
const POINTS: u32 = 500;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Headline {
    /// Aus den Karten. `{Name}` wird erst beim Anzeigen ersetzt.
    pub title: String,
    /// Was die Person selbst dazu schreibt, freiwillig.
    pub text: String,
    pub image: Option<String>,
    /// Schon gezeigt, mit den Daumen und den Punkten dafür.
    pub played: bool,
    pub up: u32,
    pub down: u32,
    pub points: i64,
}

impl Headline {
    pub fn headline(&self, name: &str) -> String {
        self.title.replace("{Name}", name)
    }
}

impl Game {
    /// Gibt einem Spieler seine Schlagzeile, möglichst eine, die sonst niemand hat.
    pub(super) fn give_headline(&mut self, i: usize) {
        if !self.rules.headlines {
            return;
        }
        if self.players[i].headline.is_none() {
            self.players[i].headline = self.pick_headline("").map(|title| Headline { title, ..Headline::default() });
        }
    }

    fn pick_headline(&self, current: &str) -> Option<String> {
        let mut pool: Vec<&String> = self.headlines.iter().filter(|h| *h != current).collect();
        shuffle(&mut pool);
        let taken = |title: &str| self.players.iter().filter(|p| p.headline.as_ref().is_some_and(|h| h.title == title)).count();
        pool.into_iter().min_by_key(|h| taken(h)).cloned()
    }

    /// Solange noch geschrieben wird, bekommen alle eine Schlagzeile, auch wer schon fertig war. Sagt, ob sich etwas geändert hat.
    pub fn hand_out_headlines(&mut self, pool: Vec<String>) -> bool {
        self.headlines = pool;
        let missing = self.is_writing() && self.rules.headlines && self.players.iter().any(|p| p.headline.is_none());
        if missing {
            (0..self.players.len()).for_each(|i| self.give_headline(i));
        }
        missing
    }

    /// Lieber eine andere Schlagzeile. Ein schon hochgeladenes Foto bleibt.
    pub fn redraw_headline(&mut self, token: &str) -> AppResult<String> {
        let current = self.writing(token)?.headline.as_ref().map(|h| h.title.clone()).ok_or(AppError::NotFound)?;
        let title = self.pick_headline(&current).ok_or_else(|| AppError::Conflict("Es gibt gerade keine andere Schlagzeile.".into()))?;
        let player = self.writing(token)?;
        let headline = player.headline.get_or_insert_default();
        headline.title = title;
        Ok(headline.headline(&player.name))
    }

    pub fn write_headline(&mut self, token: &str, image: String, caption: &str) -> AppResult<()> {
        let player = self.writing(token)?;
        if !player.uploads.contains(&image) {
            return Err(AppError::bad("Dieses Foto ist nicht angekommen. Nimm es noch einmal."));
        }
        let caption = if caption.trim().is_empty() { String::new() } else { text(caption, 120, "Dein Text")? };
        let headline = player.headline.as_mut().ok_or(AppError::NotFound)?;
        headline.image = Some(image);
        headline.text = caption;
        Ok(())
    }

    /// Zeigt das nächste Foto, wenn nach dieser Frage eines dran ist. Nach der letzten Frage kommen alle, die noch fehlen.
    pub(super) fn show_headline(&mut self) -> bool {
        self.spotlight = None;
        let all = || self.players.iter().filter_map(|p| p.headline.as_ref().filter(|h| h.image.is_some()).map(|h| (p.id, h.played)));
        let (total, shown) = (all().count(), all().filter(|h| h.1).count());
        let gaps = self.questions.len().saturating_sub(1).max(1);
        let wanted = total * (self.index + 1).min(gaps) / gaps;
        if !self.rules.headlines || shown >= wanted {
            return false;
        }
        let mut open: Vec<u32> = all().filter(|h| !h.1).map(|h| h.0).collect();
        shuffle(&mut open);
        self.doubled = false;
        self.clear_glasses();
        self.clear_penalty();
        self.spotlight = open.first().copied();
        self.phase = Phase::Schlagzeile;
        true
    }

    /// Wessen Foto gerade zu sehen ist, und seine Schlagzeile.
    pub fn on_stage(&self) -> Option<(&Player, &Headline)> {
        let p = self.player(self.spotlight?).filter(|_| matches!(self.phase, Phase::Schlagzeile | Phase::Daumen))?;
        p.headline.as_ref().map(|h| (p, h))
    }

    /// Daumen hoch oder runter. Bis alle abgestimmt haben, darf man seine Meinung ändern.
    pub(super) fn thumb(&mut self, token: &str, step: u32, up: bool) -> AppResult<()> {
        self.running()?;
        let id = self.by_token(token).ok_or(AppError::NotFound)?.id;
        if self.step != step {
            return Err(AppError::Conflict("Dieses Foto ist schon durch.".into()));
        }
        if self.spotlight == Some(id) {
            return Err(AppError::Conflict("Über dein eigenes Foto entscheiden die anderen.".into()));
        }
        self.votes.retain(|v| v.0 != id);
        self.votes.push((id, up));
        Ok(())
    }

    /// Haben alle Verbundenen abgestimmt? Schlafende Handys halten niemanden auf.
    pub(super) fn is_judged(&self) -> bool {
        self.phase == Phase::Schlagzeile
            && self.paused.is_none()
            && !self.votes.is_empty()
            && self.players.iter().all(|p| p.online == 0 || self.spotlight == Some(p.id) || self.votes.iter().any(|v| v.0 == p.id))
    }

    /// Mehr hoch als runter bringt Punkte. Sonst wird getrunken, auch bei Gleichstand, und bei mehr Daumen runter kostet es Punkte.
    pub(super) fn close_headline(&mut self) {
        self.phase = Phase::Daumen;
        let up = self.votes.iter().filter(|v| v.1).count() as u32;
        let down = self.votes.len() as u32 - up;
        let Some(id) = self.spotlight else { return };
        let Some(p) = self.player_mut(id) else { return };
        let points = match up.cmp(&down) {
            std::cmp::Ordering::Greater => i64::from(POINTS),
            std::cmp::Ordering::Less => -i64::from(POINTS.min(p.score)),
            std::cmp::Ordering::Equal => 0,
        };
        p.score = p.score.saturating_add_signed(points as i32);
        if let Some(h) = &mut p.headline {
            (h.played, h.up, h.down, h.points) = (true, up, down, points);
        }
        // Hat niemand abgestimmt, war das Foto nicht langweilig, sondern die Runde.
        if down >= up && down > 0 {
            self.pour(id, self.sips());
        }
    }
}
