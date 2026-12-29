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

use super::{logik::{Game, Penalty, Phase, Rules}, new_token, now, Spiele};
use crate::karten;

pub fn routes(spiele: Spiele) -> Router {
    Router::new()
        .route("/spiel", get(current).post(create).delete(end))
        .route("/spiel/live", get(live))
        .route("/spiel/regeln", put(rules))
        .route("/spiel/name", put(rename))
        .route("/spiel/kategorien", put(choose_categories))
        .route("/spiel/weiter", post(next))
        .route("/spiel/strafe", post(choose))
        .route("/spiel/pause", post(pause))
        .route("/spiel/admin", put(admin))
        .route("/spiel/spieler/{id}", delete(kick))
        .route("/spiel/spieler/{id}/frei", post(release))
        .route("/spiel/qr.svg", get(qr))
        .with_state(spiele)
}

async fn current(State(spiele): State<Spiele>, user: CurrentUser) -> Json<Value> {
    let game = spiele.code_of(user.id).and_then(|c| spiele.read(&c, |g| Some(json!({ "code": g.code, "name": g.name, "phase": g.phase, "players": g.players.len() }))));
    Json(json!({ "game": game }))
}

#[derive(Default, Deserialize)]
struct Create {
    /// Leer heißt einfach „Quiz“.
    #[serde(default)]
    name: String,
    /// Der Jahreswechsel in der Zeitzone des großen Bildschirms, Millisekunden seit 1970.
    midnight: Option<i64>,
    /// Titel der Kategorien. Ohne Angabe gilt die Auswahl vom letzten Mal.
    categories: Option<Vec<String>>,
}

/// Ein laufendes Spiel muss man erst beenden, damit es niemand aus Versehen ersetzt.
async fn create(State(spiele): State<Spiele>, user: CurrentUser, Json(input): Json<Create>) -> AppResult<StatusCode> {
    let (categories, last, dares) = karten::for_game(&spiele.kit, &user).await?;
    if categories.is_empty() {
        return Err(AppError::bad("Es gibt keine Kategorien. Leg unter Karten mindestens eine an."));
    }
    let chosen = input.categories.as_ref().unwrap_or(&last);
    let mut game = Game::new(String::new(), user.id, categories, dares);
    game.rename(&input.name)?;
    game.midnight = input.midnight;
    game.choose_categories(chosen)?;
    game.headlines = karten::headlines(&spiele.kit.db, user.id).await?;
    // Ein zu Ende gespieltes macht Platz und kommt ins Archiv.
    if spiele.code_of(user.id).and_then(|c| spiele.game(&c)).is_some_and(|g| g.phase == Phase::Ende) {
        spiele.end(user.id).await?;
    }
    spiele.insert(user.id, |code| {
        game.code = code;
        game
    })?;
    if input.categories.is_some() {
        karten::remember(&spiele.kit, &user, chosen).await?;
    }
    Ok(StatusCode::NO_CONTENT)
}

pub(super) fn own(spiele: &Spiele, user: &CurrentUser) -> AppResult<String> {
    spiele.code_of(user.id).ok_or(AppError::NotFound)
}

