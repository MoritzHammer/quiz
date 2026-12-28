//! Regeln des Spiels, ohne Netz und Datenbank. Zeiten sind Millisekunden seit 1970 und kommen immer von außen.
//!
//! Ablauf: Lobby, Erklärung, vielleicht Teams, Schreiben (jeder denkt sich Fragen und Strafen aus), dann je Kategorie ihre Fragen. Nach jeder Frage
//! kommt das Ergebnis und einer nach dem anderen seine Strafe, nach jeder Kategorie die Rangliste. Nach der letzten Frage
//! gibt es erst die Preise, dann die Siegerehrung.

mod abstimmung;
mod frage;
mod gemeinsam;
mod kategorien;
mod name;
mod pause;
mod preise;
mod schreiben;
mod standardfrage;
mod strafe;
mod wette;
mod zuschauer;
mod zwischenspiel;

pub use pause::Pause;
pub use wette::STAKES;
pub use zuschauer::{Proof, Reaction};
pub use zwischenspiel::{Duelist, Event, HouseRule};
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
/// Punkte für alle, die eine Abstimmung gewinnen. Dafür trinken sie auch.
pub const ELECTED: u32 = 500;
/// Größte Zahl bei Schätzfragen, auch als Antwort.
const MAX_NUMBER: i64 = 1_000_000_000_000;
/// Nach so vielen Kategorien erinnert das Spiel an ein Glas Wasser.
const WATER_EVERY: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Lobby,
    /// Der große Bildschirm erklärt die Regeln.
    Erklaerung,
    /// Wer mit wem in einem Team ist, nur wenn mit Teams gespielt wird.
    Teams,
    Schreiben,
    /// Zwei Ausgeloste trinken bis zur nächsten Kategorie zusammen.
    Partner,
    Kategorie,
    /// Punkte setzen, bevor man die Frage kennt.
    Wette,
    Frage,
    /// Nur die Lösung. Wen es trifft, kommt danach.
    Ergebnis,
    /// Wer der Reihe nach dran ist. Bei nur einem geht es gleich zur Strafe.
    Auslosung,
    Strafe,
    /// Die übrigen Falschtipper trinken, alle zusammen.
    Prost,
    /// Zwei Ausgeloste tippen gegeneinander: Ansage, Tippen, Ergebnis.
    Duell,
    Tippen,
    Duellende,
    /// Etwas Zufälliges für alle.
    Ereignis,
    Rangliste,
    /// Die Beweisfotos des Abends.
    Diashow,
    Preise,
    Ende,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Penalty {
    Wahrheit,
    Pflicht,
    Trinken,
    /// Kleine Aufgabe statt Trinken, für alle ohne Alkohol. Man wählt sie nicht, sie steckt in `Trinken`.
    Ersatz,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rules {
    /// So viele Kategorien werden gespielt, die ersten der Liste. Siehe `choose_categories`.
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
}

impl Default for Rules {
    fn default() -> Self {
        Self { rounds: 10, per_player: 2, questions: 0, losers: 2, sips: 2, rest_sips: 1, seconds: 15, vote: true, joker: true, finale: true, prizes: true, midnight: true, early: false, estimates: true, polls: true, surprises: 5, duels: true, events: true, partners: true, bets: 1, reactions: true, teams: 0, proofs: false }
    }
}

impl Rules {
    fn check(self, categories: usize) -> AppResult<Self> {
        let ok = (1..=categories).contains(&self.rounds) && (1..=5).contains(&self.per_player) && self.questions <= 200 && self.losers <= MAX_PLAYERS && (1..=5).contains(&self.sips) && self.rest_sips <= 5 && (5..=120).contains(&self.seconds) && self.surprises <= 50 && self.bets <= 2 && matches!(self.teams, 0 | 2..=4);
        if ok { Ok(self) } else { Err(AppError::bad("Diese Regeln gehen nicht.")) }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Category {
    pub title: String,
    pub hint: String,
    /// Feste Frage, leer für keine. Fehlt sie, stammt das Spiel aus einer älteren Version.
    #[serde(default)]
    pub question: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Question {
    pub category: usize,
    pub author: u32,
    pub author_name: String,
    pub title: String,
    pub options: Vec<String>,
    pub correct: usize,
    /// Foto zur Frage, Schlüssel aus `Images`.
    #[serde(default)]
    pub image: Option<String>,
    /// Schätzfrage: Dann gibt es keine Antworten zur Auswahl, sondern diese Zahl.
    #[serde(default)]
    pub number: Option<Number>,
    /// Abstimmung über die Runde, ohne Richtig und Falsch.
    #[serde(default)]
    pub poll: bool,
    /// Wen die Abstimmung getroffen hat, für den Rückblick.
    #[serde(default)]
    pub elected: Vec<String>,
    /// So viele konnten antworten, und so viele davon lagen falsch.
    #[serde(default)]
    pub asked: u32,
    #[serde(default)]
    pub wrong: u32,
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
    #[serde(default)]
    pub image: Option<String>,
    #[serde(default)]
    pub number: Option<Number>,
    #[serde(default)]
    pub poll: bool,
}

/// Lösung einer Schätzfrage, zum Beispiel 42 und „Kilometer“.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Number {
    pub value: i64,
    #[serde(default)]
    pub unit: String,
}

/// Wahrheit oder Pflicht, von einem Mitspieler (`by`) oder aus dem Vorrat.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Dare {
    pub kind: Penalty,
    pub text: String,
    pub by: Option<u32>,
    pub used: u32,
}

/// Bei `Trinken` ist `text` leer, außer für alle ohne Alkohol: Dann steht dort ihre kleine Aufgabe.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Choice {
    pub kind: Penalty,
    pub text: String,
}

/// `value` ist die Nummer der Antwort, bei einer Schätzfrage die geschätzte Zahl, bei einer Abstimmung die gewählte Person.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Answer {
    pub value: i64,
    pub at: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Player {
    pub id: u32,
    pub token: String,
    pub name: String,
    pub alcohol: bool,
    pub avatar: u8,
    /// Eigenes Foto, Schlüssel aus `Images`. Geht vor dem Avatar.
    pub image: Option<String>,
    /// Hochgeladene Fotos für Fragen. Nur diese darf der Spieler verwenden.
    pub uploads: Vec<String>,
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
    /// Kleine Aufgabe nach dieser Frage, statt `sips_now`.
    pub task_now: String,
    /// Trinkt nur, weil der Trinkpartner trinkt.
    pub joined: bool,
    /// Wie oft schon als Trinkpartner ausgelost.
    pub paired: u32,
    pub team: Option<u8>,
    /// Punkte zu Beginn der Kategorie.
    pub before: u32,
    /// Einsatz auf die laufende Frage, ob er gewonnen hat und die Bilanz des Abends.
    pub bet: Option<u32>,
    pub bet_won: bool,
    pub bet_sum: i64,
    pub joker_used: bool,
    /// Für die Preise: schnellste richtige Antwort, längste Serie, durchgezogene Strafen.
    pub best_ms: Option<i64>,
    pub best_streak: u32,
    pub brave: u32,
    /// Offene Verbindungen, gilt nur im laufenden Programm.
    #[serde(skip)]
    pub online: u32,
    #[serde(skip)]
    pub reacted_at: i64,
}

impl Player {
    fn empty_glass(&mut self) {
        self.sips_now = 0;
        self.joined = false;
        self.task_now.clear();
    }

    pub fn is_ready(&self) -> bool {
        self.tasks.iter().all(|t| t.question.is_some()) && !self.truth.is_empty() && !self.dare.is_empty()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Game {
    pub code: String,
    #[serde(default = "name::before_names")]
    pub name: String,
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
    /// Urteile der anderen über die laufende Strafe: wer, und ob geschafft.
    #[serde(default)]
    pub votes: Vec<(u32, bool)>,
    /// Die Gruppe hat „nicht geschafft“ gesagt, deshalb wird getrunken.
    #[serde(default)]
    pub failed: bool,
    /// Wer die laufende Strafe mit dem Joker weitergegeben hat.
    #[serde(default)]
    pub passed_by: Option<u32>,
    #[serde(default)]
    pub paused: Option<Pause>,
    /// Der Moment, auf den der Countdown läuft. `None`, wenn er vorbei ist oder es keinen gibt.
    #[serde(default)]
    pub midnight: Option<i64>,
    #[serde(default)]
    pub duel: Vec<Duelist>,
    #[serde(default)]
    pub event: Option<Event>,
    /// Regel, die gerade für alle gilt.
    #[serde(default)]
    pub house_rule: Option<HouseRule>,
    /// Bei der laufenden Frage zählen alle Strafen doppelt.
    #[serde(default)]
    pub doubled: bool,
    /// Fragen seit der letzten Überraschung.
    #[serde(default)]
    calm: u32,
    /// Schlüssel der Rückblickseite, sobald das Spiel vorbei ist, und ob sie schon in der Datenbank steht.
    #[serde(default)]
    pub recap: Option<String>,
    #[serde(default)]
    pub recap_saved: bool,
    /// Die beiden Trinkpartner, leer ohne.
    #[serde(default)]
    pub pair: Vec<u32>,
    #[serde(default)]
    pub proofs: Vec<Proof>,
    /// Die letzten Emojis und wie viele es insgesamt waren. Gehen bei einem Neustart verloren, das merkt niemand.
    #[serde(skip)]
    pub reactions: Vec<Reaction>,
    #[serde(skip)]
    reacted: u32,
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
            name: String::new(), players: Vec::new(), victims: Vec::new(), choice: None, votes: Vec::new(), failed: false,
            passed_by: None, paused: None, midnight: None, duel: Vec::new(), event: None, house_rule: None, doubled: false, calm: 0, recap: None, recap_saved: false,
            pair: Vec::new(), proofs: Vec::new(), reactions: Vec::new(), reacted: 0, dares, next_id: 1,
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

    /// Alle Fotos dieses Spiels: Profilbilder, die zu Fragen und Beweisfotos.
    pub fn images(&self) -> impl Iterator<Item = &String> {
        self.players.iter().flat_map(|p| p.image.iter().chain(&p.uploads)).chain(self.questions.iter().filter_map(|q| q.image.as_ref())).chain(self.slides().map(|s| s.1))
    }

    pub fn victim(&self) -> Option<&Player> {
        self.victims.first().and_then(|id| self.player(*id))
    }

    pub fn player(&self, id: u32) -> Option<&Player> {
        self.players.iter().find(|p| p.id == id)
    }

    fn player_mut(&mut self, id: u32) -> Option<&mut Player> {
        self.players.iter_mut().find(|p| p.id == id)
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

    fn somebody_drinks(&self) -> bool {
        self.players.iter().any(|p| p.sips_now > 0 || !p.task_now.is_empty())
    }

    fn finish(&mut self) {
        self.phase = Phase::Ende;
        // Ohne Zufall vom System gibt es eben keinen Rückblick.
        self.recap = super::new_token().ok();
    }

    /// Zählt die laufende Frage doppelt?
    pub fn is_double(&self) -> bool {
        self.rules.finale && self.questions.len() > 1 && self.is_last()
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
        if self.rules.early {
            (0..self.players.len()).for_each(|i| self.assign(i));
            self.step += 1;
        }
        Ok(())
    }

    pub fn join(&mut self, token: String, name: &str, alcohol: bool, avatar: u8) -> AppResult<()> {
        let name = text(name, 16, "Dein Name")?;
        if self.phase == Phase::Ende {
            return Err(AppError::Conflict("Dieses Spiel ist schon vorbei.".into()));
        }
        if self.players.iter().any(|p| p.name.to_lowercase() == name.to_lowercase()) {
            return Err(AppError::Conflict("Diesen Namen gibt es schon. Warst du das, tippe oben auf „Ich bin schon dabei“. Sonst nimm einen anderen.".into()));
        }
        if self.players.len() >= MAX_PLAYERS {
            return Err(AppError::Conflict(format!("Das Spiel ist voll, mehr als {MAX_PLAYERS} gehen nicht.")));
        }
        self.players.push(Player { id: self.next_id, token, name, alcohol, avatar: avatar % AVATARS, team: self.smallest_team(), ..Player::default() });
        self.next_id += 1;
        // Wer in der Überlegungsphase dazukommt, schreibt noch mit. Danach spielt man nur.
        if self.is_writing() {
            self.assign(self.players.len() - 1);
        }
        Ok(())
    }

    /// Wiedereinstieg: Der Platz gehört ab jetzt dem neuen Schlüssel, Name und Punkte bleiben. Ist noch ein anderes
    /// Gerät verbunden, fliegt es raus. Das geht nur mit `replace`, also nachdem die Seite davor gewarnt hat.
    pub fn take_seat(&mut self, id: u32, token: String, replace: bool) -> AppResult<()> {
        let player = self.player_mut(id).ok_or(AppError::NotFound)?;
        if player.online > 0 && !replace {
            return Err(AppError::Conflict(format!("{} ist gerade an einem anderen Gerät verbunden. Tippe noch einmal auf den Namen.", player.name)));
        }
        player.token = token;
        player.online = 0;
        Ok(())
    }

    /// Trennt das bisherige Handy, damit ein anderes den Platz übernehmen kann. `token` ist ein neuer, den niemand kennt.
    pub fn release(&mut self, id: u32, token: String) -> AppResult<()> {
        let player = self.player_mut(id).ok_or(AppError::NotFound)?;
        player.token = token;
        player.online = 0;
        Ok(())
    }

    pub fn kick(&mut self, id: u32, now: i64) -> AppResult<()> {
        let before = self.players.len();
        self.players.retain(|p| p.id != id);
        if self.players.len() == before {
            return Err(AppError::NotFound);
        }
        if matches!(self.phase, Phase::Duell | Phase::Tippen | Phase::Duellende) && self.duel.iter().any(|d| d.id == id) {
            self.step += 1;
            self.proceed(self.paused.as_ref().map_or(now, |p| p.at));
        }
        if self.pair.contains(&id) {
            self.pair.clear();
            if self.phase == Phase::Partner {
                self.phase = Phase::Kategorie;
                self.step += 1;
            }
        }
        let current = self.victims.first() == Some(&id);
        self.victims.retain(|v| *v != id);
        self.votes.retain(|v| v.0 != id);
        if self.phase == Phase::Strafe && current {
            self.clear_penalty();
            self.step += 1;
            if self.victims.is_empty() {
                // Mitten in der Pause geöffnet, verschiebt sich die Frage mit dem Rest.
                self.after_penalties(self.paused.as_ref().map_or(now, |p| p.at));
            }
        }
        Ok(())
    }

    /// Weiter zum nächsten Schritt. Kommt der Druck zu spät oder doppelt, passiert nichts, statt etwas zu überspringen.
    pub fn next(&mut self, step: u32, now: i64) -> AppResult<()> {
        if self.step != step {
            return Ok(());
        }
        self.running()?;
        match self.phase {
            Phase::Lobby => {
                if self.players.len() < 2 {
                    return Err(AppError::Conflict("Es braucht mindestens zwei Mitspieler.".into()));
                }
                self.phase = Phase::Erklaerung;
            }
            Phase::Erklaerung if self.rules.teams > 0 => {
                self.draw_teams();
                self.phase = Phase::Teams;
            }
            Phase::Erklaerung | Phase::Teams => {
                (0..self.players.len()).for_each(|i| self.assign(i));
                self.phase = Phase::Schreiben;
            }
            Phase::Schreiben => self.collect()?,
            Phase::Partner => self.phase = Phase::Kategorie,
            Phase::Kategorie => self.begin_question(now),
            Phase::Wette | Phase::Frage | Phase::Tippen => { self.close(now); return Ok(()); }
            Phase::Duell => self.start_duel(now),
            Phase::Duellende | Phase::Ereignis => self.proceed(now),
            Phase::Ergebnis if self.victims.len() > 1 => self.phase = Phase::Auslosung,
            Phase::Prost => self.go_on(now),
            Phase::Ergebnis | Phase::Auslosung if self.victims.is_empty() => self.after_penalties(now),
            Phase::Ergebnis | Phase::Auslosung => self.phase = Phase::Strafe,
            Phase::Strafe => self.punish(now),
            Phase::Rangliste => {
                self.index += 1;
                self.start_category();
            }
            Phase::Diashow => self.award(),
            Phase::Preise => self.finish(),
            Phase::Ende => return Ok(()),
        }
        self.step += 1;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
