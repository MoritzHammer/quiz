//! Die Mitspieler am Handy, ohne Anmeldung. Alles liegt unter `/mit`, getrennt von `/api` und `/ext`, damit am Proxy eine
//! klare Ausnahme genügt. Wer beitritt, bekommt einen zufälligen Schlüssel als Cookie und kann damit nur für sich spielen.
//!
//! Schreiben von fremden Seiten verhindern `SameSite` und der Zwang zu JSON (löst im Browser eine Rückfrage aus).

use std::{net::SocketAddr, time::Duration};

use axum::{
    body::Bytes,
    extract::{ConnectInfo, DefaultBodyLimit, Path, Request, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Redirect, Response},
    routing::{get, post},
    Json, Router,
};
use bauhaus_kit::{limit::{client_ip, Limit}, AppError, AppResult};
use serde::Deserialize;
use serde_json::{json, Value};

use super::{logik::{Draft, Game, Penalty, Phase, Player}, now, Spiele};

const COOKIE: &str = "quiz_mit";
// Auf der Party hängen alle im selben WLAN und haben damit dieselbe Adresse: Die Grenzen gelten für 20 Handys zusammen.
const REQUESTS: Limit = Limit { name: "mit", max: 1200, window: Duration::from_secs(60) };
const JOINS: Limit = Limit { name: "mit-beitreten", max: 200, window: Duration::from_secs(600) };

pub fn routes(spiele: Spiele) -> Router {
    // Der Browser behält den Code hinter dem # beim Umleiten.
    let page = || async { Redirect::temporary("/mit/index.html") };
    Router::new()
        .route("/mit", get(page))
        .route("/mit/", get(page))
        .route("/mit/api/ich", get(me))
        .route("/mit/api/beitreten", post(join))
        .route("/mit/api/live", get(live))
        .route("/mit/api/antwort", post(answer))
        .route("/mit/api/frage", post(question))
        .route("/mit/api/strafen", post(penalties))
        .route("/mit/api/strafe", post(choose))
        .route("/mit/api/erledigt", post(done))
        .layer(DefaultBodyLimit::max(4096))
        // Das Handy verkleinert das Foto vor dem Senden.
        .merge(Router::new().route("/mit/api/bild", post(upload)).layer(DefaultBodyLimit::max(3 * 1024 * 1024)))
        .route("/mit/bild/{id}", get(picture))
        .layer(middleware::from_fn_with_state(spiele.clone(), guard))
        .with_state(spiele)
}

async fn guard(State(spiele): State<Spiele>, ConnectInfo(peer): ConnectInfo<SocketAddr>, req: Request, next: Next) -> AppResult<Response> {
    let ip = client_ip(&spiele.kit.config, peer, req.headers());
    spiele.kit.limiter.hit(REQUESTS, Some(ip))?;
    let mut resp = next.run(req).await;
    resp.headers_mut().entry(header::CACHE_CONTROL).or_insert(HeaderValue::from_static("no-store"));
    resp.headers_mut().insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    Ok(resp)
}

pub fn is_https(headers: &HeaderMap) -> bool {
    headers.get("x-forwarded-proto").and_then(|v| v.to_str().ok()).is_some_and(|v| v.eq_ignore_ascii_case("https"))
}

/// Spiel und Schlüssel aus dem Cookie, `CODE.schlüssel`.
fn ticket(headers: &HeaderMap) -> Option<(String, String)> {
    let cookies = headers.get_all(header::COOKIE).iter().filter_map(|v| v.to_str().ok()).flat_map(|v| v.split(';'));
    let value = cookies.filter_map(|c| c.trim().split_once('=')).find(|(name, _)| *name == COOKIE)?.1;
    value.split_once('.').map(|(code, token)| (code.to_string(), token.to_string()))
}

fn signed_in(spiele: &Spiele, headers: &HeaderMap) -> AppResult<(String, String)> {
    ticket(headers)
        .filter(|(code, token)| spiele.read(code, |g| g.by_token(token).map(|_| ())).is_some())
        .ok_or(AppError::NotFound)
}

