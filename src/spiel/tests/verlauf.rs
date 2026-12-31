//! Zurück und wieder vor: Nichts zählt doppelt, nichts Geschriebenes geht verloren.

use super::{super::*, call, raw, Phone};
use bauhaus_kit::testing::config;
use logik::{Draft, Penalty, Phase, Rules};
use serde_json::json;

const NAMES: [&str; 4] = ["t1", "t2", "t3", "t4"];

fn put(spiele: &Spiele, code: &str, rules: Rules) {
    let cats = (0..4).map(|i| logik::Category { title: format!("K{i}"), hint: String::new(), question: None }).collect();
    let mut g = Game::new(code.into(), 1, cats, vec![(Penalty::Wahrheit, "W".into()), (Penalty::Pflicht, "P".into()), (Penalty::Ersatz, "E".into())]);
    g.headlines = (0..6).map(|i| format!("Schlagzeile {i}")).collect();
    for (i, t) in NAMES.iter().enumerate() {
        g.join((*t).into(), &format!("Spieler {i}"), i != 3, 0).unwrap();
    }
    g.set_rules(rules).unwrap();
    spiele.lock().insert(code.into(), Entry::new(g, true, now(), now()));
}

fn state(spiele: &Spiele, code: &str) -> Game {
    spiele.game(code).unwrap()
}

fn next(spiele: &Spiele, code: &str) {
    spiele.forward(code, |g| g.next(g.step, now())).unwrap();
}

fn back(spiele: &Spiele, code: &str) -> AppResult<()> {
    let step = state(spiele, code).step;
    spiele.back(code, step, |_| Ok(()))
}

fn write(spiele: &Spiele, code: &str) {
    for t in NAMES {
        let slots = state(spiele, code).by_token(t).unwrap().tasks.len();
        spiele.change(code, |g| {
            for slot in 0..slots {
                g.write_question(t, slot, Draft { title: format!("{t} fragt {slot}"), options: ["a", "b", "c"].map(String::from).to_vec(), ..Draft::default() })?;
            }
            g.write_penalty(t, "Warum?", "Hüpf")?;
            let p = g.by_token_mut(t).unwrap();
            if let Some(h) = p.headline.as_mut() { h.image = Some(format!("{t}.jpg")); }
            Ok(())
        }).unwrap();
    }
}

/// Gleich bis auf die Schrittzahl, die immer weiterzählt.
fn same(a: &Game, b: &Game) -> bool {
    let plain = |g: &Game| {
        let mut g = g.clone();
        g.step = 0;
        g.proofs.iter_mut().for_each(|p| p.step = 0);
        g
    };
    !plain(a).differs(&plain(b))
}

/// Jemand tut, was in dieser Phase zu tun ist.
fn act(spiele: &Spiele, code: &str) {
    let g = state(spiele, code);
    let at = g.opens_at + 2_000;
    match g.phase {
        Phase::Schreiben => write(spiele, code),
        Phase::Wette => for t in NAMES { let _ = spiele.change(code, |g| g.bet(t, g.step, 0, at)); },
        Phase::Frage => for (i, t) in NAMES.iter().enumerate().take(3) { let _ = spiele.change(code, |g| g.answer(t, g.step, i as i64, at)); },
        Phase::Schlagzeile => for t in &NAMES[..2] { let _ = spiele.change(code, |g| g.vote(t, g.step, false)); },
        Phase::Strafe if g.choice.is_none() => {
            let kind = if g.index.is_multiple_of(2) { Penalty::Trinken } else { Penalty::Pflicht };
            spiele.change(code, |g| g.choose(g.step, kind)).unwrap();
            if kind == Penalty::Pflicht {
                spiele.change(code, |g| g.prove(g.step, format!("beweis{}.jpg", g.index))).unwrap();
            }
        }
        _ => {}
    }
}

