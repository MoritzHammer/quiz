//! Laufende Spiele im Arbeitsspeicher. Ein Takt schließt Fragen und schreibt Geändertes in die Datenbank, damit ein
//! Neustart mitten in der Party nichts kostet.

pub mod archiv;
pub mod aushang;
pub mod freigabe;
pub mod gast;
pub mod host;
pub mod logik;
mod platz;
pub mod rueckblick;
pub mod saetze;
mod verlauf;

use std::{
    collections::{HashMap, HashSet},
    convert::Infallible,
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

use anyhow::Context;
use axum::{
    http::{HeaderName, HeaderValue},
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Response,
    },
};
use archiv::Snap;
use bauhaus_kit::{AppError, AppResult, Images, Kit};
use futures_util::stream;
use logik::Game;
use serde_json::Value;
use tokio::sync::watch;
use verlauf::Verlauf;

use crate::karten;

const TICK: Duration = Duration::from_millis(200);
/// So viele Quizze darf ein Nutzer gleichzeitig offen haben.
const MAX_GAMES: usize = 10;
/// Ein vergessenes Spiel verschwindet nach zwei Wochen. So lange vorher kann man auch schon Fragen schreiben.
const KEEP_MS: i64 = 14 * 24 * 60 * 60 * 1000;

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// Schlüssel eines Handys, nicht zu erraten.
fn new_token() -> AppResult<String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|e| anyhow::anyhow!("Zufall: {e}"))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// Vier Buchstaben ohne I und O, die sich am Fernseher mit 1 und 0 verwechseln lassen.
fn free_code(games: &HashMap<String, Entry>) -> AppResult<String> {
    const LETTERS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ";
    loop {
        let mut bytes = [0u8; 4];
        getrandom::fill(&mut bytes).map_err(|e| anyhow::anyhow!("Zufall: {e}"))?;
        let code: String = bytes.iter().map(|b| LETTERS[*b as usize % LETTERS.len()] as char).collect();
        if !games.contains_key(&code) { return Ok(code); }
    }
}

struct Entry {
    game: Game,
    changed: watch::Sender<()>,
    dirty: bool,
    touched: i64,
    /// Wann zuletzt von selbst gesichert wurde und welche Stände noch ins Archiv müssen.
    kept: i64,
    snaps: Vec<Snap>,
    verlauf: Verlauf,
}

impl Entry {
    fn new(game: Game, dirty: bool, touched: i64, kept: i64) -> Self {
        Self { game, changed: watch::Sender::new(()), dirty, touched, kept, snaps: Vec::new(), verlauf: Verlauf::default() }
    }
}

#[derive(Clone)]
pub struct Spiele {
    kit: Kit,
    images: Images,
    games: Arc<Mutex<HashMap<String, Entry>>>,
    /// Wird beim Beenden wahr. Sonst hielten offene Verbindungen den Container bis zum harten Abbruch fest.
    stop: Arc<watch::Sender<bool>>,
}

impl Spiele {
    pub async fn load(kit: Kit) -> anyhow::Result<Self> {
        let rows: Vec<(String, i64)> = sqlx::query_as("SELECT state, updated_at FROM games").fetch_all(&kit.db).await?;
        let images = Images::new(&kit.config, "bilder")?;
        karten::relax(&kit.db).await?;
        let mut games = HashMap::new();
        for (state, touched) in rows {
            // Lieber gar nicht starten als ohne das Spiel: Sonst löscht die Nacht seine Fotos, und ein neues Spiel überschreibt es.
            let mut game: Game = serde_json::from_str(&state).context("Diese Version kann ein gespeichertes Spiel nicht lesen. Es ist noch da: Nimm wieder die vorige Version.")?;
            // Kam die Schlagzeile erst mit einem Update dazu, bekommen sie auch alle, die schon fertig geschrieben haben.
            let dirty = game.hand_out_headlines(karten::headlines(&kit.db, game.user_id, &game.occasion, game.lang).await?);
            let dirty = game.relax(karten::relaxed()) || dirty;
            games.insert(game.code.clone(), Entry::new(game, dirty, touched, 0));
        }
        Ok(Self { kit, images, games: Arc::new(Mutex::new(games)), stop: Arc::new(watch::Sender::new(false)) })
    }

