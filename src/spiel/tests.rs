use axum::{body::Body, http::{header, Request}, Router};
use bauhaus_kit::testing::{call, config, send};
use serde_json::{json, Value};

use super::*;

/// Ein Handy: merkt sich nur sein Cookie, wie der Browser.
struct Phone {
    cookie: String,
}

async fn raw(app: &Router, cookie: &str, method: &str, path: &str, body: Option<Value>) -> (u16, Value) {
    let req = Request::builder().method(method).uri(path).header(header::COOKIE, cookie).header(header::CONTENT_TYPE, "application/json");
    send(app, req.body(body.map_or_else(Body::empty, |b| Body::from(b.to_string()))).unwrap(), "203.0.113.9").await
}

impl Phone {
    async fn join(app: &Router, spiele: &Spiele, code: &str, name: &str) -> Self {
        let (status, body) = raw(app, "", "POST", "/mit/api/beitreten", Some(json!({ "code": code.to_lowercase(), "name": name, "alcohol": true }))).await;
        assert_eq!(status, 204, "{body}");
        let token = spiele.read(code, |g| g.players.last().map(|p| p.token.clone())).unwrap();
        Self { cookie: format!("anderes=1; quiz_mit={code}.{token}") }
    }

    async fn post(&self, app: &Router, path: &str, body: Value) -> u16 {
        raw(app, &self.cookie, "POST", path, Some(body)).await.0
    }
}

#[tokio::test]
async fn ein_abend_ueber_die_api() {
    let (_, app, _, spiele) = crate::build(config("abend")).await.unwrap();
    assert_eq!(call(&app, "alice", "POST", "/api/spiel", Some(json!({}))).await.0, 204);
    assert_eq!(call(&app, "alice", "POST", "/api/spiel", Some(json!({}))).await.0, 409, "läuft schon");
    let (_, now) = call(&app, "alice", "GET", "/api/spiel", None).await;
    let code = now["game"]["code"].as_str().unwrap().to_string();

    assert_eq!(raw(&app, "", "POST", "/mit/api/beitreten", Some(json!({ "code": "IIII", "name": "x", "alcohol": true }))).await.0, 400);
    let (a, b) = (Phone::join(&app, &spiele, &code, "Anna").await, Phone::join(&app, &spiele, &code, "Ben").await);
    assert_eq!(raw(&app, &a.cookie, "GET", "/mit/api/ich", None).await.1["code"], json!(code));
    assert_eq!(raw(&app, "quiz_mit=ABCD.falsch", "GET", "/mit/api/ich", None).await.1["code"], Value::Null);
    // Zweimal beitreten macht keinen zweiten Spieler.
    assert_eq!(a.post(&app, "/mit/api/beitreten", json!({ "code": code, "name": "Anna", "alcohol": true })).await, 204);
    assert_eq!(spiele.read(&code, |g| Some(g.players.len())), Some(2));

    let rules = json!({ "rounds": 1, "per_player": 1, "questions": 0, "losers": 3, "sips": 1, "rest_sips": 1, "seconds": 20, "surprises": 0, "bets": 0 });
    assert_eq!(call(&app, "alice", "PUT", "/api/spiel/regeln", Some(rules)).await.0, 204);
    let next = |step: u32| call(&app, "alice", "POST", "/api/spiel/weiter", Some(json!({ "step": step })));
    assert_eq!(next(0).await.0, 204);
    next(1).await;
    for p in [&a, &b] {
        assert_eq!(p.post(&app, "/mit/api/frage", json!({ "slot": 0, "title": "Wer?", "options": ["1", "2", "3", "4"], "correct": 2 })).await, 204);
        assert_eq!(p.post(&app, "/mit/api/strafen", json!({ "truth": "Warum?", "dare": "Hüpfen" })).await, 204);
    }
    next(2).await;
    next(3).await;
    assert_eq!(spiele.read(&code, |g| Some(g.phase)), Some(logik::Phase::Frage));
    // Lesezeit überspringen, dann läuft die Zeit im Takt ab.
    spiele.change(&code, |g| { g.opens_at = 0; g.ends_at = 1; Ok(()) }).unwrap();
    spiele.tick(super::now()).await.unwrap();
    assert_eq!(spiele.read(&code, |g| Some(g.phase)), Some(logik::Phase::Ergebnis));
    next(5).await;
    assert_eq!(spiele.read(&code, |g| Some(g.phase)), Some(logik::Phase::Strafe), "bei nur einem braucht es keine Auslosung");
    let victim = spiele.read(&code, |g| g.victim().map(|p| p.name.clone())).unwrap();
    let (loser, other) = if victim == "Anna" { (&a, &b) } else { (&b, &a) };
    assert_eq!(loser.post(&app, "/mit/api/erledigt", json!({ "step": 6 })).await, 409, "erst wählen");
    assert_eq!(other.post(&app, "/mit/api/strafe", json!({ "step": 6, "kind": "trinken" })).await, 409, "nicht dran");
    assert_eq!(loser.post(&app, "/mit/api/strafe", json!({ "step": 6, "kind": "pflicht" })).await, 204);
    assert_eq!(spiele.read(&code, |g| g.choice.clone()).unwrap().text, "Hüpfen");
    assert_eq!(loser.post(&app, "/mit/api/erledigt", json!({ "step": 6 })).await, 409, "erst urteilen die anderen");
    assert_eq!(loser.post(&app, "/mit/api/urteil", json!({ "step": 6, "ok": true })).await, 409);
    assert_eq!(other.post(&app, "/mit/api/urteil", json!({ "step": 6, "ok": true })).await, 204);
    assert_eq!(loser.post(&app, "/mit/api/erledigt", json!({ "step": 6 })).await, 204);
    // In der Pause wirkt kein Knopf.
    assert_eq!(call(&app, "alice", "POST", "/api/spiel/pause", Some(json!({ "on": true }))).await.0, 204);
    let step = spiele.read(&code, |g| Some(g.step)).unwrap();
    assert_eq!(next(step).await.0, 409);
    assert_eq!(call(&app, "alice", "POST", "/api/spiel/pause", Some(json!({ "on": false }))).await.0, 204);
    assert_eq!(spiele.read(&code, |g| Some((g.phase, g.index))), Some((logik::Phase::Frage, 1)));
}

