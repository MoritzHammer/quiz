//! Der große Bildschirm: Spiel eröffnen, weiterschalten, beenden. Alles hinter der Anmeldung.

use axum::{
    extract::{Path, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{delete, get, post, put},
    Json, Router,
};
use bauhaus_kit::{AppError, AppResult, CurrentUser, KitConfig};
use qrcode::{render::svg, QrCode};
use serde::Deserialize;
use serde_json::{json, Value};

use super::{logik::{Game, Penalty, Phase, Rules}, now, Spiele};
use crate::karten;

pub fn routes(spiele: Spiele) -> Router {
    Router::new()
        .route("/spiel", get(current).post(create).delete(end))
        .route("/spiel/live", get(live))
        .route("/spiel/regeln", put(rules))
        .route("/spiel/weiter", post(next))
        .route("/spiel/strafe", post(choose))
        .route("/spiel/spieler/{id}", delete(kick))
        .route("/spiel/qr.svg", get(qr))
        .with_state(spiele)
}

async fn current(State(spiele): State<Spiele>, user: CurrentUser) -> Json<Value> {
    let game = spiele.code_of(user.id).and_then(|c| spiele.read(&c, |g| Some(json!({ "code": g.code, "phase": g.phase, "players": g.players.len() }))));
    Json(json!({ "game": game }))
}

/// Ein laufendes Spiel muss man erst beenden, damit es niemand aus Versehen ersetzt.
async fn create(State(spiele): State<Spiele>, user: CurrentUser) -> AppResult<StatusCode> {
    let (categories, dares) = karten::for_game(&spiele.kit, &user).await?;
    if categories.is_empty() {
        return Err(AppError::bad("Es gibt keine Kategorien. Leg unter Karten mindestens eine an."));
    }
    spiele.insert(user.id, |code| Game::new(code, user.id, categories, dares))?;
    Ok(StatusCode::NO_CONTENT)
}

fn own(spiele: &Spiele, user: &CurrentUser) -> AppResult<String> {
    spiele.code_of(user.id).ok_or(AppError::NotFound)
}

async fn rules(State(spiele): State<Spiele>, user: CurrentUser, Json(input): Json<Rules>) -> AppResult<StatusCode> {
    spiele.change(&own(&spiele, &user)?, |g| g.set_rules(input))?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Next {
    step: u32,
}

async fn next(State(spiele): State<Spiele>, user: CurrentUser, Json(input): Json<Next>) -> AppResult<StatusCode> {
    spiele.change(&own(&spiele, &user)?, |g| g.next(input.step, now()))?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Choose {
    step: u32,
    kind: Penalty,
}

/// Für alle, deren Handy gerade nicht mitspielt: Die Wahl geht auch am großen Bildschirm.
async fn choose(State(spiele): State<Spiele>, user: CurrentUser, Json(input): Json<Choose>) -> AppResult<StatusCode> {
    spiele.change(&own(&spiele, &user)?, |g| g.choose(input.step, input.kind))?;
    Ok(StatusCode::NO_CONTENT)
}

async fn kick(State(spiele): State<Spiele>, user: CurrentUser, Path(id): Path<u32>) -> AppResult<StatusCode> {
    spiele.change(&own(&spiele, &user)?, |g| g.kick(id, now()))?;
    Ok(StatusCode::NO_CONTENT)
}

async fn end(State(spiele): State<Spiele>, user: CurrentUser) -> AppResult<StatusCode> {
    spiele.remove(user.id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Adresse, unter der die App von außen erreichbar ist: `PUBLIC_URL`, sonst die, unter der sie gerade geöffnet ist.
fn base_url(config: &KitConfig, headers: &HeaderMap) -> String {
    if let Some(url) = &config.public_url {
        return url.clone();
    }
    let host = headers.get(header::HOST).and_then(|v| v.to_str().ok()).unwrap_or("localhost");
    let proto = if super::gast::is_https(headers) { "https" } else { "http" };
    format!("{proto}://{host}")
}

async fn qr(State(spiele): State<Spiele>, user: CurrentUser, headers: HeaderMap) -> AppResult<Response> {
    let url = format!("{}/mit#{}", base_url(&spiele.kit.config, &headers), own(&spiele, &user)?);
    let code = QrCode::new(url.as_bytes()).map_err(|e| anyhow::anyhow!("QR-Code: {e}"))?;
    let image = code.render::<svg::Color>().min_dimensions(400, 400).dark_color(svg::Color("#111111")).light_color(svg::Color("#ffffff")).build();
    Ok(([(header::CONTENT_TYPE, "image/svg+xml"), (header::CACHE_CONTROL, "no-store")], image).into_response())
}

async fn live(State(spiele): State<Spiele>, user: CurrentUser, headers: HeaderMap) -> Response {
    let link = format!("{}/mit", base_url(&spiele.kit.config, &headers));
    let code = spiele.code_of(user.id).unwrap_or_default();
    spiele.live(code, None, move |g| Some(view(g, &link)))
}

/// Was auf dem großen Bildschirm steht. Lösung und Autor sind erst dabei, wenn die Frage geschlossen ist.
fn view(g: &Game, link: &str) -> Value {
    let author = g.question().map(|q| q.author);
    let players: Vec<Value> = g
        .players
        .iter()
        .map(|p| {
            json!({
                "id": p.id, "name": p.name, "avatar": p.avatar, "image": p.image, "score": p.score, "rank": g.rank(p), "gained": p.gained, "right": p.right, "online": p.online > 0, "sips": p.sips,
                "ready": p.is_ready(),
            })
        })
        .collect();
    let (round, rounds) = g.round();
    // Beim Antworten zählt der Autor nicht mit. Wer es ist, verrät erst die Auswertung.
    let mut out = json!({
        "code": g.code, "link": link, "phase": g.phase, "step": g.step, "rules": g.rules, "max_rounds": g.categories.len(), "players": players,
        "index": g.index, "count": g.questions.len(), "round": round, "rounds": rounds, "opens_at": g.opens_at, "ends_at": g.ends_at,
        "last": g.is_last(), "water": g.water(),
    });
    let Some(q) = g.question() else { return out };
    let category = &g.categories[q.category];
    out["category"] = json!({ "title": category.title, "hint": category.hint, "questions": g.questions.iter().filter(|o| o.category == q.category).count() });
    if !matches!(g.phase, Phase::Frage | Phase::Ergebnis | Phase::Strafe) {
        return out;
    }
    let guessers = || g.players.iter().filter(|p| Some(p.id) != author);
    out["question"] = json!({ "title": q.title, "options": q.options });
    out["answered"] = json!(guessers().filter(|p| p.answer.is_some()).count());
    out["guessers"] = json!(guessers().count());
    if g.phase == Phase::Frage {
        return out;
    }
    out["question"]["correct"] = json!(q.correct);
    out["question"]["author"] = json!(q.author_name);
    out["question"]["author_id"] = json!(q.author);
    out["question"]["votes"] = (0..q.options.len()).map(|i| json!(g.votes_for(i))).collect();
    out["winner"] = json!(g.winner().map(|p| json!({ "id": p.id, "name": p.name, "gained": p.gained })));
    out["wrong"] = guessers().filter(|p| !p.right).map(|p| json!(p.id)).collect();
    out["victims"] = json!(g.victims);
    out["drinkers"] = g.players.iter().filter(|p| p.sips_now > 0).map(|p| json!(p.id)).collect();
    if let Some(v) = g.victim().filter(|_| g.phase == Phase::Strafe) {
        out["victim"] = json!({ "id": v.id, "name": v.name, "alcohol": v.alcohol, "choice": g.choice });
    }
    out
}
