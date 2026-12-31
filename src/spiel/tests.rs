use axum::{body::Body, http::{header, Request}, Router};
use bauhaus_kit::testing::{call, config, send};
use serde_json::{json, Value};

use super::*;

mod verlauf;

/// Ein Handy: merkt sich nur sein Cookie, wie der Browser.
pub(super) struct Phone {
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
    assert_eq!(call(&app, "alice", "POST", "/api/spiel", Some(json!({}))).await.0, 200);
    let (_, now) = call(&app, "alice", "GET", "/api/spiel", None).await;
    let code = now["game"]["code"].as_str().unwrap().to_string();

    assert_eq!(raw(&app, "", "POST", "/mit/api/beitreten", Some(json!({ "code": "IIII", "name": "x", "alcohol": true }))).await.0, 400);
    let (a, b) = (Phone::join(&app, &spiele, &code, "Anna").await, Phone::join(&app, &spiele, &code, "Ben").await);
    assert_eq!(raw(&app, &a.cookie, "GET", "/mit/api/ich", None).await.1["code"], json!(code));
    assert_eq!(raw(&app, "quiz_mit=ABCD.falsch", "GET", "/mit/api/ich", None).await.1["code"], Value::Null);
    // Zweimal beitreten macht keinen zweiten Spieler.
    assert_eq!(a.post(&app, "/mit/api/beitreten", json!({ "code": code, "name": "Anna", "alcohol": true })).await, 204);
    assert_eq!(spiele.read(&code, |g| Some(g.players.len())), Some(2));

    // Der Name ist frei wählbar und steht auch da, bevor man beitritt.
    assert_eq!(call(&app, "alice", "PUT", "/api/spiel/name", Some(json!({ "name": "  Annas   Dreißigster " }))).await.0, 204);
    assert_eq!(call(&app, "alice", "PUT", "/api/spiel/name", Some(json!({ "name": "x".repeat(31) }))).await.0, 400);
    assert_eq!(call(&app, "bob", "PUT", "/api/spiel/name", Some(json!({ "name": "Bob" }))).await.0, 404);
    assert_eq!(raw(&app, "", "GET", &format!("/mit/api/regeln?code={code}"), None).await.1["name"], json!("Annas Dreißigster"));
    // Die Erklärung kennt die Regeln schon vor dem Beitreten, aber nur mit gültigem Code.
    assert_eq!(raw(&app, "", "GET", &format!("/mit/api/regeln?code={code}"), None).await.1["losers"], json!(2));
    assert_eq!(raw(&app, &a.cookie, "GET", "/mit/api/regeln?code=", None).await.1["losers"], json!(2));
    assert_eq!(raw(&app, "", "GET", "/mit/api/regeln?code=IIII", None).await.1, Value::Null);