/// Spielt dieses Handy schon mit? Sagt der Seite, ob sie nach dem Namen fragen muss.
async fn me(State(spiele): State<Spiele>, headers: HeaderMap) -> Json<Value> {
    Json(json!({ "code": signed_in(&spiele, &headers).ok().map(|t| t.0) }))
}

#[derive(Deserialize)]
struct Join {
    code: String,
    name: String,
    alcohol: bool,
    #[serde(default)]
    avatar: u8,
}

async fn join(State(spiele): State<Spiele>, ConnectInfo(peer): ConnectInfo<SocketAddr>, headers: HeaderMap, Json(input): Json<Join>) -> AppResult<Response> {
    spiele.kit.limiter.hit(JOINS, Some(client_ip(&spiele.kit.config, peer, &headers)))?;
    let code = input.code.trim().to_uppercase();
    // Zweimal gedrückt oder Seite neu geladen: Es bleibt derselbe Spieler.
    if signed_in(&spiele, &headers).is_ok_and(|t| t.0 == code) {
        return Ok(StatusCode::NO_CONTENT.into_response());
    }
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|e| anyhow::anyhow!("Zufall: {e}"))?;
    let token: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    spiele.change(&code, |g| g.join(token.clone(), &input.name, input.alcohol, input.avatar)).map_err(|err| match err {
        AppError::NotFound => AppError::bad("Diesen Code gibt es gerade nicht. Schau noch einmal auf den Bildschirm."),
        other => other,
    })?;
    let secure = if is_https(&headers) { "; Secure" } else { "" };
    let cookie = format!("{COOKIE}={code}.{token}; Path=/mit; Max-Age=86400; HttpOnly; SameSite=Lax{secure}");
    Ok((StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie)]).into_response())
}

/// Eigenes Foto als Profilbild. Das Kit erzeugt es neu und legt nie das Original ab.
async fn upload(State(spiele): State<Spiele>, headers: HeaderMap, body: Bytes) -> AppResult<StatusCode> {
    let (code, token) = signed_in(&spiele, &headers)?;
    // Ein Bild von einer fremden Seite aus zu senden, ginge ohne Rückfrage nur mit einem einfachen Typ.
    if !headers.get(header::CONTENT_TYPE).is_some_and(|t| t.as_bytes().starts_with(b"image/")) {
        return Err(AppError::bad("Das ist kein Bild."));
    }
    let image = spiele.images.store(body.to_vec()).await?;
    spiele.change(&code, |g| {
        g.by_token_mut(&token).ok_or(AppError::NotFound)?.image = Some(image);
        Ok(())
    })?;
    Ok(StatusCode::NO_CONTENT)
}

/// Nur Fotos aus laufenden Spielen. Der Name ist eine Prüfsumme und nicht zu erraten.
async fn picture(State(spiele): State<Spiele>, Path(id): Path<String>) -> AppResult<Response> {
    if !spiele.pictures().contains(&id) {
        return Err(AppError::NotFound);
    }
    spiele.images.serve(&id, true).await
}

#[derive(Deserialize)]
struct QuestionInput {
    slot: usize,
    #[serde(flatten)]
    draft: Draft,
}

