//! Abstimmung: „Wer von uns würde am ehesten …?“ Alle wählen jemanden aus der Runde, auch sich selbst, und auch wer die Frage geschrieben hat.

use super::{Game, ELECTED};

impl Game {
    /// Setzt bei der laufenden Frage aus, weil sie von ihm ist. Bei einer Abstimmung setzt niemand aus.
    pub fn sits_out(&self, id: u32) -> bool {
        self.question().is_some_and(|q| q.author == id && !q.poll)
    }

    /// Auf die eigene Frage wettet niemand, auch nicht auf eine Abstimmung: Sonst verlöre man Punkte an seiner eigenen Frage.
    pub fn wrote(&self, id: u32) -> bool {
        self.question().is_some_and(|q| q.author == id)
    }

    /// Wer die meisten Stimmen hat, und wie viele. Bei Gleichstand alle, ohne Stimmen niemand.
    pub fn elected(&self) -> (Vec<u32>, usize) {
        let votes = |id: u32| self.players.iter().filter(|p| p.answer.is_some_and(|a| a.value == i64::from(id))).count();
        let most = self.players.iter().map(|p| votes(p.id)).max().unwrap_or(0);
        let who = self.players.iter().filter(|p| most > 0 && votes(p.id) == most).map(|p| p.id).collect();
        (who, most)
    }

    /// Eine Wette gewinnt, wer für eine der gewählten Personen gestimmt hat.
    pub(super) fn close_poll(&mut self) {
        let (elected, _) = self.elected();
        let points = if self.is_double() { 2 * ELECTED } else { ELECTED };
        let mut majority = Vec::new();
        let mut names = Vec::new();
        for p in &mut self.players {
            if p.answer.is_some_and(|a| elected.iter().any(|id| i64::from(*id) == a.value)) {
                majority.push(p.id);
            }
            if elected.contains(&p.id) {
                p.gained = points;
                p.score += points;
                names.push(p.name.clone());
            }
        }
        let index = self.index;
        self.questions[index].elected = names;
        self.settle(|id| majority.contains(&id));
        for id in elected {
            self.pour(id, self.sips());
        }
    }
}