#[tokio::test]
async fn ganzer_abend_zurueck_und_wieder_vor() {
    let (_, _, _, spiele) = crate::build(config("verlauf")).await.unwrap();
    let rules = Rules { rounds: 3, per_player: 2, losers: 2, vote: false, surprises: 3, bets: 2, teams: 2, proofs: true, partners: true, joker: true, headlines: true, ..Rules::default() };
    put(&spiele, "ABCD", rules);
    let mut seen = Vec::new();
    for _ in 0..500 {
        let open = state(&spiele, "ABCD");
        act(&spiele, "ABCD");
        // Eine gewählte Strafe ist ein eigener Schritt.
        if open.moment() != state(&spiele, "ABCD").moment() { seen.push(open); }
        let g = state(&spiele, "ABCD");
        if g.phase == Phase::Ende { break; }
        // Bis zu vier Schritte zurück: jedes Mal genau der Stand von damals.
        let deep = seen.len().min(4);
        for old in seen.iter().rev().take(deep) {
            back(&spiele, "ABCD").unwrap();
            let now = state(&spiele, "ABCD");
            assert!(same(old, &now), "zurück zu {:?}", old.phase);
            assert!(now.step > g.step, "die Schrittzahl steigt");
            assert_eq!(now.paused.is_some(), matches!(now.phase, Phase::Wette | Phase::Frage | Phase::Tippen | Phase::Schlagzeile), "{:?}", now.phase);
        }
        for _ in 0..deep {
            spiele.change("ABCD", |g| { g.resume(now()); Ok(()) }).unwrap();
            next(&spiele, "ABCD");
        }
        let again = state(&spiele, "ABCD");
        assert!(same(&g, &again), "wieder vor zu {:?}", g.phase);
        assert!(again.paused.is_none());
        next(&spiele, "ABCD");
        // Vor dem Start gilt das Geschriebene weiter, dafür gibt es einen eigenen Test.
        if g.phase != Phase::Lobby && g.phase != Phase::Erklaerung && g.phase != Phase::Teams { seen.push(g); }
    }
    let end = state(&spiele, "ABCD");
    assert_eq!(end.phase, Phase::Ende);
    back(&spiele, "ABCD").unwrap();
    assert_ne!(state(&spiele, "ABCD").phase, Phase::Ende);
    next(&spiele, "ABCD");
    assert_eq!(state(&spiele, "ABCD").recap, end.recap, "derselbe Rückblick");
}

fn plain() -> Rules {
    Rules { rounds: 2, per_player: 1, losers: 1, vote: false, surprises: 0, bets: 0, partners: false, headlines: false, ..Rules::default() }
}

#[tokio::test]
async fn vor_dem_start_bleibt_alles_geschriebene() {
    let (_, _, _, spiele) = crate::build(config("verlauf-start")).await.unwrap();
    put(&spiele, "ABCD", plain());
    assert!(back(&spiele, "ABCD").is_err(), "aus der Lobby geht es nirgends hin");
    next(&spiele, "ABCD");
    next(&spiele, "ABCD");
    assert_eq!(state(&spiele, "ABCD").phase, Phase::Schreiben);
    write(&spiele, "ABCD");
    let count = state(&spiele, "ABCD").question_count();
    back(&spiele, "ABCD").unwrap();
    back(&spiele, "ABCD").unwrap();
    let g = state(&spiele, "ABCD");
    assert_eq!((g.phase, g.question_count(), g.players.iter().all(|p| p.is_ready())), (Phase::Lobby, count, true));
    // Dazwischen kommt jemand dazu und die Regeln ändern sich.
    spiele.change("ABCD", |g| g.join("neu".into(), "Neu", true, 0)).unwrap();
    spiele.change("ABCD", |g| g.set_rules(Rules { seconds: 30, ..plain() })).unwrap();
    next(&spiele, "ABCD");
    next(&spiele, "ABCD");
    let g = state(&spiele, "ABCD");
    assert_eq!((g.phase, g.question_count(), g.rules.seconds, g.players.len()), (Phase::Schreiben, count, 30, 5));
    assert_eq!(g.by_token("neu").unwrap().tasks.len(), 1);
    // Nach dem Start noch einmal zum Schreiben.
    next(&spiele, "ABCD");
    assert_eq!(state(&spiele, "ABCD").phase, Phase::Kategorie);
    back(&spiele, "ABCD").unwrap();
    let g = state(&spiele, "ABCD");
    assert_eq!((g.phase, g.question_count(), g.questions.len()), (Phase::Schreiben, count, 0));
}