async fn question(State(spiele): State<Spiele>, headers: HeaderMap, Json(input): Json<QuestionInput>) -> AppResult<StatusCode> {
    let (code, token) = signed_in(&spiele, &headers)?;
    spiele.change(&code, |g| g.write_question(&token, input.slot, input.draft))?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Penalties {
    truth: String,
    dare: String,
}

async fn penalties(State(spiele): State<Spiele>, headers: HeaderMap, Json(input): Json<Penalties>) -> AppResult<StatusCode> {
    let (code, token) = signed_in(&spiele, &headers)?;
    spiele.change(&code, |g| g.write_penalty(&token, &input.truth, &input.dare))?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct AnswerInput {
    step: u32,
    value: usize,
}

async fn answer(State(spiele): State<Spiele>, headers: HeaderMap, Json(input): Json<AnswerInput>) -> AppResult<StatusCode> {
    let (code, token) = signed_in(&spiele, &headers)?;
    spiele.change(&code, |g| g.answer(&token, input.step, input.value, now()))?;
    Ok(StatusCode::NO_CONTENT)
}

/// Nur wer gerade dran ist, wählt seine Strafe und meldet sie als erledigt.
fn my_turn(g: &Game, token: &str) -> AppResult<()> {
    match g.victim() {
        Some(p) if g.phase == Phase::Strafe && p.token == token => Ok(()),
        _ => Err(AppError::Conflict("Du bist gerade nicht dran.".into())),
    }
}

#[derive(Deserialize)]
struct Choose {
    step: u32,
    kind: Penalty,
}

async fn choose(State(spiele): State<Spiele>, headers: HeaderMap, Json(input): Json<Choose>) -> AppResult<StatusCode> {
    let (code, token) = signed_in(&spiele, &headers)?;
    spiele.change(&code, |g| my_turn(g, &token).and_then(|()| g.choose(input.step, input.kind)))?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Done {
    step: u32,
}

async fn done(State(spiele): State<Spiele>, headers: HeaderMap, Json(input): Json<Done>) -> AppResult<StatusCode> {
    let (code, token) = signed_in(&spiele, &headers)?;
    spiele.change(&code, |g| {
        my_turn(g, &token)?;
        if g.choice.is_none() {
            return Err(AppError::Conflict("Wähle zuerst Wahrheit, Pflicht oder Trinken.".into()));
        }
        g.next(input.step, now())
    })?;
    Ok(StatusCode::NO_CONTENT)
}

/// Wer nicht (mehr) mitspielt, bekommt nur das Ereignis `weg`. Ein Fehlerstatus sähe im Browser aus wie ein Netzausfall.
async fn live(State(spiele): State<Spiele>, headers: HeaderMap) -> Response {
    let Ok((code, token)) = signed_in(&spiele, &headers) else { return spiele.live(String::new(), None, |_| None) };
    let online = spiele.connect(&code, &token);
    spiele.live(code, Some(online), move |g| g.by_token(&token).map(|p| view(g, p)))
}

/// Was ein Handy sieht: nur das Eigene, die Lösung erst, wenn die Frage geschlossen ist.
fn view(g: &Game, p: &Player) -> Value {
    let mut out = json!({
        "phase": g.phase, "step": g.step, "opens_at": g.opens_at, "ends_at": g.ends_at, "water": g.water(),
        "sips": g.rules.sips, "me": { "name": p.name, "avatar": p.avatar, "image": p.image, "alcohol": p.alcohol, "score": p.score, "rank": g.rank(p), "of": g.players.len(), "sips": p.sips },
    });
    if g.phase == Phase::Schreiben {
        out["tasks"] = p.tasks.iter().map(|t| {
            let c = &g.categories[t.category];
            json!({ "category": c.title, "hint": c.hint, "question": t.question })
        }).collect();
        out["penalties"] = json!({ "truth": p.truth, "dare": p.dare });
        out["ready"] = json!(p.is_ready());
        return out;
    }
    let Some(q) = g.question() else { return out };
    out["category"] = json!(g.categories[q.category].title);
    let mine = q.author == p.id;
    match g.phase {
        Phase::Frage => {
            out["question"] = json!({ "title": q.title, "options": q.options, "mine": mine });
            out["me"]["answer"] = json!(p.answer.map(|a| a.value));
        }
        Phase::Ergebnis | Phase::Strafe => {
            out["question"] = json!({ "title": q.title, "solution": q.options[q.correct], "mine": mine });
            out["me"]["right"] = json!(p.right);
            out["me"]["gained"] = json!(p.gained);
            out["me"]["sips_now"] = json!(p.sips_now);
            out["me"]["waiting"] = json!(g.victims.iter().position(|v| *v == p.id));
            if let Some(v) = g.victim().filter(|_| g.phase == Phase::Strafe) {
                out["victim"] = json!({ "name": v.name, "me": v.id == p.id, "choice": g.choice });
            }
        }
        _ => {}
    }
    out
}