#[tokio::test]
async fn neustart_mitten_im_spiel() {
    let config = config("neustart");
    let (kit, app, _, spiele) = crate::build(config.clone()).await.unwrap();
    call(&app, "alice", "POST", "/api/spiel", Some(json!({}))).await;
    let code = spiele.code_of(1).unwrap();
    let phone = Phone::join(&app, &spiele, &code, "Anna").await;
    spiele.tick(now()).await.unwrap();
    kit.db.close().await;

    let (_, app, _, spiele) = crate::build(config).await.unwrap();
    assert_eq!(raw(&app, &phone.cookie, "GET", "/mit/api/ich", None).await.1["code"], json!(code));
    // Nach zwei Wochen ist es weg, auch aus der Datenbank.
    spiele.tick(now() + KEEP_MS + 1).await.unwrap();
    assert_eq!(spiele.code_of(1), None);
    let left: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM games").fetch_one(&spiele.kit.db).await.unwrap();
    assert_eq!(left, 0);
}

#[tokio::test]
async fn jeder_steuert_nur_sein_spiel_und_konto_loeschen_raeumt_auf() {
    let (_, app, _, spiele) = crate::build(config("eigenes")).await.unwrap();
    call(&app, "alice", "POST", "/api/spiel", Some(json!({}))).await;
    let code = spiele.code_of(1).unwrap();
    Phone::join(&app, &spiele, &code, "Anna").await;
    assert_eq!(call(&app, "bob", "GET", "/api/spiel", None).await.1["game"], Value::Null);
    assert_eq!(call(&app, "bob", "POST", "/api/spiel/weiter", Some(json!({ "step": 0 }))).await.0, 404);
    assert_eq!(call(&app, "bob", "DELETE", "/api/spiel/spieler/1", None).await.0, 404);
    assert_eq!(call(&app, "bob", "GET", "/api/spiel/qr.svg", None).await.0, 404);
    // Ohne Anmeldung geht nur /mit.
    assert_eq!(raw(&app, "", "GET", "/api/spiel", None).await.0, 403);
    spiele.tick(now()).await.unwrap();
    assert_eq!(call(&app, "alice", "DELETE", "/api/me", Some(json!({ "username": "alice" }))).await.0, 204);
    assert_eq!(spiele.read(&code, |_| Some(())), None);
}

#[tokio::test]
async fn profilbild_nur_als_bild_und_nur_aus_laufenden_spielen() {
    let (kit, app, _, spiele) = crate::build(config("bild")).await.unwrap();
    call(&app, "alice", "POST", "/api/spiel", Some(json!({}))).await;
    let code = spiele.code_of(1).unwrap();
    let phone = Phone::join(&app, &spiele, &code, "Anna").await;
    let upload_to = |path: &'static str, kind: &'static str, body: Vec<u8>| {
        let req = Request::builder().method("POST").uri(path).header(header::COOKIE, &phone.cookie).header(header::CONTENT_TYPE, kind).body(Body::from(body)).unwrap();
        let app = app.clone();
        async move { send(&app, req, "203.0.113.9").await }
    };
    let upload = |kind, body| { let sent = upload_to("/mit/api/bild", kind, body); async move { sent.await.0 } };
    let png = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/web/icons/icon-192.png")).unwrap();
    assert_eq!(upload("image/png", b"<svg onload=alert(1)>".to_vec()).await, 400);
    assert_eq!(upload("text/plain", png.clone()).await, 400);
    let (status, photo) = upload_to("/mit/api/foto", "image/png", png.clone()).await;
    assert_eq!((status, &photo["image"]), (200, &json!(spiele.pictures().into_iter().next())));
    assert_eq!(upload("image/png", png).await, 204);
    let id = spiele.pictures().into_iter().next().unwrap();
    let guests = crate::guests_only(&kit, &spiele);
    assert_eq!(raw(&guests, "", "GET", &format!("/mit/bild/{id}"), None).await.0, 200);
    // Am Anschluss für Gäste gibt es keine Verwaltung, auch nicht für Angemeldete.
    assert_eq!(call(&guests, "alice", "GET", "/api/spiel", None).await.0, 404);
    call(&app, "alice", "DELETE", "/api/spiel", None).await;
    assert_eq!(raw(&app, "", "GET", &format!("/mit/bild/{id}"), None).await.0, 404);
}