#[tokio::test]
async fn geaendertes_wird_neu_gewertet_und_neue_bleiben() {
    let (_, _, _, spiele) = crate::build(config("verlauf-neu")).await.unwrap();
    put(&spiele, "ABCD", plain());
    for _ in 0..2 { next(&spiele, "ABCD"); }
    write(&spiele, "ABCD");
    for _ in 0..2 { next(&spiele, "ABCD"); }
    let g = state(&spiele, "ABCD");
    assert_eq!(g.phase, Phase::Frage);
    let q = g.question().unwrap().clone();
    let who: Vec<&str> = NAMES.into_iter().filter(|t| g.by_token(t).unwrap().id != q.author).collect();
    let right = |t: &str| spiele.change("ABCD", |g| g.answer(t, g.step, q.correct as i64, g.opens_at + 1)).unwrap();
    right(who[0]);
    next(&spiele, "ABCD");
    let first = state(&spiele, "ABCD").by_token(who[0]).unwrap().score;
    // Neuer Name, neues Handy und ein neuer Gast ändern am Verlauf nichts Altes.
    spiele.change("ABCD", |g| g.join("neu".into(), "Neu", true, 0)).unwrap();
    spiele.change("ABCD", |g| g.rename("Neuer Name")).unwrap();
    spiele.change("ABCD", |g| g.take_seat(1, "t1-neu".into(), true)).unwrap();
    back(&spiele, "ABCD").unwrap();
    let g = state(&spiele, "ABCD");
    assert_eq!((g.phase, g.name.as_str(), g.players.len()), (Phase::Frage, "Neuer Name", 5));
    assert!(g.by_token("t1-neu").is_some() && g.by_token("neu").is_some());
    assert!(g.players.iter().all(|p| p.score == 0), "die Punkte sind zurückgenommen");
    assert!(g.ends_at - g.paused.unwrap().at >= 10_000, "es bleibt Zeit zum Antworten");
    // Weiterspielen, noch jemand antwortet: Es wird neu gewertet, aber nur einmal.
    let token = |t: &str| if t == "t1" { "t1-neu".to_string() } else { t.to_string() };
    spiele.change("ABCD", |g| { g.resume(now()); g.answer(&token(who[1]), g.step, q.correct as i64, g.opens_at + 1) }).unwrap();
    next(&spiele, "ABCD");
    let g = state(&spiele, "ABCD");
    assert_eq!(g.phase, Phase::Ergebnis);
    assert_eq!(g.by_token(&token(who[0])).unwrap().score, first);
    assert_eq!(g.by_token(&token(who[1])).unwrap().score, first);
    // Wer entfernt wurde, kommt nicht wieder.
    spiele.change("ABCD", |g| g.kick(5, now())).unwrap();
    assert!(back(&spiele, "ABCD").is_err());
}

#[tokio::test]
async fn zurueck_springt_nicht_von_selbst_wieder_vor() {
    let (_, _, _, spiele) = crate::build(config("verlauf-takt")).await.unwrap();
    put(&spiele, "ABCD", plain());
    for _ in 0..2 { next(&spiele, "ABCD"); }
    write(&spiele, "ABCD");
    for _ in 0..2 { next(&spiele, "ABCD"); }
    let late = state(&spiele, "ABCD").ends_at + 1;
    spiele.tick(late).await.unwrap();
    assert_eq!(state(&spiele, "ABCD").phase, Phase::Ergebnis);
    back(&spiele, "ABCD").unwrap();
    spiele.tick(late + 60_000).await.unwrap();
    assert_eq!(state(&spiele, "ABCD").phase, Phase::Frage);
    // Ein zweiter Druck auf denselben Knopf zählt nicht.
    let step = state(&spiele, "ABCD").step;
    spiele.back("ABCD", step - 1, |_| Ok(())).unwrap();
    assert_eq!(state(&spiele, "ABCD").step, step);
}