    /// Startet den Takt und beendet beim Herunterfahren alle offenen Verbindungen.
    pub fn spawn(&self) {
        let me = self.clone();
        tokio::spawn(async move {
            use tokio::signal::unix::{signal, SignalKind};
            match signal(SignalKind::terminate()) {
                Ok(mut term) => { tokio::select! { _ = term.recv() => {}, _ = tokio::signal::ctrl_c() => {} } }
                Err(_) => { let _ = tokio::signal::ctrl_c().await; }
            }
            me.stop.send_replace(true);
        });
        let me = self.clone();
        tokio::spawn(async move {
            let mut tick = tokio::time::interval(TICK);
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            loop {
                tick.tick().await;
                if let Err(err) = me.tick(now()).await {
                    tracing::error!(error = ?err, "saving games failed");
                }
            }
        });
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<String, Entry>> {
        self.games.lock().unwrap_or_else(|e| e.into_inner())
    }

    async fn tick(&self, now: i64) -> anyhow::Result<()> {
        let mut save = Vec::new();
        let mut old = Vec::new();
        let mut over = Vec::new();
        let mut snaps = Vec::new();
        {
            let mut games = self.lock();
            for e in games.values_mut() {
                let due = e.game.is_due(now);
                if due {
                    let before = e.game.clone();
                    e.game.close(now);
                    e.record(before, true, now);
                }
                if e.game.count_down(now) || due {
                    e.dirty = true;
                    e.changed.send_replace(());
                }
                if let Some(token) = e.game.recap.clone().filter(|_| !e.game.recap_saved) {
                    over.push((token, e.game.clone()));
                }
                if e.dirty && now - e.kept >= archiv::EVERY_MS {
                    e.kept = now;
                    e.snaps.push(Snap::auto(&e.game, "Automatisch"));
                }
                snaps.append(&mut e.snaps);
                if e.dirty {
                    save.push((e.game.code.clone(), e.game.user_id, serde_json::to_string(&e.game)?));
                    e.dirty = false;
                    e.touched = now;
                }
            }
            games.retain(|_, e| {
                let keep = now - e.touched < KEEP_MS;
                if !keep { old.push(e.game.clone()); }
                keep
            });
        }
        for (token, game) in over {
            // Klappt es nicht, versucht es der nächste Takt wieder.
            if let Err(err) = rueckblick::save(&self.kit.db, &token, &game, now).await {
                tracing::error!(error = ?err, "saving the recap failed");
            } else if let Some(e) = self.lock().get_mut(&game.code).filter(|e| e.game.recap.as_ref() == Some(&token)) {
                e.game.recap_saved = true;
                e.dirty = true;
            }
        }
        for (i, (code, user_id, state)) in save.iter().enumerate() {
            // Gibt es das Konto nicht mehr, wird nichts geschrieben.
            let done = sqlx::query(
                "INSERT INTO games (user_id, state, updated_at, code) SELECT id, ?2, ?3, ?4 FROM users WHERE id = ?1
                 ON CONFLICT(code) DO UPDATE SET state = excluded.state, updated_at = excluded.updated_at",
            )
            .bind(user_id)
            .bind(state)
            .bind(now)
            .bind(code)
            .execute(&self.kit.db)
            .await;
            if let Err(err) = done {
                // Beim nächsten Takt noch einmal, für dieses und alle dahinter.
                let mut games = self.lock();
                for (code, ..) in &save[i..] {
                    if let Some(e) = games.get_mut(code) { e.dirty = true; }
                }
                return Err(err.into());
            }
        }
        for snap in snaps {
            // Eine Sicherung, die nicht klappt, darf das Spiel nicht aufhalten.
            if let Err(err) = archiv::save(&self.kit.db, &snap, now).await {
                tracing::error!(error = ?err, "archiving a game failed");
            }
        }
        // Während des Schreibens beendet: Sonst wäre das Quiz nach einem Neustart wieder da.
        let mut gone: Vec<String> = save.into_iter().map(|s| s.0).filter(|code| !self.lock().contains_key(code)).collect();
        for game in old {
            gone.push(game.code.clone());
            archiv::save(&self.kit.db, &Snap { game, kind: archiv::Kind::Beendet, note: "Zwei Wochen unbenutzt".into() }, now).await?;
        }
        for code in gone {
            sqlx::query("DELETE FROM games WHERE code = ?").bind(code).execute(&self.kit.db).await?;
        }
        Ok(())
    }

    /// Ändert ein Spiel und sagt allen Zuschauern Bescheid. Bei einem Fehler bleibt es still.
    fn change<T>(&self, code: &str, work: impl FnOnce(&mut Game) -> AppResult<T>) -> AppResult<T> {
        self.alter(code, false, work)
    }

    /// Wie `change`, für „Weiter“: Nach einem „Zurück“ geht es damit wieder genau dorthin, wo man war.
    fn forward<T>(&self, code: &str, work: impl FnOnce(&mut Game) -> AppResult<T>) -> AppResult<T> {
        self.alter(code, true, work)
    }

    fn alter<T>(&self, code: &str, forward: bool, work: impl FnOnce(&mut Game) -> AppResult<T>) -> AppResult<T> {
        let mut games = self.lock();
        let e = games.get_mut(code).ok_or(AppError::NotFound)?;
        let waiting = |g: &Game| matches!(g.phase, logik::Phase::Lobby | logik::Phase::Schreiben);
        let before = e.game.clone();
        let out = work(&mut e.game)?;
        // Zu früh gestartet? Der Stand davor, mit allen Fragen, bleibt.
        if waiting(&before) && !waiting(&e.game) {
            e.snaps.push(Snap::auto(&before, "Vor dem Start"));
        }
        e.record(before, forward, now());
        e.dirty = true;
        e.changed.send_replace(());
        Ok(out)
    }

    /// Wie `change`, aber ohne zu speichern: für alles, was ein Neustart vergessen darf.
    fn flash(&self, code: &str, work: impl FnOnce(&mut Game) -> AppResult<()>) -> AppResult<()> {
        let mut games = self.lock();
        let e = games.get_mut(code).ok_or(AppError::NotFound)?;
        work(&mut e.game)?;
        e.changed.send_replace(());
        Ok(())
    }

    fn read<T>(&self, code: &str, look: impl FnOnce(&Game) -> Option<T>) -> Option<T> {
        self.lock().get(code).and_then(|e| look(&e.game))
    }

    fn game(&self, code: &str) -> Option<Game> {
        self.read(code, |g| Some(g.clone()))
    }

    /// Merkt den Stand von jetzt, bevor etwas verschwindet.
    fn snap(&self, code: &str, note: String) {
        if let Some(e) = self.lock().get_mut(code) {
            e.snaps.push(Snap::auto(&e.game, note));
        }
    }

    /// Setzt einen gesicherten Stand ein. Mit demselben Code bleiben alle Geräte verbunden.
    fn replace(&self, user_id: i64, mut game: Game, at: i64) -> AppResult<String> {
        let mut games = self.lock();
        game.user_id = user_id;
        if let Some(e) = games.get_mut(&game.code).filter(|e| e.game.user_id == user_id) {
            game.come_back(Some(&e.game), at);
            e.game = game;
            e.verlauf.clear();
            e.dirty = true;
            e.changed.send_replace(());
            return Ok(e.game.code.clone());
        }
        game.come_back(None, at);
        if games.values().filter(|e| e.game.user_id == user_id).count() >= MAX_GAMES {
            return Err(AppError::Conflict(format!("Mehr als {MAX_GAMES} Quizze gleichzeitig gehen nicht. Beende erst eins.")));
        }
        if games.contains_key(&game.code) {
            game.code = free_code(&games)?;
            // Das andere Quiz kann noch mit derselben Nummer in der Liste stehen.
            game.aushang = None;
        }
        let code = game.code.clone();
        games.insert(code.clone(), Entry::new(game, true, now(), now()));
        Ok(code)
    }

    /// Übernimmt den Vorrat an Schlagzeilen aus den Karten, die der Spielleiter inzwischen geändert haben kann.
    async fn refresh_headlines(&self, code: &str) -> AppResult<()> {
        let Some((user_id, occasion, lang)) = self.read(code, |g| Some((g.user_id, g.occasion.clone(), g.lang))) else { return Ok(()) };
        let pool = karten::headlines(&self.kit.db, user_id, &occasion, lang).await?;
        self.change(code, |g| {
            g.hand_out_headlines(pool);
            Ok(())
        })
    }

    fn pictures(&self) -> HashSet<String> {
        self.lock().values().flat_map(|e| e.game.images().chain(e.verlauf.images())).cloned().collect()
    }

    /// Nächtliche Aufgabe: Fotos löschen, die weder ein Spiel noch ein Rückblick braucht.
    pub async fn sweep(&self) -> anyhow::Result<()> {
        let mut used = self.pictures();
        used.extend(rueckblick::images(&self.kit.db).await?);
        used.extend(saetze::images(&self.kit.db).await?);
        archiv::sweep(&self.kit.db, now()).await?;
        used.extend(archiv::images(&self.kit.db).await?);
        self.images.sweep(&used).await?;
        Ok(())
    }

    /// Wartet auf das Herunterfahren.
    pub async fn stopped(&self) {
        let _ = self.stop.subscribe().wait_for(|s| *s).await;
    }

    /// Codes aller Quizze eines Nutzers, das zuletzt benutzte zuerst.
    fn codes_of(&self, user_id: i64) -> Vec<String> {
        let games = self.lock();
        let mut mine: Vec<_> = games.values().filter(|e| e.game.user_id == user_id).map(|e| (-e.touched, &e.game.code)).collect();
        mine.sort();
        mine.into_iter().map(|(_, code)| code.clone()).collect()
    }

    #[cfg(test)]
    fn code_of(&self, user_id: i64) -> Option<String> {
        self.codes_of(user_id).into_iter().next()
    }

    fn insert(&self, user_id: i64, make: impl FnOnce(String) -> Game) -> AppResult<String> {
        let mut games = self.lock();
        if games.values().filter(|e| e.game.user_id == user_id).count() >= MAX_GAMES {
            return Err(AppError::Conflict(format!("Mehr als {MAX_GAMES} Quizze gleichzeitig gehen nicht. Beende erst eins.")));
        }
        let code = free_code(&games)?;
        games.insert(code.clone(), Entry::new(make(code.clone()), true, now(), now()));
        Ok(code)
    }

    /// Beendet ein Quiz. Erst wenn es im Archiv liegt, verschwindet es.
    pub async fn end(&self, code: &str) -> AppResult<()> {
        if let Some(game) = self.game(code) {
            archiv::save(&self.kit.db, &archiv::ended(game), now()).await?;
        }
        self.lock().remove(code);
        sqlx::query("DELETE FROM games WHERE code = ?").bind(code).execute(&self.kit.db).await?;
        Ok(())
    }

    /// Das Konto wird gelöscht, mit allen Quizzen.
    pub async fn remove_all(&self, user_id: i64) -> AppResult<()> {
        self.lock().retain(|_, e| e.game.user_id != user_id);
        sqlx::query("DELETE FROM games WHERE user_id = ?").bind(user_id).execute(&self.kit.db).await?;
        Ok(())
    }

    /// Zählt eine offene Verbindung des Spielers, bis der Rückgabewert verschwindet. Ohne Schlüssel ist es ein großer Bildschirm.
    fn connect(&self, code: &str, token: &str) -> Online {
        self.count(code, token, true);
        Online { spiele: self.clone(), code: code.into(), token: token.into() }
    }

    fn count(&self, code: &str, token: &str, up: bool) {
        let mut games = self.lock();
        let Some(e) = games.get_mut(code) else { return };
        if token.is_empty() {
            let screens = &mut e.game.remote.screens;
            *screens = if up { *screens + 1 } else { screens.saturating_sub(1) };
            return;
        }
        if let Some(p) = e.game.by_token_mut(token) {
            p.online = if up { p.online + 1 } else { p.online.saturating_sub(1) };
            e.changed.send_replace(());
        }
    }

    /// Schickt die Sicht `view` bei jeder Änderung. Ist sie `None`, kommt das Ereignis `weg` und die Verbindung endet.
    fn live(&self, code: String, online: Option<Online>, view: impl Fn(&Game) -> Option<Value> + Send + Sync + 'static) -> Response {
        let changed = self.lock().get(&code).map(|e| e.changed.subscribe());
        let start = (changed, self.stop.subscribe(), None::<Value>, online, self.clone(), Arc::new(view));
        let events = stream::unfold(start, move |(mut changed, mut stop, last, online, me, view)| {
            let code = code.clone();
            async move {
                loop {
                    if *stop.borrow() { return None; }
                    let Some(rx) = changed.as_mut() else {
                        // Erst „weg“ melden, dann enden.
                        if last == Some(Value::Null) { return None; }
                        let end = Event::default().event("weg").data("{}");
                        return Some((Ok::<_, Infallible>(end), (None, stop, Some(Value::Null), online, me, view)));
                    };
                    rx.borrow_and_update();
                    match me.read(&code, |g| view(g)) {
                        None => { changed = None; continue; }
                        // Nur senden, was sich für diesen Zuschauer geändert hat.
                        Some(v) if last.as_ref() != Some(&v) => {
                            let mut data = v.clone();
                            data["now"] = now().into();
                            let event = Event::default().event("stand").retry(Duration::from_secs(1)).data(data.to_string());
                            return Some((Ok(event), (changed, stop, Some(v), online, me, view)));
                        }
                        Some(_) => {}
                    }
                    let closed = tokio::select! {
                        r = rx.changed() => r.is_err(),
                        _ = stop.changed() => return None,
                    };
                    if closed { changed = None; }
                }
            }
        });
        let mut resp = Sse::new(events).keep_alive(KeepAlive::new().interval(Duration::from_secs(15))).into_response();
        // Nginx würde die Ereignisse sonst sammeln, bis sein Puffer voll ist.
        resp.headers_mut().insert(HeaderName::from_static("x-accel-buffering"), HeaderValue::from_static("no"));
        resp
    }
}

/// So lange darf die Verbindung eines Handys fehlen, bevor es als weg gilt.
const GRACE: Duration = Duration::from_millis(if cfg!(test) { 200 } else { 5000 });

struct Online {
    spiele: Spiele,
    code: String,
    token: String,
}

impl Drop for Online {
    fn drop(&mut self) {
        // Unterwegs reißt eine Verbindung auch mal kurz ab. Erst wer länger fehlt, gilt als weg, sonst endet eine Frage zu früh.
        let (spiele, code, token) = (self.spiele.clone(), std::mem::take(&mut self.code), std::mem::take(&mut self.token));
        let Ok(runtime) = tokio::runtime::Handle::try_current() else { return };
        runtime.spawn(async move {
            tokio::time::sleep(GRACE).await;
            spiele.count(&code, &token, false);
        });
    }
}

#[cfg(test)]
mod tests;