#[tokio::test]
async fn leerer_akku_weiter_mit_einem_anderen_handy() {
    let (_, app, _, spiele) = crate::build(config("akku")).await.unwrap();
    call(&app, "alice", "POST", "/api/spiel", Some(json!({ "midnight": now() + 30_000 }))).await;
    let code = spiele.code_of(1).unwrap();
    let old = Phone::join(&app, &spiele, &code, "Anna").await;
    let connection = spiele.connect(&code, old.cookie.rsplit('.').next().unwrap());
    let seats = format!("/mit/api/plaetze?code={}", code.to_lowercase());
    assert_eq!(raw(&app, "", "GET", &seats, None).await.1[0]["online"], json!(true), "wer verbunden ist, wird auch angeboten");
    let back = json!({ "code": code, "id": 1 });
    assert_eq!(raw(&app, "", "POST", "/mit/api/zurueck", Some(back.clone())).await.0, 409);
    assert_eq!(call(&app, "bob", "POST", "/api/spiel/spieler/1/frei", None).await.0, 404);
    assert_eq!(call(&app, "alice", "POST", "/api/spiel/spieler/1/frei", None).await.0, 204);
    let seat = raw(&app, "", "GET", &seats, None).await.1[0].clone();
    assert_eq!((&seat["name"], &seat["online"]), (&json!("Anna"), &json!(false)));
    assert_eq!(raw(&app, "", "POST", "/mit/api/zurueck", Some(back)).await.0, 204);
    drop(connection);
    assert_eq!(raw(&app, &old.cookie, "GET", "/mit/api/ich", None).await.1["code"], Value::Null, "das alte Handy ist draußen");
    assert_eq!(raw(&app, "", "GET", "/mit/api/plaetze?code=XXXX", None).await.1, json!([]));
    // Eine halbe Minute vor Mitternacht hält der Takt das Spiel von selbst an.
    spiele.tick(now()).await.unwrap();
    assert!(spiele.read(&code, |g| g.paused).unwrap().until.is_some());
}

#[tokio::test]
async fn kurzer_abriss_zaehlt_nicht_als_weg() {
    let (_, app, _, spiele) = crate::build(config("abriss")).await.unwrap();
    call(&app, "alice", "POST", "/api/spiel", Some(json!({}))).await;
    let code = spiele.code_of(1).unwrap();
    let phone = Phone::join(&app, &spiele, &code, "Anna").await;
    let token = phone.cookie.rsplit('.').next().unwrap();
    let online = || spiele.read(&code, |g| Some(g.players[0].online)).unwrap();
    drop(spiele.connect(&code, token));
    let again = spiele.connect(&code, token);
    tokio::time::sleep(GRACE * 2).await;
    assert_eq!(online(), 1, "gleich wieder da");
    drop(again);
    tokio::time::sleep(GRACE * 2).await;
    assert_eq!(online(), 0);
}

#[tokio::test]
async fn rueckblick_mit_link_ohne_anmeldung_und_nur_vom_besitzer_loeschbar() {
    let (_, app, _, spiele) = crate::build(config("rueckblick")).await.unwrap();
    call(&app, "alice", "POST", "/api/spiel", Some(json!({}))).await;
    let code = spiele.code_of(1).unwrap();
    Phone::join(&app, &spiele, &code, "Anna").await;
    spiele.change(&code, |g| {
        g.players[0].image = Some("foto".into());
        g.phase = logik::Phase::Preise;
        g.next(g.step, now())
    }).unwrap();
    let token = spiele.read(&code, |g| g.recap.clone()).unwrap();
    let path = format!("/mit/api/rueckblick/{token}");
    assert_eq!(raw(&app, "", "GET", &path, None).await.0, 404, "erst der Takt speichert");
    for _ in 0..2 { spiele.tick(now()).await.unwrap(); }
    call(&app, "alice", "DELETE", "/api/spiel", None).await;
    let (status, body) = raw(&app, "", "GET", &path, None).await;
    assert_eq!((status, &body["game"]["players"][0]["name"]), (200, &json!("Anna")), "bleibt, auch wenn das Spiel weg ist");
    assert!(rueckblick::has_image(&spiele.kit.db, "foto").await.unwrap());
    let mine = format!("/api/rueckblicke/{token}");
    assert_eq!(call(&app, "bob", "GET", "/api/rueckblicke", None).await.1, json!([]));
    assert_eq!(call(&app, "bob", "DELETE", &mine, None).await.0, 404);
    assert_eq!(call(&app, "alice", "GET", "/api/rueckblicke", None).await.1[0]["players"], json!(1));
    assert_eq!(call(&app, "alice", "DELETE", &mine, None).await.0, 204);
    assert_eq!(raw(&app, "", "GET", &path, None).await.0, 404);
}
