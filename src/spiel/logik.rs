//! Regeln des Spiels, ohne Netz und Datenbank. Zeiten sind Millisekunden seit 1970 und kommen immer von außen.
//!
//! Ablauf: Lobby, Erklärung, Schreiben (jeder denkt sich Fragen und Strafen aus), dann je Kategorie ihre Fragen. Nach jeder Frage
//! kommt das Ergebnis und einer nach dem anderen seine Strafe, nach jeder Kategorie die Rangliste.

use bauhaus_kit::{AppError, AppResult};
use serde::{Deserialize, Serialize};

pub const MAX_PLAYERS: usize = 20;
/// So viele fertige Avatare gibt es, gezeichnet in `web/mit/avatar.js`.
pub const AVATARS: u8 = 12;
/// So lange steht die Frage da, bevor man antworten kann.
const READING_MS: i64 = 3_000;
/// Punkte für alle, die Wahrheit oder Pflicht machen, statt zu trinken.
pub const COURAGE: u32 = 200;
/// Punkte für eine gute Frage: Mindestens einer wusste es, mindestens einer nicht.
pub const AUTHOR: u32 = 500;
/// Nach so vielen Kategorien erinnert das Spiel an ein Glas Wasser.
const WATER_EVERY: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Lobby,
    /// Der große Bildschirm erklärt die Regeln.
    Erklaerung,
    Schreiben,
    Kategorie,
    Frage,
    Ergebnis,
    Strafe,
    Rangliste,
    Ende,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Penalty {
    Wahrheit,
    Pflicht,
    Trinken,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rules {
    /// So viele Kategorien werden gespielt.
    pub rounds: usize,
    /// So viele Fragen denkt sich jeder aus, jede in einer anderen Kategorie.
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
}

impl Default for Rules {
    fn default() -> Self {
        Self { rounds: 10, per_player: 2, questions: 0, losers: 2, sips: 2, rest_sips: 1, seconds: 15 }
    }
}

impl Rules {
    fn check(self, categories: usize) -> AppResult<Self> {
        let ok = (1..=categories).contains(&self.rounds) && (1..=5).contains(&self.per_player) && self.questions <= 200 && self.losers <= MAX_PLAYERS && (1..=5).contains(&self.sips) && self.rest_sips <= 5 && (5..=120).contains(&self.seconds);
        if ok { Ok(self) } else { Err(AppError::bad("Diese Regeln gehen nicht.")) }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Category {
    pub title: String,
    pub hint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Question {
    pub category: usize,
    pub author: u32,
    pub author_name: String,
    pub title: String,
    pub options: Vec<String>,
    pub correct: usize,
}

/// Ein Auftrag aus der Überlegungsphase: eine Frage zu dieser Kategorie.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub category: usize,
    pub question: Option<Draft>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Draft {
    pub title: String,
    pub options: Vec<String>,
    pub correct: usize,
}

/// Wahrheit oder Pflicht, von einem Mitspieler (`by`) oder aus dem Vorrat.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Dare {
    pub kind: Penalty,
    pub text: String,
    pub by: Option<u32>,
    pub used: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Choice {
    pub kind: Penalty,
    pub text: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Answer {
    pub value: usize,
    pub at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Player {
    pub id: u32,
    pub token: String,
    pub name: String,
    pub alcohol: bool,
    pub avatar: u8,
    /// Eigenes Foto, Schlüssel aus `Images`. Geht vor dem Avatar.
    pub image: Option<String>,
    pub score: u32,
    pub streak: u32,
    pub tasks: Vec<Task>,
    pub truth: String,
    pub dare: String,
    pub answer: Option<Answer>,
    pub right: bool,
    pub gained: u32,
    /// Wie oft es diesen Spieler schon getroffen hat.
    pub punished: u32,
    /// Alle Schlucke des Abends, und die sofort nach dieser Frage.
    pub sips: u32,
    pub sips_now: u32,
    /// Offene Verbindungen, gilt nur im laufenden Programm.
    #[serde(skip)]
    pub online: u32,
}

impl Player {
    pub fn is_ready(&self) -> bool {
        self.tasks.iter().all(|t| t.question.is_some()) && !self.truth.is_empty() && !self.dare.is_empty()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Game {
    pub code: String,
    pub user_id: i64,
    pub rules: Rules,
    pub phase: Phase,
    /// Zählt jeden Schritt. Ein Knopfdruck nennt den Schritt, den er meint, und wirkt nur dort.
    pub step: u32,
    pub categories: Vec<Category>,
    pub questions: Vec<Question>,
    pub index: usize,
    pub opens_at: i64,
    pub ends_at: i64,
    pub players: Vec<Player>,
    /// Wer noch bestraft wird, der Erste ist gerade dran.
    pub victims: Vec<u32>,
    pub choice: Option<Choice>,
    dares: Vec<Dare>,
    next_id: u32,
}

/// Zufällige Zahl von 0 bis unter `n`.
fn random(n: usize) -> usize {
    let mut bytes = [0u8; 8];
    // Ohne Zufall vom System bleibt das Spiel spielbar, nur weniger überraschend.
    if getrandom::fill(&mut bytes).is_err() {
        return 0;
    }
    (u64::from_le_bytes(bytes) % n.max(1) as u64) as usize
}

fn shuffle<T>(items: &mut [T]) {
    for i in (1..items.len()).rev() {
        items.swap(i, random(i + 1));
    }
}

fn text(raw: &str, max: usize, what: &str) -> AppResult<String> {
    let clean = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if clean.is_empty() || clean.chars().count() > max || clean.chars().any(char::is_control) {
        return Err(AppError::bad(format!("{what} braucht 1 bis {max} Zeichen.")));
    }
    Ok(clean)
}

impl Game {
    /// `dares` ist der Vorrat an Strafen, falls die der Mitspieler ausgehen.
    pub fn new(code: String, user_id: i64, mut categories: Vec<Category>, dares: Vec<(Penalty, String)>) -> Self {
        shuffle(&mut categories);
        let rules = Rules { rounds: categories.len().min(Rules::default().rounds), ..Rules::default() };
        let dares = dares.into_iter().map(|(kind, text)| Dare { kind, text, by: None, used: 0 }).collect();
        Self {
            code, user_id, rules, phase: Phase::Lobby, step: 0, categories, questions: Vec::new(), index: 0, opens_at: 0, ends_at: 0,
            players: Vec::new(), victims: Vec::new(), choice: None, dares, next_id: 1,
        }
    }

    pub fn question(&self) -> Option<&Question> {
        self.questions.get(self.index)
    }

    pub fn by_token(&self, token: &str) -> Option<&Player> {
        self.players.iter().find(|p| p.token == token)
    }

    pub fn by_token_mut(&mut self, token: &str) -> Option<&mut Player> {
        self.players.iter_mut().find(|p| p.token == token)
    }

    pub fn victim(&self) -> Option<&Player> {
        self.victims.first().and_then(|id| self.players.iter().find(|p| p.id == *id))
    }

    /// Platz in der Wertung ab 1. Gleiche Punkte sind derselbe Platz.
    pub fn rank(&self, player: &Player) -> usize {
        1 + self.players.iter().filter(|p| p.score > player.score).count()
    }

    /// Kategorien, zu denen es Fragen gibt, und die wievielte davon gerade läuft (ab 1).
    pub fn round(&self) -> (usize, usize) {
        let mut seen: Vec<usize> = self.questions.iter().map(|q| q.category).collect();
        seen.dedup();
        let now = self.question().map_or(0, |q| q.category);
        (seen.iter().position(|c| *c == now).map_or(0, |i| i + 1), seen.len())
    }

    pub fn is_last(&self) -> bool {
        self.index + 1 >= self.questions.len()
    }

    fn ends_category(&self) -> bool {
        self.is_last() || self.questions[self.index].category != self.questions[self.index + 1].category
    }

    pub fn water(&self) -> bool {
        self.phase == Phase::Rangliste && self.round().0.is_multiple_of(WATER_EVERY)
    }

    pub fn set_rules(&mut self, rules: Rules) -> AppResult<()> {
        if self.phase != Phase::Lobby {
            return Err(AppError::Conflict("Die Regeln stehen fest, das Spiel läuft schon.".into()));
        }
        self.rules = rules.check(self.categories.len())?;
        Ok(())
    }

    pub fn join(&mut self, token: String, name: &str, alcohol: bool, avatar: u8) -> AppResult<()> {
        let name = text(name, 16, "Dein Name")?;
        if self.phase == Phase::Ende {
            return Err(AppError::Conflict("Dieses Spiel ist schon vorbei.".into()));
        }
        if self.players.iter().any(|p| p.name.to_lowercase() == name.to_lowercase()) {
            return Err(AppError::Conflict("Diesen Namen gibt es schon. Nimm einen anderen.".into()));
        }
        if self.players.len() >= MAX_PLAYERS {
            return Err(AppError::Conflict(format!("Das Spiel ist voll, mehr als {MAX_PLAYERS} gehen nicht.")));
        }
        // Wer in der Überlegungsphase dazukommt, schreibt noch mit. Danach spielt man nur.
        let tasks = if self.phase == Phase::Schreiben { self.tasks() } else { Vec::new() };
        self.players.push(Player {
            id: self.next_id, token, name, alcohol, avatar: avatar % AVATARS, image: None, score: 0, streak: 0, tasks, truth: String::new(), dare: String::new(),
            answer: None, right: false, gained: 0, punished: 0, sips: 0, sips_now: 0, online: 0,
        });
        self.next_id += 1;
        Ok(())
    }

    pub fn kick(&mut self, id: u32, now: i64) -> AppResult<()> {
        let before = self.players.len();
        self.players.retain(|p| p.id != id);
        if self.players.len() == before {
            return Err(AppError::NotFound);
        }
        let current = self.victims.first() == Some(&id);
        self.victims.retain(|v| *v != id);
        if self.phase == Phase::Strafe && current {
            self.choice = None;
            self.step += 1;
            if self.victims.is_empty() {
                self.after_penalties(now);
            }
        }
        Ok(())
    }

    /// Verschiedene Kategorien für einen Spieler, zuerst die, zu denen es bisher am wenigsten Fragen gibt.
    fn tasks(&self) -> Vec<Task> {
        let load = |c: usize| self.players.iter().flat_map(|p| &p.tasks).filter(|t| t.category == c).count();
        let mut order: Vec<usize> = (0..self.rules.rounds).collect();
        shuffle(&mut order);
        order.sort_by_key(|c| load(*c));
        order.truncate(self.rules.per_player);
        order.into_iter().map(|category| Task { category, question: None }).collect()
    }

    fn writing(&mut self, token: &str) -> AppResult<&mut Player> {
        if self.phase != Phase::Schreiben {
            return Err(AppError::Conflict("Die Überlegungsphase ist vorbei.".into()));
        }
        self.by_token_mut(token).ok_or(AppError::NotFound)
    }

    pub fn write_question(&mut self, token: &str, slot: usize, draft: Draft) -> AppResult<()> {
        let player = self.writing(token)?;
        let task = player.tasks.get_mut(slot).ok_or(AppError::NotFound)?;
        let options = draft.options.iter().map(|o| text(o, 60, "Jede Antwort")).collect::<AppResult<Vec<_>>>()?;
        if options.len() != 4 || draft.correct >= 4 {
            return Err(AppError::bad("Es braucht vier Antworten, und eine davon ist richtig."));
        }
        let mut distinct: Vec<String> = options.iter().map(|o| o.to_lowercase()).collect();
        distinct.sort();
        distinct.dedup();
        if distinct.len() != 4 {
            return Err(AppError::bad("Zwei Antworten sind gleich."));
        }
        task.question = Some(Draft { title: text(&draft.title, 160, "Die Frage")?, options, correct: draft.correct });
        Ok(())
    }

    pub fn write_penalty(&mut self, token: &str, truth: &str, dare: &str) -> AppResult<()> {
        let player = self.writing(token)?;
        let (truth, dare) = (text(truth, 160, "Die Wahrheit")?, text(dare, 160, "Die Pflicht")?);
        player.truth = truth;
        player.dare = dare;
        Ok(())
    }

    /// Eine Antwort gilt einmal und nur für die Frage, die gerade offen ist. Die eigene Frage beantwortet man nicht.
    pub fn answer(&mut self, token: &str, step: u32, value: usize, now: i64) -> AppResult<()> {
        if self.phase != Phase::Frage || self.step != step || now >= self.ends_at {
            return Err(AppError::Conflict("Zu spät, die Zeit ist um.".into()));
        }
        if now < self.opens_at {
            return Err(AppError::Conflict("Noch nicht, erst lesen.".into()));
        }
        if value >= 4 {
            return Err(AppError::bad("Diese Antwort gibt es nicht."));
        }
        let author = self.questions[self.index].author;
        let player = self.by_token_mut(token).ok_or(AppError::NotFound)?;
        if player.id == author {
            return Err(AppError::Conflict("Das ist deine eigene Frage.".into()));
        }
        if player.answer.is_some() {
            return Err(AppError::Conflict("Du hast schon geantwortet.".into()));
        }
        player.answer = Some(Answer { value, at: now });
        Ok(())
    }

    /// Zeit abgelaufen, oder alle Verbundenen haben geantwortet. Wessen Handy schläft, der hält niemanden auf.
    pub fn is_due(&self, now: i64) -> bool {
        let Some(q) = self.question().filter(|_| self.phase == Phase::Frage) else { return false };
        now >= self.ends_at
            || (self.players.iter().any(|p| p.answer.is_some()) && self.players.iter().all(|p| p.id == q.author || p.online == 0 || p.answer.is_some()))
    }

    /// Weiter zum nächsten Schritt. Kommt der Druck zu spät oder doppelt, passiert nichts, statt etwas zu überspringen.
    pub fn next(&mut self, step: u32, now: i64) -> AppResult<()> {
        if self.step != step {
            return Ok(());
        }
        match self.phase {
            Phase::Lobby => {
                if self.players.len() < 2 {
                    return Err(AppError::Conflict("Es braucht mindestens zwei Mitspieler.".into()));
                }
                self.phase = Phase::Erklaerung;
            }
            Phase::Erklaerung => {
                for i in 0..self.players.len() {
                    self.players[i].tasks = self.tasks();
                }
                self.phase = Phase::Schreiben;
            }
            Phase::Schreiben => self.collect()?,
            Phase::Kategorie => self.open(now),
            Phase::Frage => { self.close(); return Ok(()); }
            Phase::Ergebnis if self.victims.is_empty() => self.after_penalties(now),
            Phase::Ergebnis => self.phase = Phase::Strafe,
            Phase::Strafe => self.punish(now),
            Phase::Rangliste if self.is_last() => self.phase = Phase::Ende,
            Phase::Rangliste => {
                self.index += 1;
                self.phase = Phase::Kategorie;
            }
            Phase::Ende => return Ok(()),
        }
        self.step += 1;
        Ok(())
    }

    /// Sammelt ein, was fertig ist, nach Kategorien geordnet und darin gemischt.
    fn collect(&mut self) -> AppResult<()> {
        let mut questions = Vec::new();
        for p in &self.players {
            let mut written: Vec<&Task> = p.tasks.iter().filter(|t| t.question.is_some()).collect();
            shuffle(&mut written);
            for (turn, t) in written.into_iter().enumerate() {
                let Some(d) = &t.question else { continue };
                // Die meisten schreiben die richtige Antwort zuerst hin.
                let mut order = [0, 1, 2, 3];
                shuffle(&mut order);
                questions.push((turn, Question {
                    category: t.category, author: p.id, author_name: p.name.clone(), title: d.title.clone(),
                    options: order.iter().map(|i| d.options[*i].clone()).collect(),
                    correct: order.iter().position(|i| *i == d.correct).unwrap_or(0),
                }));
            }
        }
        if questions.is_empty() {
            return Err(AppError::Conflict("Es gibt noch keine einzige Frage.".into()));
        }
        shuffle(&mut questions);
        // Wird nur ein Teil gespielt, kommt von jedem erst eine Frage dran, dann von jedem die zweite.
        questions.sort_by_key(|(turn, _)| *turn);
        if self.rules.questions > 0 {
            questions.truncate(self.rules.questions);
        }
        let mut questions: Vec<Question> = questions.into_iter().map(|(_, q)| q).collect();
        shuffle(&mut questions);
        questions.sort_by_key(|q| q.category);
        for p in &self.players {
            for (kind, text) in [(Penalty::Wahrheit, &p.truth), (Penalty::Pflicht, &p.dare)] {
                if !text.is_empty() {
                    self.dares.push(Dare { kind, text: text.clone(), by: Some(p.id), used: 0 });
                }
            }
        }
        self.questions = questions;
        self.index = 0;
        self.phase = Phase::Kategorie;
        Ok(())
    }

    fn open(&mut self, now: i64) {
        self.phase = Phase::Frage;
        self.opens_at = now + READING_MS;
        self.ends_at = self.opens_at + self.rules.seconds * 1000;
        self.victims.clear();
        self.choice = None;
        for p in &mut self.players {
            p.answer = None;
            p.right = false;
            p.gained = 0;
            p.sips_now = 0;
        }
    }

    /// Richtig: 500 bis 1000 Punkte je nach Tempo, dazu 100 je weiterer richtiger Antwort in Folge, höchstens 500.
    pub fn close(&mut self) {
        let (correct, author) = (self.questions[self.index].correct, self.questions[self.index].author);
        let (opens_at, limit) = (self.opens_at, (self.ends_at - self.opens_at).max(1) as f64);
        for p in self.players.iter_mut().filter(|p| p.id != author) {
            match p.answer.filter(|a| a.value == correct) {
                Some(a) => {
                    let left = 1.0 - (a.at - opens_at) as f64 / limit;
                    p.right = true;
                    p.gained = 500 + (500.0 * left.clamp(0.0, 1.0)).round() as u32 + 100 * p.streak.min(5);
                    p.streak += 1;
                }
                None => p.streak = 0,
            }
        }
        let right = self.players.iter().filter(|p| p.right).count();
        // Es trifft zuerst, wen es bisher am seltensten getroffen hat, dann entscheidet der Zufall.
        let mut wrong: Vec<(u32, u32)> = self.players.iter().filter(|p| !p.right && p.id != author).map(|p| (p.id, p.punished)).collect();
        shuffle(&mut wrong);
        wrong.sort_by_key(|w| w.1);
        if right > 0 && !wrong.is_empty() {
            if let Some(p) = self.players.iter_mut().find(|p| p.id == author) {
                p.gained = AUTHOR;
            }
        }
        let rest: Vec<u32> = wrong.split_off(self.rules.losers.min(wrong.len())).into_iter().map(|w| w.0).collect();
        self.victims = wrong.into_iter().map(|w| w.0).collect();
        for p in &mut self.players {
            p.score += p.gained;
            if self.victims.contains(&p.id) {
                p.punished += 1;
            }
            if rest.contains(&p.id) {
                p.sips_now = self.rules.rest_sips;
                p.sips += p.sips_now;
            }
        }
        self.phase = Phase::Ergebnis;
        self.step += 1;
    }

    /// Wer die Frage gewonnen hat: der Schnellste unter den Richtigen.
    pub fn winner(&self) -> Option<&Player> {
        self.players.iter().filter(|p| p.right).min_by_key(|p| p.answer.map(|a| a.at))
    }

    /// Wahrheit, Pflicht oder Trinken. Von Wahrheit und Pflicht kann man nur noch zum Trinken wechseln.
    pub fn choose(&mut self, step: u32, kind: Penalty) -> AppResult<()> {
        if self.phase != Phase::Strafe || self.step != step {
            return Err(AppError::Conflict("Diese Strafe ist schon vorbei.".into()));
        }
        if self.choice.as_ref().is_some_and(|c| kind != Penalty::Trinken || c.kind == Penalty::Trinken) {
            return Err(AppError::Conflict("Die Wahl steht schon fest.".into()));
        }
        let victim = self.victims.first().copied().unwrap_or_default();
        let text = match kind {
            Penalty::Trinken => String::new(),
            _ => self.draw(kind, victim),
        };
        self.choice = Some(Choice { kind, text });
        Ok(())
    }

    /// Zuerst das Selbstgeschriebene, dann der Vorrat, dann von vorn. Nie das Eigene, außer es gibt sonst nichts.
    fn draw(&mut self, kind: Penalty, victim: u32) -> String {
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

    /// Strafe erledigt, der Nächste ist dran. Ohne Wahl wird übersprungen.
    fn punish(&mut self, now: i64) {
        let (victim, choice, sips) = (self.victims.first().copied(), self.choice.take(), self.rules.sips);
        if let (Some(p), Some(choice)) = (self.players.iter_mut().find(|p| Some(p.id) == victim), choice) {
            if choice.kind == Penalty::Trinken { p.sips += sips } else { p.score += COURAGE }
        }
        if !self.victims.is_empty() {
            self.victims.remove(0);
        }
        if self.victims.is_empty() {
            self.after_penalties(now);
        }
    }

    /// Gleich die nächste Frage, oder am Ende der Kategorie die Rangliste.
    fn after_penalties(&mut self, now: i64) {
        if self.ends_category() {
            self.phase = Phase::Rangliste;
        } else {
            self.index += 1;
            self.open(now);
        }
    }

    /// Wer auf diese Antwort getippt hat.
    pub fn votes_for(&self, option: usize) -> Vec<u32> {
        self.players.iter().filter(|p| p.answer.is_some_and(|a| a.value == option)).map(|p| p.id).collect()
    }
}

#[cfg(test)]
mod tests;
