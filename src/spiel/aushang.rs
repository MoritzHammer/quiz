//! Laufende Quizze zum Beitreten mit PIN, ohne Anmeldung. Eine andere Seite (die App-Übersicht) holt sich die fertige Liste
//! und baut sie bei sich ein. Code und PIN stehen dort nie, den Code gibt es erst gegen die richtige PIN.

use std::{net::SocketAddr, time::Duration};

use axum::{
    extract::{ConnectInfo, Path, State},
    http::HeaderMap,
    response::Html,
    routing::get,
    Json, Router,
};
use bauhaus_kit::{limit::{client_ip, Limit}, AppError, AppResult};
use serde::Deserialize;
use serde_json::{json, Value};

use super::{host::base_url, logik::{Game, Phase}, Spiele};

/// Nur falsche PINs zählen, denn auf einer Party haben alle dieselbe Adresse.
const WRONG: Limit = Limit { name: "mit-pin", max: 30, window: Duration::from_secs(600) };
/// Mehr passt nicht sinnvoll auf eine Übersicht.
const MAX_LISTED: usize = 20;

pub fn guest_routes() -> Router<Spiele> {
    Router::new().route("/mit/api/aushang", get(list)).route("/mit/api/aushang/{id}", get(about).post(enter))
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;")
}

fn title(g: &Game) -> &str {
    if g.name.is_empty() { "Quiz" } else { &g.name }
}

impl Spiele {
    fn find_listed<T>(&self, id: &str, look: impl FnOnce(&Game) -> T) -> AppResult<T> {
        let games = self.lock();
        let game = games.values().map(|e| &e.game).find(|g| g.listed().is_some_and(|a| a.id == id));
        game.map(look).ok_or(AppError::NotFound)
    }

    /// Nur Listenzeilen mit Klassen aus dem Kit, die Überschrift setzt die Seite, die sie einbaut. Leer, wenn nichts läuft.
    pub(super) fn notices(&self, base: &str) -> String {
        let base = escape(base);
        let row = |g: &Game| {
            let id = &g.listed()?.id;
            let name = escape(title(g));
            let (class, state) = if g.phase == Phase::Lobby { ("badge", "Startet bald") } else { ("badge badge--active", "Läuft") };
            let html = format!(r#"<li><a class="list-row" href="{base}/mit/pin.html#{id}"><span class="grow list-row-title">{name}</span><span class="{class}">{state}</span></a></li>"#);
            Some((name.to_lowercase(), html))
        };
        let mut rows: Vec<(String, String)> = self.lock().values().filter_map(|e| row(&e.game)).collect();
        rows.sort();
        rows.into_iter().take(MAX_LISTED).map(|r| r.1).collect()
    }
}

async fn list(State(spiele): State<Spiele>, headers: HeaderMap) -> Html<String> {
    Html(spiele.notices(&base_url(&spiele.kit.config, &headers)))
}

/// Was die Seite zeigt, die nach der PIN fragt.
async fn about(State(spiele): State<Spiele>, Path(id): Path<String>) -> AppResult<Json<Value>> {
    spiele.find_listed(&id, |g| Json(json!({ "name": g.name, "lang": g.lang, "color": g.color, "logo": g.logo })))
}

#[derive(Deserialize)]
struct Pin {
    pin: String,
}

async fn enter(State(spiele): State<Spiele>, ConnectInfo(peer): ConnectInfo<SocketAddr>, headers: HeaderMap, Path(id): Path<String>, Json(input): Json<Pin>) -> AppResult<Json<Value>> {
    let ip = Some(client_ip(&spiele.kit.config, peer, &headers));
    spiele.kit.limiter.check(WRONG, ip)?;
    let code = spiele.find_listed(&id, |g| g.listed().filter(|a| a.pin == input.pin.trim()).map(|_| g.code.clone()))?;
    let Some(code) = code else {
        spiele.kit.limiter.hit(WRONG, ip)?;
        return Err(AppError::bad("Diese PIN stimmt nicht."));
    };
    Ok(Json(json!({ "code": code })))
}
