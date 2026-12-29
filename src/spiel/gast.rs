//! Die Mitspieler am Handy, ohne Anmeldung. Alles liegt unter `/mit`, getrennt von `/api` und `/ext`, damit am Proxy eine
//! klare Ausnahme genügt. Wer beitritt, bekommt einen zufälligen Schlüssel als Cookie und kann damit nur für sich spielen.
//!
//! Schreiben von fremden Seiten verhindern `SameSite` und der Zwang zu JSON (löst im Browser eine Rückfrage aus).

use std::{net::SocketAddr, time::Duration};

use axum::{
    body::Bytes,
    extract::{ConnectInfo, DefaultBodyLimit, Path, Query, Request, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Redirect, Response},
    routing::{get, post},
    Json, Router,
};
use bauhaus_kit::{limit::{client_ip, Limit}, AppError, AppResult};
use serde::Deserialize;
use serde_json::{json, Value};

use super::{logik::{Command, Draft, Game, Penalty, Phase, Player, AVATARS, STAKES}, new_token, now, Spiele};

const COOKIE: &str = "quiz_mit";
// Auf der Party hängen alle im selben WLAN und haben damit dieselbe Adresse: Die Grenzen gelten für 20 Handys zusammen.
const REQUESTS: Limit = Limit { name: "mit", max: 3000, window: Duration::from_secs(60) };
/// Fotos je Spieler für seine Fragen, verworfene mitgezählt.
const MAX_PHOTOS: usize = 20;
const JOINS: Limit = Limit { name: "mit-beitreten", max: 200, window: Duration::from_secs(600) };

pub fn routes(spiele: Spiele) -> Router {
    // Der Browser behält den Code hinter dem # beim Umleiten.
    let page = || async { Redirect::temporary("/mit/index.html") };
    Router::new()
        .route("/mit", get(page))
        .route("/mit/", get(page))
        .route("/mit/api/ich", get(me))
        .route("/mit/api/beitreten", post(join))
        .route("/mit/api/avatar", post(change_avatar))
        .route("/mit/api/regeln", get(rules))
        .route("/mit/api/plaetze", get(seats))
        .route("/mit/api/zurueck", post(come_back))
        .route("/mit/api/live", get(live))
        .route("/mit/api/antwort", post(answer))
        .route("/mit/api/frage", post(question))
        .route("/mit/api/strafen", post(penalties))
        .route("/mit/api/schlagzeile", post(headline))
        .route("/mit/api/schlagzeile/neu", post(redraw))
        .route("/mit/api/strafe", post(choose))
        .route("/mit/api/duell", post(tap))
        .route("/mit/api/joker", post(joker))
        .route("/mit/api/urteil", post(vote))
        .route("/mit/api/erledigt", post(done))
        .route("/mit/api/admin", post(remote))
        .route("/mit/api/spickzettel", get(peek))
        .route("/mit/api/wette", post(bet))
        .route("/mit/api/reaktion", post(react))
        .merge(super::freigabe::guest_routes())
        .layer(DefaultBodyLimit::max(4096))
        // Das Handy verkleinert das Foto vor dem Senden.
        .merge(Router::new().route("/mit/api/bild", post(upload)).route("/mit/api/foto", post(photo)).route("/mit/api/beweis/{step}", post(prove)).layer(DefaultBodyLimit::max(3 * 1024 * 1024)))
        .route("/mit/api/rueckblick/{token}", get(super::rueckblick::show))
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
    let token = new_token()?;
    spiele.change(&code, |g| g.join(token.clone(), &input.name, input.alcohol, input.avatar)).map_err(unknown_code)?;
    Ok(with_ticket(&headers, &code, &token))
}

fn unknown_code(err: AppError) -> AppError {
    match err {
        AppError::NotFound => AppError::bad("Diesen Code gibt es gerade nicht. Schau noch einmal auf den Bildschirm."),
        other => other,
    }
}

fn with_ticket(headers: &HeaderMap, code: &str, token: &str) -> Response {
    let secure = if is_https(headers) { "; Secure" } else { "" };
    let cookie = format!("{COOKIE}={code}.{token}; Path=/mit; Max-Age=1209600; HttpOnly; SameSite=Lax{secure}");
    (StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie)]).into_response()
}

#[derive(Deserialize)]
struct Code {
    code: String,
}