#[tokio::test]
async fn admin_handy_kann_alles_im_spiel_und_nur_es() {
    let (_, app, _, spiele) = crate::build(config("verlauf-handy")).await.unwrap();
    call(&app, "alice", "POST", "/api/spiel", Some(json!({}))).await;
    let code = spiele.code_of(1).unwrap();
    let (a, b) = (Phone::join(&app, &spiele, &code, "Anna").await, Phone::join(&app, &spiele, &code, "Ben").await);
    let paths = [("PUT", "/name", json!({ "name": "Neu" })), ("PUT", "/pin", json!({ "pin": "1234" })), ("PUT", "/countdown", json!({ "at": null })), ("POST", "/pause", json!({ "on": true })), ("POST", "/pause", json!({ "on": false })), ("PUT", "/farbe", json!({ "color": "#112233" })), ("POST", "/spieler/2/frei", json!({})), ("DELETE", "/spieler/2", json!({}))];
    for (method, path, body) in &paths {
        assert_eq!(raw(&app, &a.cookie, method, &format!("/mit/api/leitung{path}"), Some(body.clone())).await.0, 409, "ohne Rolle: {path}");
    }
    assert_eq!(raw(&app, &a.cookie, "DELETE", "/mit/api/leitung", None).await.0, 409);
    assert_eq!(raw(&app, "", "GET", "/mit/api/leitung", None).await.0, 404);
    assert_eq!(a.post(&app, "/mit/api/schritt-zurueck", json!({ "step": 0 })).await, 409);
    call(&app, "alice", "PUT", "/api/spiel/admin", Some(json!({ "id": 1 }))).await;
    assert_eq!(b.post(&app, "/mit/api/leitung/pause", json!({ "on": true })).await, 409, "nur das Admin-Handy");
    for (method, path, body) in &paths {
        let (status, answer) = raw(&app, &a.cookie, method, &format!("/mit/api/leitung{path}"), Some(body.clone())).await;
        assert_eq!(status, 204, "{path}: {answer}");
    }
    let (_, seen) = raw(&app, &a.cookie, "GET", "/mit/api/leitung", None).await;
    assert_eq!((&seen["name"], &seen["pin"], seen["players"].as_array().unwrap().len()), (&json!("Neu"), &json!("1234"), 1));
    // Zurück vom Handy: Solange ein Bildschirm offen ist, blättert er die Regeln selbst.
    Phone::join(&app, &spiele, &code, "Cem").await;
    let step = || state(&spiele, &code).step;
    assert_eq!(a.post(&app, "/mit/api/admin", json!({ "step": step(), "tun": "weiter", "paused": false })).await, 204);
    let screen = spiele.connect(&code, "");
    assert_eq!(a.post(&app, "/mit/api/schritt-zurueck", json!({ "step": step() })).await, 204);
    assert_eq!((state(&spiele, &code).phase, state(&spiele, &code).remote.pulled), (Phase::Erklaerung, 1));
    drop(screen);
    spiele.change(&code, |g| { g.remote.screens = 0; Ok(()) }).unwrap();
    assert_eq!(a.post(&app, "/mit/api/schritt-zurueck", json!({ "step": step() })).await, 204);
    assert_eq!(state(&spiele, &code).phase, Phase::Lobby);
    // Beenden legt das Quiz ins Archiv der Spielleitung.
    assert_eq!(raw(&app, &a.cookie, "DELETE", "/mit/api/leitung", None).await.0, 204);
    assert_eq!(spiele.code_of(1), None);
    let (_, kept) = call(&app, "alice", "GET", "/api/archiv", None).await;
    assert!(kept.to_string().contains("Neu"), "{kept}");
}

/// Wer schon Karten hat, bekommt die entspannten Aufgaben auch dort. Eigene bleiben, wie sie sind.
#[tokio::test]
async fn kleine_aufgaben_werden_beim_start_entspannter() {
    let (kit, app, _, _) = crate::build(config("entspannt")).await.unwrap();
    call(&app, "alice", "GET", "/api/karten", None).await;
    sqlx::query("UPDATE cards SET title = 'Mach zehn Kniebeugen.' WHERE title = 'Streck dich einmal kurz.'").execute(&kit.db).await.unwrap();
    sqlx::query("UPDATE cards SET title = 'Meine eigene Aufgabe' WHERE title = 'Zwinker jemandem zu.'").execute(&kit.db).await.unwrap();
    Spiele::load(kit.clone()).await.unwrap();
    let titles: Vec<String> = sqlx::query_scalar("SELECT title FROM cards WHERE kind = 'ersatz'").fetch_all(&kit.db).await.unwrap();
    assert_eq!(titles.len(), 20);
    assert!(titles.iter().any(|t| t == "Meine eigene Aufgabe") && !titles.iter().any(|t| crate::karten::relaxed().contains_key(t)));
}