    let rules = json!({ "rounds": 1, "per_player": 1, "questions": 0, "losers": 3, "sips": 1, "rest_sips": 1, "seconds": 20, "surprises": 0, "bets": 0, "headlines": false });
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
    let image = || spiele.read(&code, |g| Some((g.players[0].avatar, g.players[0].image.clone()))).unwrap();
    assert_eq!(image().1.as_deref(), Some(id.as_str()));
    let face = Request::builder().method("POST").uri("/mit/api/avatar").header(header::COOKIE, &phone.cookie).header(header::CONTENT_TYPE, "application/json").body(Body::from(r#"{"avatar":16}"#)).unwrap();
    assert_eq!(send(&app, face, "203.0.113.9").await.0, 204);
    assert_eq!(image(), (4, None), "ein Gesicht ersetzt das Foto");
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

#[tokio::test]
async fn schlagzeile_kommt_beim_update_auch_zu_allen_die_fertig_sind() {
    let state = include_str!("../../tests/staende/0.1.3-schreiben.json");
    let config = config("schlagzeile");
    let (kit, app, _, _) = crate::build(config.clone()).await.unwrap();
    call(&app, "alice", "GET", "/api/karten", None).await;
    sqlx::query("DELETE FROM cards WHERE kind = 'schlagzeile' AND title NOT LIKE 'Dieser Mann%'").execute(&kit.db).await.unwrap();
    sqlx::query("INSERT INTO games (code, user_id, state, updated_at) SELECT ?1 ->> 'code', id, ?1, ?2 FROM users").bind(state).bind(now()).execute(&kit.db).await.unwrap();
    kit.db.close().await;

    let (_, app, _, spiele) = crate::build(config.clone()).await.unwrap();
    let old: Value = serde_json::from_str(state).unwrap();
    let code = old["code"].as_str().unwrap();
    assert!(spiele.read(code, |g| Some(g.players.iter().all(|p| p.headline.as_ref().is_some_and(|h| h.title.starts_with("Dieser Mann")) && !p.is_ready()))).unwrap());
    let phone = Phone { cookie: format!("quiz_mit={code}.{}", old["players"][0]["token"].as_str().unwrap()) };
    // Der Vorrat gilt so, wie er gerade unter den Karten steht.
    assert_eq!(phone.post(&app, "/mit/api/schlagzeile/neu", json!({})).await, 409, "es gibt nur eine");
    assert_eq!(call(&app, "alice", "POST", "/api/karten", Some(json!({ "kind": "schlagzeile", "title": "{Name} tanzt auf dem Tisch" }))).await.0, 204);
    let (status, new) = raw(&app, &phone.cookie, "POST", "/mit/api/schlagzeile/neu", Some(json!({}))).await;
    let name = old["players"][0]["name"].as_str().unwrap();
    assert_eq!((status, new["title"].as_str().unwrap()), (200, format!("{name} tanzt auf dem Tisch").as_str()));
    assert_eq!(phone.post(&app, "/mit/api/schlagzeile", json!({ "image": "fremd" })).await, 400);
    // Die Zuteilung übersteht den nächsten Neustart.
    spiele.tick(now()).await.unwrap();
    let given = |s: &Spiele| s.read(code, |g| Some(g.players.iter().map(|p| p.headline.clone()).collect::<Vec<_>>())).unwrap();
    let before = given(&spiele);
    spiele.kit.db.close().await;
    let (_, _, _, spiele) = crate::build(config).await.unwrap();
    assert_eq!(given(&spiele), before);
}

/// Steht alles aus `old` auch in `new`? Neue Felder dürfen dazukommen.
fn missing(old: &Value, new: &Value, path: &str) -> Vec<String> {
    match (old, new) {
        (Value::Object(a), Value::Object(b)) => a.iter().flat_map(|(k, v)| missing(v, b.get(k).unwrap_or(&Value::Null), &format!("{path}.{k}"))).collect(),
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => a.iter().zip(b).enumerate().flat_map(|(i, (x, y))| missing(x, y, &format!("{path}[{i}]"))).collect(),
        _ if old == new => vec![],
        _ => vec![format!("{path}: {old} wurde {new}")],
    }
}

/// Echte Spielstände früherer Versionen. Ein Update darf nichts davon verlieren, auch keine geschriebene Frage.
#[tokio::test]
async fn alte_spielstaende_bleiben_vollstaendig() {
    for (name, dir, state) in [
        ("0.1.2-schreiben", "stand-schreiben", include_str!("../../tests/staende/0.1.2-schreiben.json")),
        ("0.1.2-frage", "stand-frage", include_str!("../../tests/staende/0.1.2-frage.json")),
        ("0.1.3-frage", "stand-frage-3", include_str!("../../tests/staende/0.1.3-frage.json")),
        ("0.1.3-schreiben", "stand-schreiben-3", include_str!("../../tests/staende/0.1.3-schreiben.json")),
    ] {
        let (kit, app, _, _) = crate::build(config(dir)).await.unwrap();
        call(&app, "alice", "GET", "/api/me", None).await;
        sqlx::query("INSERT INTO games (code, user_id, state, updated_at) SELECT json_extract(?1, '$.code'), id, ?1, ?2 FROM users").bind(state).bind(now()).execute(&kit.db).await.unwrap();
        let spiele = Spiele::load(kit.clone()).await.unwrap();
        // Nur die mitgelieferten kleinen Aufgaben sind seit 0.2.3 entspannter.
        let mut old: Value = serde_json::from_str(state).unwrap();
        for d in old["dares"].as_array_mut().unwrap() {
            if let Some(new) = crate::karten::relaxed().get(d["text"].as_str().unwrap()) { d["text"] = json!(new); }
        }
        let code = old["code"].as_str().unwrap();
        // Einmal ändern und speichern, wie es nach dem Update passiert.
        spiele.change(code, |_| Ok(())).unwrap();
        spiele.tick(0).await.unwrap();
        let (saved,): (String,) = sqlx::query_as("SELECT state FROM games").fetch_one(&kit.db).await.unwrap();
        assert_eq!(missing(&old, &serde_json::from_str(&saved).unwrap(), name), Vec::<String>::new());
        assert!(!saved.contains("Mach zehn Kniebeugen.") && saved.contains("Streck dich einmal kurz."), "{name}");
        assert!(saved.contains("Anna fragt mit Foto") && saved.contains("Ben lässt abstimmen") && saved.contains("Cem Pflicht"), "{name}");
        assert_eq!(spiele.pictures().len(), 1, "das Foto bleibt in Gebrauch");
        assert_eq!(spiele.read(code, |g| Some(g.name.clone())).as_deref(), Some("Silvesterquiz"), "der alte Name bleibt");
    }
}

#[tokio::test]
async fn unlesbarer_spielstand_haelt_den_start_an() {
    let (kit, app, _, _) = crate::build(config("unlesbar")).await.unwrap();
    call(&app, "alice", "GET", "/api/me", None).await;
    sqlx::query("INSERT INTO games (code, user_id, state, updated_at) SELECT 'ABCD', id, '{}', 0 FROM users").execute(&kit.db).await.unwrap();
    assert!(Spiele::load(kit.clone()).await.is_err());
    let (left,): (i64,) = sqlx::query_as("SELECT count(*) FROM games").fetch_one(&kit.db).await.unwrap();
    assert_eq!(left, 1);
}

#[tokio::test]
async fn mehrere_quizze_gleichzeitig() {
    let (_, app, _, spiele) = crate::build(config("mehrere")).await.unwrap();
    let mut codes = Vec::new();
    for name in ["Party", "Probe"] {
        let (status, body) = call(&app, "alice", "POST", "/api/spiel", Some(json!({ "name": name }))).await;
        assert_eq!(status, 200);
        codes.push(body["code"].as_str().unwrap().to_string());
    }
    let [party, trial] = [&codes[0], &codes[1]];
    let (_, all) = call(&app, "alice", "GET", "/api/spiel", None).await;
    assert_eq!((&all["game"], all["games"].as_array().unwrap().len()), (&Value::Null, 2));
    // Ohne Angabe passiert nichts, erst recht kein Beenden.
    assert_eq!(call(&app, "alice", "DELETE", "/api/spiel", None).await.0, 409);
    assert_eq!(call(&app, "bob", "DELETE", &format!("/api/spiel?code={party}"), None).await.0, 404);

    // Ein Handy sitzt in beiden, jeder Platz hat sein Cookie. Das erste ist noch eines von vor Version 0.2.
    let (a, b) = (Phone::join(&app, &spiele, party, "Anna").await, Phone::join(&app, &spiele, trial, "Test").await);
    let token = b.cookie.rsplit('.').next().unwrap();
    let both = Phone { cookie: format!("{}; quiz_mit_{trial}={trial}.{token}", a.cookie) };
    for code in [party, trial] {
        assert_eq!(raw(&app, &both.cookie, "GET", &format!("/mit/api/ich?code={code}"), None).await.1["code"], json!(code));
    }
    assert_eq!(both.post(&app, &format!("/mit/api/avatar?code={trial}"), json!({ "avatar": 7 })).await, 204);
    let face = |code: &str| spiele.read(code, |g| Some(g.players[0].avatar)).unwrap();
    assert_eq!((face(party), face(trial)), (0, 7));

    // Die Probe beenden lässt die Party in Ruhe, auch in der Datenbank.
    spiele.tick(now()).await.unwrap();
    assert_eq!(call(&app, "alice", "DELETE", &format!("/api/spiel?code={trial}"), None).await.0, 204);
    let left: Vec<String> = sqlx::query_scalar("SELECT code FROM games").fetch_all(&spiele.kit.db).await.unwrap();
    assert_eq!(&left, std::slice::from_ref(party));
    assert_eq!(call(&app, "alice", "GET", "/api/spiel", None).await.1["game"]["name"], json!("Party"));
}

/// Die Tabelle von vor Version 0.2 kannte nur ein Spiel je Nutzer.
#[tokio::test]
async fn offenes_spiel_zieht_in_die_neue_tabelle_um() {
    let (kit, app, _, _) = crate::build(config("umzug")).await.unwrap();
    call(&app, "alice", "GET", "/api/me", None).await;
    sqlx::raw_sql("DROP TABLE games; CREATE TABLE games (user_id INTEGER PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE, state TEXT NOT NULL, updated_at INTEGER NOT NULL) STRICT").execute(&kit.db).await.unwrap();
    let state = include_str!("../../tests/staende/0.1.3-schreiben.json");
    sqlx::query("INSERT INTO games (user_id, state, updated_at) SELECT id, ?, 7 FROM users").bind(state).execute(&kit.db).await.unwrap();
    sqlx::raw_sql(include_str!("../../migrations/0009_mehrere_spiele.sql")).execute(&kit.db).await.unwrap();
    let row: (String, String, i64) = sqlx::query_as("SELECT code, state, updated_at FROM games").fetch_one(&kit.db).await.unwrap();
    let old: Value = serde_json::from_str(state).unwrap();
    assert_eq!(row, (old["code"].as_str().unwrap().into(), state.into(), 7));
    assert_eq!(Spiele::load(kit).await.unwrap().codes_of(1).len(), 1);
}

#[tokio::test]
async fn familienquiz_ist_ohne_trinken_und_hat_eigene_texte() {
    let (_, app, _, spiele) = crate::build(config("anlass")).await.unwrap();
    assert_eq!(call(&app, "alice", "POST", "/api/spiel", Some(json!({ "occasion": "taufe" }))).await.0, 400);
    let (status, body) = call(&app, "alice", "POST", "/api/spiel", Some(json!({ "occasion": "familie", "midnight": 5 }))).await;
    assert_eq!(status, 200);
    let code = body["code"].as_str().unwrap();
    let family = crate::anlass::find("familie", crate::sprache::Lang::De).unwrap().unwrap();
    spiele.read(code, |g| {
        assert_eq!((g.name.as_str(), g.rules.dry, g.rules.seconds, g.rules.rounds, g.midnight), ("Familienquiz", true, 30, 10, None));
        assert!(g.categories[..10].iter().all(|c| family.titles().contains(&c.title)));
        assert_eq!(g.headlines, family.headlines);
        Some(())
    })
    .unwrap();
    // Die Auswahl gehört zum Anlass, das nächste Quiz ohne Anlass bleibt, wie es war.
    let titles = json!({ "categories": ["Familienurlaub"] });
    assert_eq!(call(&app, "alice", "PUT", &format!("/api/spiel/kategorien?code={code}"), Some(titles)).await.0, 204);
    let (_, cards) = call(&app, "alice", "GET", "/api/karten", None).await;
    assert_eq!(cards.as_array().unwrap().iter().filter(|c| c["kind"] == "kategorie" && c["chosen"] == true).count(), 10);
    assert!(!cards.to_string().contains("Familienurlaub"));
}

#[tokio::test]
async fn farbe_und_logo_gehoeren_zum_quiz() {
    let (_, app, _, spiele) = crate::build(config("farbe")).await.unwrap();
    let (_, body) = call(&app, "alice", "POST", "/api/spiel", Some(json!({}))).await;
    let code = body["code"].as_str().unwrap();
    for (color, status) in [("#1450B4", 204), ("rot", 400), ("#12345", 400), ("#äää", 400)] {
        assert_eq!(call(&app, "alice", "PUT", "/api/spiel/farbe", Some(json!({ "color": color }))).await.0, status, "{color}");
    }
    assert_eq!(call(&app, "bob", "PUT", &format!("/api/spiel/farbe?code={code}"), Some(json!({ "color": "" }))).await.0, 404);
    assert_eq!(raw(&app, "", "GET", &format!("/mit/api/regeln?code={code}"), None).await.1["color"], json!("#1450b4"));
    spiele.change(code, |g| { g.logo = Some("logo".into()); Ok(()) }).unwrap();
    assert!(spiele.pictures().contains("logo"), "die Nacht räumt es nicht weg");
    assert_eq!(call(&app, "alice", "DELETE", &format!("/api/spiel/logo?code={code}"), None).await.0, 204);
    assert!(!spiele.pictures().contains("logo"));
}

#[tokio::test]
async fn gespeicherte_fragen_gehoeren_nur_einem_nutzer() {
    let (kit, app, _, spiele) = crate::build(config("saetze")).await.unwrap();
    let (_, body) = call(&app, "alice", "POST", "/api/spiel", Some(json!({ "name": "Eins" }))).await;
    let code = body["code"].as_str().unwrap().to_string();
    let save = format!("/api/spiel/saetze?code={code}");
    assert_eq!(call(&app, "alice", "POST", &save, None).await.0, 409, "noch keine Frage");
    Phone::join(&app, &spiele, &code, "Anna").await;
    spiele.change(&code, |g| {
        let draft = serde_json::from_value(json!({ "title": "Alt?", "options": ["a", "b"], "correct": 0, "image": "foto" })).unwrap();
        g.players[0].tasks = vec![logik::Task { category: 0, question: Some(draft) }];
        Ok(())
    })
    .unwrap();
    assert_eq!(call(&app, "bob", "POST", &save, None).await.0, 404);
    assert_eq!(call(&app, "alice", "POST", &save, None).await.0, 204);
    let (_, sets) = call(&app, "alice", "GET", "/api/saetze", None).await;
    assert_eq!((&sets[0]["name"], &sets[0]["questions"]), (&json!("Eins"), &json!(1)));
    let id = sets[0]["id"].as_i64().unwrap();
    assert_eq!(call(&app, "alice", "DELETE", &format!("/api/spiel?code={code}"), None).await.0, 204);
    // Das Foto bleibt auch ohne Quiz aufgehoben.
    assert_eq!(saetze::images(&kit.db).await.unwrap(), ["foto"]);

    assert_eq!(call(&app, "bob", "GET", "/api/saetze", None).await.1, json!([]));
    assert_eq!(call(&app, "bob", "POST", "/api/spiel", Some(json!({}))).await.0, 200);
    assert_eq!(call(&app, "bob", "POST", "/api/spiel/vorrat", Some(json!({ "id": id }))).await.0, 404);
    assert_eq!(call(&app, "bob", "DELETE", &format!("/api/saetze/{id}"), None).await.0, 404);

    assert_eq!(call(&app, "alice", "POST", "/api/spiel", Some(json!({}))).await.0, 200);
    assert_eq!(call(&app, "alice", "POST", "/api/spiel/vorrat", Some(json!({ "id": id }))).await.0, 204);
    assert_eq!(call(&app, "alice", "DELETE", &format!("/api/saetze/{id}"), None).await.0, 204);
    assert!(spiele.pictures().contains("foto"), "im Quiz ist es weiter in Gebrauch");
    assert_eq!(call(&app, "alice", "DELETE", &format!("/api/spiel/vorrat/{id}"), None).await.0, 204);
    assert!(!spiele.pictures().contains("foto"));
}

#[tokio::test]
async fn ein_quiz_auf_englisch() {
    let (_, app, _, spiele) = crate::build(config("englisch")).await.unwrap();
    call(&app, "alice", "GET", "/api/karten", None).await;
    assert_eq!(call(&app, "alice", "POST", "/api/karten", Some(json!({ "kind": "kategorie", "title": "Our boat trip" }))).await.0, 204);
    let (_, offer) = call(&app, "alice", "GET", "/api/auswahl?lang=en", None).await;
    let categories = offer["categories"].as_array().unwrap();
    assert_eq!((categories.len(), categories.iter().filter(|c| c["chosen"] == true).count()), (22, 10));
    assert!(categories.contains(&json!({ "title": "Our boat trip", "chosen": false })), "selbst angelegte sind dabei");
    assert_eq!(offer["occasions"][1]["label"], json!("Birthday"));

    let (status, body) = call(&app, "alice", "POST", "/api/spiel", Some(json!({ "lang": "en", "occasion": "familie" }))).await;
    assert_eq!(status, 200);
    let code = body["code"].as_str().unwrap();
    assert_eq!(raw(&app, "", "GET", &format!("/mit/api/regeln?code={code}"), None).await.1["lang"], json!("en"));
    let state = spiele.read(code, |g| Some(serde_json::to_string(g).unwrap())).unwrap();
    assert!(state.contains("Family Quiz") && state.contains("Family holidays") && state.contains("Have a quick stretch.") && state.contains("Talk like a robot"));
    assert!(!["ä", "ö", "ü", "ß", " und ", " der "].iter().any(|de| state.contains(de)), "{state}");
    // Eine andere Auswahl ändert nichts an den deutschen Karten.
    assert_eq!(call(&app, "alice", "PUT", "/api/spiel/kategorien", Some(json!({ "categories": ["Red flags"] }))).await.0, 204);
    let (_, offer) = call(&app, "alice", "GET", "/api/auswahl", None).await;
    assert_eq!(offer["categories"].as_array().unwrap().iter().filter(|c| c["chosen"] == true).count(), 11);
}

#[tokio::test]
async fn beendetes_quiz_kommt_vollstaendig_zurueck() {
    let config = config("archiv");
    let (kit, app, _, _) = crate::build(config.clone()).await.unwrap();
    call(&app, "alice", "GET", "/api/me", None).await;
    let state = include_str!("../../tests/staende/0.1.3-frage.json");
    sqlx::query("INSERT INTO games (user_id, state, updated_at, code) SELECT id, ?1, ?2, json_extract(?1, '$.code') FROM users").bind(state).bind(now()).execute(&kit.db).await.unwrap();
    kit.db.close().await;
    let (kit, app, _, spiele) = crate::build(config).await.unwrap();
    let archive = || async { call(&app, "alice", "GET", "/api/archiv", None).await.1.as_array().unwrap().clone() };
    let code = spiele.code_of(1).unwrap();
    let photos = spiele.pictures();
    let before = serde_json::to_value(spiele.game(&code)).unwrap();
    let phone = Phone { cookie: format!("quiz_mit={code}.{}", before["players"][0]["token"].as_str().unwrap()) };

    // Beendet: weg vom Bildschirm, aber im Archiv, und die Fotos bleiben in Gebrauch.
    assert_eq!(call(&app, "alice", "DELETE", "/api/spiel", None).await.0, 204);
    assert!(spiele.game(&code).is_none() && raw(&app, &phone.cookie, "GET", "/mit/api/ich", None).await.1["code"].is_null());
    let rows = archive().await;
    assert_eq!((rows.len(), &rows[0]["kind"], &rows[0]["code"], &rows[0]["players"]), (1, &json!("beendet"), &json!(code), &json!(3)));
    assert!(photos.iter().all(|p| !p.is_empty()) && archiv::images(&kit.db).await.unwrap().into_iter().collect::<HashSet<_>>() == photos);
    let path = format!("/api/archiv/{}", rows[0]["id"]);
    // Nur der eigene Spielleiter kommt heran.
    assert_eq!(call(&app, "bob", "GET", "/api/archiv", None).await.1, json!([]));
    assert_eq!(call(&app, "bob", "POST", &format!("{path}/zurueck"), None).await.0, 404);
    assert_eq!(call(&app, "bob", "DELETE", &path, None).await.0, 404);

    // Inzwischen läuft ein anderes, das bleibt offen.
    let (_, body) = call(&app, "alice", "POST", "/api/spiel", Some(json!({ "name": "Neues" }))).await;
    let other = body["code"].as_str().unwrap().to_string();
    Phone::join(&app, &spiele, &other, "Dora").await;
    assert_eq!(call(&app, "alice", "POST", &format!("{path}/zurueck"), None).await.0, 200);
    let after = serde_json::to_value(spiele.game(&code)).unwrap();
    let mut lost = missing(&before, &after, "");
    lost.retain(|l| !l.starts_with(".paused"));
    assert_eq!(lost, Vec::<String>::new());
    assert!(after["paused"].is_object(), "eine offene Frage wartet in der Pause");
    assert!(spiele.game(&other).is_some());
    assert_eq!(raw(&app, &phone.cookie, "GET", "/mit/api/ich", None).await.1["code"], json!(code), "das alte Handy ist wieder drin");
    let rows = archive().await;
    assert_eq!(rows.len(), 1);
    assert_eq!(call(&app, "alice", "DELETE", &path, None).await.0, 204);
    assert_eq!(archive().await.len(), 0);
    spiele.end(&code).await.unwrap();
    assert_eq!(archive().await.len(), 1);
    // Mit dem Konto verschwindet auch sein Archiv.
    sqlx::query("DELETE FROM users WHERE username = 'alice'").execute(&kit.db).await.unwrap();
    assert!(archiv::images(&kit.db).await.unwrap().is_empty());
}

#[tokio::test]
async fn sichert_von_selbst_und_vor_allem_was_etwas_loescht() {
    let (kit, app, _, spiele) = crate::build(config("autosave")).await.unwrap();
    call(&app, "alice", "POST", "/api/spiel", Some(json!({}))).await;
    assert_eq!(call(&app, "alice", "POST", "/api/archiv", None).await.0, 409, "ohne Mitspieler nichts zu sichern");
    let code = spiele.code_of(1).unwrap();
    let (anna, _) = (Phone::join(&app, &spiele, &code, "Anna").await, Phone::join(&app, &spiele, &code, "Ben").await);
    Phone::join(&app, &spiele, &code, "Cem").await;
    let start = now();
    let notes = || async { sqlx::query_scalar::<_, String>("SELECT note FROM archive ORDER BY id").fetch_all(&kit.db).await.unwrap() };
    let touch = |at: i64| { spiele.change(&code, |_| Ok(())).unwrap(); spiele.tick(at) };
    touch(start).await.unwrap();
    assert!(notes().await.is_empty(), "erst nach zehn Minuten");
    touch(start + archiv::EVERY_MS + 1000).await.unwrap();
    spiele.tick(start + 5 * archiv::EVERY_MS).await.unwrap();
    assert_eq!(notes().await, ["Automatisch"], "ohne Änderung keine neue");

    assert_eq!(call(&app, "alice", "DELETE", "/api/spiel/spieler/2", None).await.0, 204);
    assert_eq!(call(&app, "alice", "DELETE", "/api/spiel/spieler/2", None).await.0, 404);
    assert_eq!(call(&app, "alice", "POST", "/api/spiel/weiter", Some(json!({ "step": 0 }))).await.0, 204);
    assert_eq!(call(&app, "alice", "POST", "/api/archiv", None).await.0, 204);
    spiele.tick(start + archiv::EVERY_MS + 2000).await.unwrap();
    assert_eq!(notes().await, ["Automatisch", "Von Hand gesichert", "Bevor Ben entfernt wurde", "Vor dem Start"]);

    // Zurück vor das Entfernen: Ben ist wieder da, Annas Handy bleibt verbunden und sieht einen neuen Schritt.
    let online = spiele.connect(&code, anna.cookie.rsplit('.').next().unwrap());
    let id: i64 = sqlx::query_scalar("SELECT id FROM archive WHERE note LIKE 'Bevor%'").fetch_one(&kit.db).await.unwrap();
    let step = spiele.read(&code, |g| Some(g.step)).unwrap();
    assert_eq!(call(&app, "alice", "POST", &format!("/api/archiv/{id}/zurueck"), None).await.0, 200);
    let now_is = spiele.game(&code).unwrap();
    assert_eq!((now_is.players.len(), now_is.phase, now_is.players[0].online), (3, logik::Phase::Lobby, 1));
    assert!(now_is.step > step && now_is.paused.is_none());
    assert_eq!(notes().await.last().unwrap(), "Vor dem Zurückholen");
    drop(online);

    // Viele automatische werden ausgedünnt, die von Hand bleibt.
    for i in 0..80 { touch(start + (i + 10) * archiv::EVERY_MS).await.unwrap(); }
    let count = |kind: &'static str| sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM archive WHERE kind = ?").bind(kind).fetch_one(&kit.db);
    assert!((30..=32).contains(&count("auto").await.unwrap()));
    archiv::sweep(&kit.db, start + 60 * 24 * 60 * 60 * 1000).await.unwrap();
    assert_eq!((count("auto").await.unwrap(), count("hand").await.unwrap()), (0, 1));
    // Auch ein vergessenes Quiz geht nicht verloren.
    spiele.tick(now() + 2 * KEEP_MS).await.unwrap();
    assert_eq!((spiele.code_of(1), count("beendet").await.unwrap()), (None, 1));
}

#[tokio::test]
async fn aushang_nennt_nie_code_oder_pin() {
    let (_, app, _, spiele) = crate::build(config("aushang")).await.unwrap();
    call(&app, "alice", "POST", "/api/spiel", Some(json!({ "name": "<b>Annas</b> \"Quiz\"" }))).await;
    let code = spiele.code_of(1).unwrap();
    let list = || spiele.notices("https://quiz.example.org");
    let set = |user: &'static str, pin: &'static str| call(&app, user, "PUT", "/api/spiel/pin", Some(json!({ "pin": pin })));
    assert_eq!(list(), "", "ohne PIN steht nichts da");
    for wrong in ["123", "123456789", "12a4"] { assert_eq!(set("alice", wrong).await.0, 400); }
    assert_eq!(set("bob", "4711").await.0, 404, "fremdes Quiz");
    assert_eq!(set("alice", "4711").await.0, 204);
    let id = spiele.read(&code, |g| g.listed().map(|a| a.id.clone())).unwrap();
    let html = list();
    assert!(html.contains(&format!("https://quiz.example.org/mit/pin.html#{id}")) && html.contains("&lt;b&gt;Annas&lt;/b&gt; &quot;Quiz&quot;"), "{html}");
    assert!(!html.contains("<b>") && !html.contains(&code) && !html.contains("4711"), "{html}");

    let path = format!("/mit/api/aushang/{id}");
    let about = raw(&app, "", "GET", &path, None).await.1.to_string();
    assert!(!about.contains(&code) && !about.contains("4711"), "{about}");
    let enter = |pin: &'static str| raw(&app, "", "POST", &path, Some(json!({ "pin": pin })));
    assert_eq!(enter("4711").await.1["code"], json!(code));
    // Eine andere PIN ändert die Adresse in der Liste nicht.
    assert_eq!(set("alice", "0815").await.0, 204);
    assert_eq!(enter("0815").await.0, 200);
    for _ in 0..30 { assert_eq!(enter("4711").await.0, 400); }
    assert_eq!(enter("0815").await.0, 429, "raten lohnt sich nicht");
    // Zu Ende oder ohne PIN: weg aus der Liste.
    spiele.change(&code, |g| { g.phase = logik::Phase::Ende; Ok(()) }).unwrap();
    assert_eq!(list(), "");
    spiele.change(&code, |g| { g.phase = logik::Phase::Frage; Ok(()) }).unwrap();
    assert!(list().contains("Läuft"));
    assert_eq!(set("alice", "").await.0, 204);
    assert_eq!((list().as_str(), raw(&app, "", "GET", &path, None).await.0), ("", 404));
}