/// Alle, die mitspielen. Zum Wiedereinsteigen, etwa an einem anderen Tag, mit leerem Akku oder anderem Handy.
async fn seats(State(spiele): State<Spiele>, ConnectInfo(peer): ConnectInfo<SocketAddr>, headers: HeaderMap, Query(input): Query<Code>) -> AppResult<Json<Value>> {
    spiele.kit.limiter.hit(JOINS, Some(client_ip(&spiele.kit.config, peer, &headers)))?;
    let seats = spiele.read(&input.code.trim().to_uppercase(), |g| {
        Some(g.players.iter().map(|p| json!({ "id": p.id, "name": p.name, "avatar": p.avatar, "image": p.image, "online": p.online > 0 })).collect::<Vec<_>>())
    });
    Ok(Json(json!(seats.unwrap_or_default())))
}

/// Was die Erklärung am Handy braucht, auch vor dem Beitreten. Wer schon mitspielt, bekommt die Regeln seines Spiels.
async fn rules(State(spiele): State<Spiele>, ConnectInfo(peer): ConnectInfo<SocketAddr>, headers: HeaderMap, Query(input): Query<Code>) -> AppResult<Json<Value>> {
    let code = match signed_in(&spiele, &headers) {
        Ok((code, _)) if input.code.is_empty() || input.code.eq_ignore_ascii_case(&code) => code,
        _ => {
            spiele.kit.limiter.hit(JOINS, Some(client_ip(&spiele.kit.config, peer, &headers)))?;
            input.code.trim().to_uppercase()
        }
    };
    let rules = spiele.read(&code, |g| {
        let early = g.rules.early && matches!(g.phase, Phase::Lobby);
        Some(json!({ "name": g.name, "early": early, "polls": g.rules.polls, "headlines": g.rules.headlines, "losers": g.rules.losers, "rest_sips": g.rules.rest_sips }))
    });
    Ok(Json(json!(rules)))
}

#[derive(Deserialize)]
struct ComeBack {
    code: String,
    id: u32,
    /// Auch dann, wenn noch ein anderes Gerät verbunden ist.
    #[serde(default)]
    replace: bool,
}

async fn come_back(State(spiele): State<Spiele>, ConnectInfo(peer): ConnectInfo<SocketAddr>, headers: HeaderMap, Json(input): Json<ComeBack>) -> AppResult<Response> {
    spiele.kit.limiter.hit(JOINS, Some(client_ip(&spiele.kit.config, peer, &headers)))?;
    let (code, token) = (input.code.trim().to_uppercase(), new_token()?);
    spiele.change(&code, |g| g.take_seat(input.id, token.clone(), input.replace)).map_err(unknown_code)?;
    Ok(with_ticket(&headers, &code, &token))
}

/// Prüft und legt ein Foto ab. Das Kit erzeugt es neu und behält nie das Original.
async fn store(spiele: &Spiele, headers: &HeaderMap, body: Bytes) -> AppResult<String> {
    // Ein Bild von einer fremden Seite aus zu senden, ginge ohne Rückfrage nur mit einem einfachen Typ.
    if !headers.get(header::CONTENT_TYPE).is_some_and(|t| t.as_bytes().starts_with(b"image/")) {
        return Err(AppError::bad("Das ist kein Bild."));
    }
    spiele.images.store(body.to_vec()).await
}

/// Foto zu einer Frage. Erst mit der Frage gespeichert, sieht es jemand anderes.
async fn photo(State(spiele): State<Spiele>, headers: HeaderMap, body: Bytes) -> AppResult<Json<Value>> {
    let (code, token) = signed_in(&spiele, &headers)?;
    let full = || AppError::Conflict("Das waren genug Fotos für heute.".into());
    if spiele.read(&code, |g| g.by_token(&token).map(|p| p.uploads.len())).is_none_or(|n| n >= MAX_PHOTOS) {
        return Err(full());
    }
    let image = store(&spiele, &headers, body).await?;
    spiele.change(&code, |g| {
        let player = g.by_token_mut(&token).ok_or(AppError::NotFound)?;
        if player.uploads.len() >= MAX_PHOTOS {
            return Err(full());
        }
        if !player.uploads.contains(&image) {
            player.uploads.push(image.clone());
        }
        Ok(())
    })?;
    Ok(Json(json!({ "image": image })))
}