async fn rules(State(spiele): State<Spiele>, user: CurrentUser, Json(input): Json<Rules>) -> AppResult<StatusCode> {
    spiele.change(&own(&spiele, &user)?, |g| g.set_rules(input))?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Name {
    name: String,
}

async fn rename(State(spiele): State<Spiele>, user: CurrentUser, Json(input): Json<Name>) -> AppResult<StatusCode> {
    spiele.change(&own(&spiele, &user)?, |g| g.rename(&input.name))?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Chosen {
    categories: Vec<String>,
}

async fn choose_categories(State(spiele): State<Spiele>, user: CurrentUser, Json(input): Json<Chosen>) -> AppResult<StatusCode> {
    // Seit dem Eröffnen können Karten dazugekommen sein, auch über den geheimen Link.
    let (cards, ..) = karten::for_game(&spiele.kit, &user).await?;
    spiele.change(&own(&spiele, &user)?, |g| {
        g.add_categories(cards);
        g.choose_categories(&input.categories)
    })?;
    karten::remember(&spiele.kit, &user, &input.categories).await?;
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
    let code = own(&spiele, &user)?;
    // Mit dem Mitspieler verschwinden auch seine Fragen.
    let name = spiele.read(&code, |g| g.player(id).map(|p| p.name.clone())).ok_or(AppError::NotFound)?;
    spiele.snap(&code, format!("Bevor {name} entfernt wurde"));
    spiele.change(&code, |g| g.kick(id, now()))?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct PauseInput {
    on: bool,
    /// Nur den Countdown zeigen, zum Ausprobieren.
    #[serde(default)]
    trial: bool,
}

async fn pause(State(spiele): State<Spiele>, user: CurrentUser, Json(input): Json<PauseInput>) -> AppResult<StatusCode> {
    spiele.change(&own(&spiele, &user)?, |g| {
        if input.on { g.pause(input.trial, now()) } else { g.resume(now()) }
        Ok(())
    })?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Admin {
    id: Option<u32>,
}

/// Dieser Mitspieler darf am Handy weiterschalten. Geht auch mitten im Spiel.
async fn admin(State(spiele): State<Spiele>, user: CurrentUser, Json(input): Json<Admin>) -> AppResult<StatusCode> {
    spiele.change(&own(&spiele, &user)?, |g| g.set_admin(input.id))?;
    Ok(StatusCode::NO_CONTENT)
}

/// Handy leer oder verloren: Der Platz wird frei, damit ein anderes Handy damit weiterspielen kann.
async fn release(State(spiele): State<Spiele>, user: CurrentUser, Path(id): Path<u32>) -> AppResult<StatusCode> {
    let token = new_token()?;
    spiele.change(&own(&spiele, &user)?, |g| g.release(id, token))?;
    Ok(StatusCode::NO_CONTENT)
}

async fn end(State(spiele): State<Spiele>, user: CurrentUser) -> AppResult<StatusCode> {
    spiele.end(user.id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Adresse, unter der die App von außen erreichbar ist: `PUBLIC_URL`, sonst die, unter der sie gerade geöffnet ist.
pub(super) fn base_url(config: &KitConfig, headers: &HeaderMap) -> String {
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
    let open = spiele.connect(&code, "");
    spiele.live(code, Some(open), move |g| Some(view(g, &link)))
}

/// Wer gerade trinkt oder eine kleine Aufgabe bekommt.
fn glasses(g: &Game) -> Value {
    g.players.iter().filter(|p| p.sips_now > 0 || !p.task_now.is_empty()).map(|p| json!({ "id": p.id, "sips": p.sips_now, "task": p.task_now })).collect()
}

/// Was auf dem großen Bildschirm steht. Lösung und Autor sind erst dabei, wenn die Frage geschlossen ist.
fn view(g: &Game, link: &str) -> Value {
    let players: Vec<Value> = g
        .players
        .iter()
        .map(|p| {
            json!({
                "id": p.id, "name": p.name, "avatar": p.avatar, "image": p.image, "score": p.score, "rank": g.rank(p), "gained": p.gained, "right": p.right, "team": p.team, "online": p.online > 0, "alcohol": p.alcohol,
                "ready": p.is_ready(),
            })
        })
        .collect();
    let (round, rounds) = g.round();
    let mut out = json!({
        "code": g.code, "name": g.name, "link": link, "phase": g.phase, "step": g.step, "rules": g.rules, "players": players,
        "index": g.index, "count": g.questions.len(), "round": round, "rounds": rounds, "opens_at": g.opens_at, "ends_at": g.ends_at,
        "last": g.is_last(), "water": g.water(), "double": g.is_double(), "paused": g.paused, "midnight": g.midnight, "doubled": g.doubled, "sips": g.sips(), "rest_sips": g.rest_sips(), "recap": g.recap,
        "admin": g.remote.admin, "pressed": g.remote.pressed, "extra": g.remote.extra, "deal": g.remote.deal,
    });
    if g.phase == Phase::Lobby {
        out["categories"] = g.categories.iter().enumerate().map(|(i, c)| json!({ "title": c.title, "hint": c.hint, "chosen": i < g.rules.rounds, "written": g.written(i) })).collect();
    }
    if g.rules.reactions {
        out["reactions"] = json!(g.reactions);
    }
    if g.phase == Phase::Partner {
        out["pair"] = json!(g.pair);
    }
    if g.phase == Phase::Rangliste && g.rules.teams > 0 {
        out["teams"] = json!(g.teams());
        out["team_losers"] = json!(g.team_losers());
        out["team_sips"] = json!(g.team_sips());
    }
    if g.phase == Phase::Diashow {
        out["slides"] = g.slides().map(|(p, image)| json!({ "name": p.name, "text": p.text, "image": image })).collect();
    }
    if g.phase == Phase::Preise {
        out["prizes"] = json!(g.prizes());
    }
    if g.phase == Phase::Ereignis {
        out["event"] = json!(g.event);
        out["house_rule"] = json!(g.house_rule.as_ref().map(|r| &r.text));
    }
    if !g.duel.is_empty() {
        out["duel"] = json!(g.duel);
    }
    if g.phase == Phase::Duellende {
        out["duel_losers"] = json!(g.duel_losers());
        out["glasses"] = glasses(g);
        return out;
    }
    if let Some((p, h)) = g.on_stage() {
        out["headline"] = json!({ "id": p.id, "title": h.headline(&p.name), "text": h.text, "image": h.image, "up": h.up, "down": h.down, "points": h.points, "voted": g.votes.len(), "of": g.players.len() - 1 });
        if g.phase == Phase::Daumen {
            out["glasses"] = glasses(g);
        }
        return out;
    }
    let Some(q) = g.question() else { return out };
    let category = &g.categories[q.category];
    out["category"] = json!({ "title": category.title, "hint": category.hint, "questions": g.questions.iter().filter(|o| o.category == q.category).count() });
    if g.phase == Phase::Wette {
        let betting = || g.players.iter().filter(|p| !g.sits_out(p.id));
        out["bets"] = json!({ "in": betting().filter(|p| p.bet.is_some()).count(), "of": betting().count(), "estimate": q.number.is_some(), "poll": q.poll });
    }
    if !matches!(g.phase, Phase::Frage | Phase::Ergebnis | Phase::Auslosung | Phase::Strafe | Phase::Prost) {
        return out;
    }
    let guessers = || g.players.iter().filter(|p| !g.sits_out(p.id));
    out["question"] = json!({ "title": q.title, "options": q.options, "image": q.image, "estimate": q.number.is_some(), "poll": q.poll, "multi": q.is_multi(), "unit": q.number.as_ref().map(|n| &n.unit), "author": q.author_name, "author_id": q.author });
    out["answered"] = json!(guessers().filter(|p| p.answer.is_some()).count());
    out["guessers"] = json!(guessers().count());
    if g.phase == Phase::Frage {
        return out;
    }
    out["question"]["corrects"] = json!(q.corrects());
    out["question"]["number"] = json!(q.number.as_ref().map(|n| n.value));
    if q.poll {
        let (who, votes) = g.elected();
        out["elected"] = json!({ "who": who, "votes": votes, "points": g.players.iter().find(|p| who.contains(&p.id)).map(|p| p.gained) });
    }
    out["winner"] = json!(g.winner().map(|p| json!({ "id": p.id, "name": p.name, "gained": p.gained, "value": p.answer.map(|a| a.value) })));
    out["right"] = json!(guessers().filter(|p| p.right).count());
    if g.phase == Phase::Ergebnis {
        return out;
    }
    out["victims"] = json!(g.victims);
    if g.phase == Phase::Prost {
        out["glasses"] = glasses(g);
    }
    if let Some(v) = g.victim().filter(|_| g.phase == Phase::Strafe) {
        out["victim"] = json!({ "id": v.id, "name": v.name, "alcohol": v.alcohol, "choice": g.choice, "failed": g.failed, "passed_by": g.passed_by.and_then(|id| g.player(id)).map(|p| &p.name) });
        if g.is_voting() {
            let yes = g.votes.iter().filter(|v| v.1).count();
            out["votes"] = json!({ "yes": yes, "no": g.votes.len() - yes, "verdict": g.verdict() });
        }
    }
    out
}