/// Eigenes Foto als Profilbild.
async fn upload(State(spiele): State<Spiele>, headers: HeaderMap, body: Bytes) -> AppResult<StatusCode> {
    let (code, token) = signed_in(&spiele, &headers)?;
    let image = store(&spiele, &headers, body).await?;
    spiele.change(&code, |g| {
        g.by_token_mut(&token).ok_or(AppError::NotFound)?.image = Some(image);
        Ok(())
    })?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Face {
    avatar: u8,
}

/// Anderes Gesicht. Es ersetzt auch ein eigenes Foto.
async fn change_avatar(State(spiele): State<Spiele>, headers: HeaderMap, Json(input): Json<Face>) -> AppResult<StatusCode> {
    let (code, token) = signed_in(&spiele, &headers)?;
    spiele.change(&code, |g| {
        let player = g.by_token_mut(&token).ok_or(AppError::NotFound)?;
        player.avatar = input.avatar % AVATARS;
        player.image = None;
        Ok(())
    })?;
    Ok(StatusCode::NO_CONTENT)
}

/// Beweisfoto von einer Pflicht. Machen darf es jeder.
async fn prove(State(spiele): State<Spiele>, headers: HeaderMap, Path(step): Path<u32>, body: Bytes) -> AppResult<StatusCode> {
    let (code, _) = signed_in(&spiele, &headers)?;
    spiele.read(&code, |g| Some(g.open_proof(step).map(|_| ()))).ok_or(AppError::NotFound)??;
    let image = store(&spiele, &headers, body).await?;
    spiele.change(&code, |g| g.prove(step, image))?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Bet {
    step: u32,
    stake: u32,
}

async fn bet(State(spiele): State<Spiele>, headers: HeaderMap, Json(input): Json<Bet>) -> AppResult<StatusCode> {
    let (code, token) = signed_in(&spiele, &headers)?;
    spiele.change(&code, |g| g.bet(&token, input.step, input.stake, now()))?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Emoji {
    emoji: u8,
}

async fn react(State(spiele): State<Spiele>, headers: HeaderMap, Json(input): Json<Emoji>) -> AppResult<StatusCode> {
    let (code, token) = signed_in(&spiele, &headers)?;
    spiele.flash(&code, |g| g.react(&token, input.emoji, now()))?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Size {
    gross: Option<String>,
}

/// Nur Fotos aus Spielen und Rückblicken. Der Name ist eine Prüfsumme und nicht zu erraten.
async fn picture(State(spiele): State<Spiele>, Path(id): Path<String>, Query(size): Query<Size>) -> AppResult<Response> {
    if !spiele.pictures().contains(&id) && !super::rueckblick::has_image(&spiele.kit.db, &id).await? {
        return Err(AppError::NotFound);
    }
    spiele.images.serve(&id, size.gross.is_none()).await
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
struct HeadlineInput {
    image: String,
    #[serde(default)]
    text: String,
}

async fn headline(State(spiele): State<Spiele>, headers: HeaderMap, Json(input): Json<HeadlineInput>) -> AppResult<StatusCode> {
    let (code, token) = signed_in(&spiele, &headers)?;
    spiele.change(&code, |g| g.write_headline(&token, input.image, &input.text))?;
    Ok(StatusCode::NO_CONTENT)
}

async fn redraw(State(spiele): State<Spiele>, headers: HeaderMap) -> AppResult<Json<Value>> {
    let (code, token) = signed_in(&spiele, &headers)?;
    spiele.refresh_headlines(&code).await?;
    let title = spiele.change(&code, |g| g.redraw_headline(&token))?;
    Ok(Json(json!({ "title": title })))
}

#[derive(Deserialize)]
struct AnswerInput {
    step: u32,
    value: i64,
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
struct Joker {
    step: u32,
    to: u32,
}

async fn joker(State(spiele): State<Spiele>, headers: HeaderMap, Json(input): Json<Joker>) -> AppResult<StatusCode> {
    let (code, token) = signed_in(&spiele, &headers)?;
    spiele.change(&code, |g| g.pass(&token, input.step, input.to))?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Taps {
    step: u32,
    taps: u32,
}

async fn tap(State(spiele): State<Spiele>, headers: HeaderMap, Json(input): Json<Taps>) -> AppResult<StatusCode> {
    let (code, token) = signed_in(&spiele, &headers)?;
    spiele.change(&code, |g| g.tap(&token, input.step, input.taps, now()))?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Vote {
    step: u32,
    ok: bool,
}

async fn vote(State(spiele): State<Spiele>, headers: HeaderMap, Json(input): Json<Vote>) -> AppResult<StatusCode> {
    let (code, token) = signed_in(&spiele, &headers)?;
    spiele.change(&code, |g| g.vote(&token, input.step, input.ok))?;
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
        if g.is_voting() && g.verdict().is_none() {
            return Err(AppError::Conflict("Erst urteilen die anderen.".into()));
        }
        g.next(input.step, now())
    })?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct RemoteInput {
    step: u32,
    #[serde(flatten)]
    command: Command,
}

/// Alles, was das Admin-Handy steuert.
async fn remote(State(spiele): State<Spiele>, headers: HeaderMap, Json(input): Json<RemoteInput>) -> AppResult<StatusCode> {
    let (code, token) = signed_in(&spiele, &headers)?;
    spiele.change(&code, |g| g.command(&token, input.step, input.command, now()))?;
    Ok(StatusCode::NO_CONTENT)
}

/// Was als Nächstes kommt, ohne die Lösung. Nur auf Wunsch und nur am Admin-Handy.
async fn peek(State(spiele): State<Spiele>, headers: HeaderMap) -> AppResult<Json<Value>> {
    let (code, token) = signed_in(&spiele, &headers)?;
    spiele.read(&code, |g| Some(g.check_admin(&token).map(|_| Json(g.cheat_sheet())))).ok_or(AppError::NotFound)?
}

/// Wer nicht (mehr) mitspielt, bekommt nur das Ereignis `weg`. Ein Fehlerstatus sähe im Browser aus wie ein Netzausfall.
async fn live(State(spiele): State<Spiele>, headers: HeaderMap) -> Response {
    let Ok((code, token)) = signed_in(&spiele, &headers) else { return spiele.live(String::new(), None, |_| None) };
    let online = spiele.connect(&code, &token);
    spiele.live(code, Some(online), move |g| g.by_token(&token).map(|p| view(g, p)))
}

fn face(p: &Player) -> Value {
    json!({ "id": p.id, "name": p.name, "avatar": p.avatar, "image": p.image })
}

/// Was ein Handy sieht: nur das Eigene, die Lösung erst, wenn die Frage geschlossen ist.
fn view(g: &Game, p: &Player) -> Value {
    let mut out = json!({
        "name": g.name, "phase": g.phase, "step": g.step, "opens_at": g.opens_at, "ends_at": g.ends_at, "water": g.water(), "double": g.is_double(), "paused": g.paused,
        "sips": g.sips(), "house_rule": g.house_rule, "recap": g.recap, "me": { "name": p.name, "avatar": p.avatar, "image": p.image, "alcohol": p.alcohol, "score": p.score, "rank": g.rank(p), "of": g.players.len(), "team": p.team },
        "admin": g.is_admin(p).then(|| json!({ "deal": g.can_deal(), "players": g.players.iter().filter(|o| o.id != p.id).map(face).collect::<Vec<_>>() })),
        "extra": g.remote.extra, "deal": g.remote.deal.as_ref().and_then(|d| d.for_player(p.id)), "reactions": g.rules.reactions, "mate": g.mate(p.id).and_then(|id| g.player(id)).map(|m| &m.name),
    });
    if matches!(g.phase, Phase::Daumen | Phase::Duellende | Phase::Prost | Phase::Rangliste) {
        out["me"]["sips_now"] = json!(p.sips_now);
        out["me"]["task_now"] = json!(p.task_now);
        out["me"]["joined"] = json!(p.joined);
    }
    if g.phase == Phase::Teams {
        out["mates"] = g.players.iter().filter(|o| o.team == p.team && o.id != p.id).map(|o| json!({ "name": o.name, "avatar": o.avatar, "image": o.image })).collect();
    }
    if g.is_writing() {
        out["estimates"] = json!(g.rules.estimates);
        out["polls"] = json!(g.rules.polls);
        out["rules"] = json!({ "losers": g.rules.losers, "sips": g.rules.sips, "rest_sips": g.rules.rest_sips });
        out["early"] = json!(g.phase == Phase::Lobby);
        out["tasks"] = p.tasks.iter().map(|t| {
            let c = &g.categories[t.category];
            json!({ "category": c.title, "hint": c.hint, "question": t.question, "fixed": c.fixed_question(&p.name), "price": c.is_about_prices() })
        }).collect();
        out["penalties"] = json!({ "truth": p.truth, "dare": p.dare });
        if let Some(h) = p.headline.as_ref().filter(|_| g.rules.headlines) {
            out["headline"] = json!({ "title": h.headline(&p.name), "image": h.image, "text": h.text });
        }
        out["ready"] = json!(p.is_ready());
        out["writers"] = g.players.iter().map(|o| json!({ "name": o.name, "avatar": o.avatar, "image": o.image, "ready": o.is_ready(), "me": o.id == p.id })).collect();
        return out;
    }
    if let Some(me) = g.duel.iter().find(|d| d.id == p.id) {
        out["duel"] = json!({ "taps": me.taps, "won": !g.duel_losers().contains(&p.id) });
    }
    if g.phase == Phase::Ereignis {
        out["event"] = json!(g.event);
    }
    if let Some((who, h)) = g.on_stage() {
        out["headline"] = json!({ "name": who.name, "avatar": who.avatar, "face": who.image, "title": h.headline(&who.name), "text": h.text, "image": h.image, "up": h.up, "down": h.down, "points": h.points, "mine": who.id == p.id });
        out["headline"]["vote"] = json!(g.votes.iter().find(|v| v.0 == p.id).map(|v| v.1));
        return out;
    }
    let Some(q) = g.question() else { return out };
    out["category"] = json!(g.categories[q.category].title);
    let mine = g.sits_out(p.id);
    // Ist der Autor inzwischen raus, bleibt sein Name.
    let author = g.player(q.author).map_or_else(|| json!({ "name": q.author_name, "avatar": 0 }), |a| json!({ "name": a.name, "avatar": a.avatar, "image": a.image }));
    match g.phase {
        Phase::Wette => {
            out["bet"] = json!({ "mine": mine, "stake": p.bet, "stakes": STAKES, "estimate": q.number.is_some(), "poll": q.poll });
        }
        Phase::Frage => {
            out["question"] = json!({ "title": q.title, "options": q.options, "image": q.image, "estimate": q.number.is_some(), "poll": q.poll, "multi": q.is_multi(), "unit": q.number.as_ref().map(|n| &n.unit), "mine": mine, "author": author });
            out["me"]["answer"] = json!(p.answer.map(|a| a.value));
            if q.poll {
                out["people"] = g.players.iter().filter(|o| o.id != p.id).map(|o| json!({ "id": o.id, "name": o.name, "avatar": o.avatar, "image": o.image })).collect();
            }
        }
        Phase::Ergebnis | Phase::Auslosung | Phase::Strafe | Phase::Prost => {
            out["question"] = json!({ "title": q.title, "solution": q.solution(), "number": q.number, "poll": q.poll, "elected": q.elected, "mine": mine, "author": author });
            out["me"]["right"] = json!(p.right);
            out["me"]["answer"] = json!(p.answer.map(|a| a.value));
            out["me"]["gained"] = json!(p.gained);
            if let Some(stake) = p.bet.filter(|s| *s > 0) {
                out["me"]["bet"] = json!({ "stake": stake, "won": p.bet_won });
            }
            if g.phase == Phase::Ergebnis {
                return out;
            }
            if g.phase == Phase::Prost {
                return out;
            }
            out["me"]["waiting"] = json!(g.victims.iter().position(|v| *v == p.id));
            if let Some(v) = g.victim().filter(|_| g.phase == Phase::Strafe) {
                out["victim"] = json!({ "name": v.name, "me": v.id == p.id, "choice": g.choice, "failed": g.failed });
                let passed_by = g.passed_by.and_then(|id| g.player(id));
                out["victim"]["passed_by"] = json!(passed_by.map(|p| &p.name));
                out["proof"] = json!(g.open_proof(g.step).is_ok());
                if g.is_voting() {
                    out["vote"] = json!({ "mine": g.votes.iter().find(|x| x.0 == p.id).map(|x| x.1), "verdict": g.verdict() });
                }
                if v.id == p.id && g.rules.joker && !p.joker_used && g.choice.is_none() {
                    // Zurück an den Absender geht nicht.
                    let others = g.players.iter().filter(|o| o.id != p.id && Some(o.id) != g.passed_by);
                    out["joker"] = others.map(|o| json!({ "id": o.id, "name": o.name, "avatar": o.avatar, "image": o.image })).collect();
                }
            }
        }
        _ => {}
    }
    out
}
