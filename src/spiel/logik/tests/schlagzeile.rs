//! Schlagzeilen mit Foto, und Fragen mit zwei bis vier Antworten, von denen mehrere richtig sein können.

use super::*;

/// Vier Leute mit je einer Frage und einem Foto.
fn with_photos() -> Game {
    let mut g = lobby(4);
    g.headlines = ["Eins", "Zwei", "Drei", "Vier: {Name}", "Fünf"].map(String::from).to_vec();
    g.set_rules(Rules { rounds: 1, per_player: 1, vote: false, surprises: 0, partners: false, bets: 0, ..Rules::default() }).unwrap();
    explain(&mut g);
    write_all(&mut g);
    assert!(!g.players[0].is_ready(), "das Foto fehlt noch");
    for i in 1..=4 {
        let (token, photo) = (format!("t{i}"), format!("foto{i}"));
        assert!(g.write_headline(&token, photo.clone(), "").is_err(), "nur eigene Fotos");
        g.by_token_mut(&token).unwrap().uploads.push(photo.clone());
        g.write_headline(&token, photo, "  So war   das ").unwrap();
    }
    assert!(g.players.iter().all(Player::is_ready));
    g
}

fn to_photo(g: &mut Game) -> u32 {
    while g.phase != Phase::Schlagzeile { step(g, 0); }
    g.spotlight.unwrap()
}

/// Alle anderen stimmen ab, `up` davon hoch.
fn judge(g: &mut Game, up: usize) {
    for (i, t) in others(g).iter().enumerate() { g.vote(t, g.step, i < up).unwrap(); }
}

fn others(g: &Game) -> Vec<String> {
    g.players.iter().filter(|p| Some(p.id) != g.spotlight).map(|p| p.token.clone()).collect()
}

#[test]
fn jeder_bekommt_eine_andere_schlagzeile_und_darf_tauschen() {
    let mut g = with_photos();
    let title = |g: &Game, i: usize| g.players[i].headline.as_ref().unwrap().title.clone();
    let mut all: Vec<_> = (0..4).map(|i| title(&g, i)).collect();
    let spare = g.headlines.iter().find(|h| !all.contains(h)).unwrap().clone();
    all.sort();
    all.dedup();
    assert_eq!(all.len(), 4);
    let new = g.redraw_headline("t1").unwrap();
    assert_eq!((title(&g, 0), new), (spare.clone(), spare.replace("{Name}", "Spieler 1")), "die einzige freie");
    let h = g.players[0].headline.as_ref().unwrap();
    assert_eq!((h.image.as_deref(), h.text.as_str()), (Some("foto1"), "So war das"), "das Foto bleibt");
    // Ohne Schlagzeilen zählt das fehlende Foto nicht.
    let mut g = lobby(2);
    g.headlines = vec!["Eins".into()];
    g.set_rules(Rules { headlines: false, ..Rules::default() }).unwrap();
    explain(&mut g);
    write_all(&mut g);
    assert!(g.players.iter().all(|p| p.is_ready() && p.headline.is_none()));
}

#[test]
fn wer_schon_fertig_war_bekommt_nachtraeglich_eine() {
    let mut g = lobby(3);
    let pool = || vec!["Eins".to_string(), "Zwei".into()];
    assert!(!g.hand_out_headlines(pool()), "aus der Lobby ohne Vorabschreiben noch nicht");
    g.set_rules(Rules { early: true, per_player: 1, ..Rules::default() }).unwrap();
    for p in &mut g.players { p.headline = None; }
    write_all(&mut g);
    let tasks = |g: &Game| g.players.iter().map(|p| serde_json::to_string(&(&p.tasks, &p.truth, &p.dare)).unwrap()).collect::<Vec<_>>();
    let before = tasks(&g);
    assert!(g.players.iter().all(Player::is_ready));
    assert!(g.hand_out_headlines(pool()));
    assert!(g.players.iter().all(|p| p.headline.is_some() && !p.is_ready()));
    assert_eq!(tasks(&g), before);
    assert!(!g.hand_out_headlines(pool()), "nur einmal");
    // Ohne ein einziges Foto geht das Spiel trotzdem ganz normal.
    while g.phase != Phase::Ende { step(&mut g, 0); assert_ne!(g.phase, Phase::Schlagzeile); }
}

#[test]
fn fotos_kommen_ueber_den_abend_verteilt() {
    let mut g = with_photos();
    let mut order = String::new();
    while g.phase != Phase::Ende {
        match g.phase {
            Phase::Frage => order.push('F'),
            Phase::Schlagzeile => order.push('S'),
            _ => {}
        }
        step(&mut g, 0);
    }
    assert_eq!(order, "FSFSFSSF", "alle vier, und nie nach der letzten Frage");
    assert!(g.players.iter().all(|p| p.headline.as_ref().is_some_and(|h| h.played && h.points == 0) && p.score == 0), "ohne Stimmen passiert nichts");
    // Gibt es nur eine Frage, kommen alle danach.
    let mut g = with_photos();
    g.rules.questions = 1;
    while g.phase != Phase::Schlagzeile { step(&mut g, 0); }
    let shown = (0..).take_while(|_| { let on = g.phase == Phase::Schlagzeile; if on { step(&mut g, 0); step(&mut g, 0); } on }).count();
    assert_eq!(shown, 4);
}

#[test]
fn daumen_entscheiden_ueber_punkte_und_trinken() {
    // hoch von drei Stimmen, Punkte vorher und nachher, Schlucke
    for (up, before, after, sips) in [(2, 700, 1200, 0), (1, 700, 200, 2), (0, 300, 0, 2)] {
        let mut g = with_photos();
        let id = to_photo(&mut g);
        for p in &mut g.players { p.score = before; p.online = 1; }
        let own = g.player(id).unwrap().token.clone();
        assert!(g.vote(&own, g.step, true).is_err(), "nicht über sich selbst");
        assert!(g.vote(&others(&g)[0], g.step + 1, true).is_err());
        g.vote(&others(&g)[2], g.step, true).unwrap();
        assert!(!g.is_due(0));
        judge(&mut g, up);
        assert!(g.is_due(0), "alle haben abgestimmt, wer umentscheidet, zählt einmal");
        g.close(0);
        let p = g.player(id).unwrap();
        assert_eq!((g.phase, p.score, p.sips_now), (Phase::Daumen, after, sips));
        assert_eq!(p.headline.as_ref().map(|h| (h.up, h.down, h.points)), Some((up as u32, 3 - up as u32, i64::from(after) - i64::from(before))));
        assert_eq!(g.prizes().iter().any(|p| p.title == "Titelseite des Abends"), up == 2);
        step(&mut g, 0);
        assert!(g.players.iter().all(|p| p.sips_now == 0) && g.votes.is_empty());
    }
    // Gleichstand: trinken, aber keine Punkte weg. Ohne Alkohol eine kleine Aufgabe.
    let mut g = with_photos();
    let id = to_photo(&mut g);
    let p = g.player_mut(id).unwrap();
    // Vielleicht hat die Person bei der Frage davor schon getrunken.
    (p.score, p.alcohol, p.sips) = (700, false, 0);
    let who = others(&g);
    g.vote(&who[0], g.step, true).unwrap();
    g.vote(&who[1], g.step, false).unwrap();
    g.close(0);
    let p = g.player(id).unwrap();
    assert_eq!((p.score, p.sips, p.task_now.as_str()), (700, 0, "Kniebeugen"));
}

#[test]
fn wer_mitten_im_eigenen_foto_geht_haelt_nichts_auf() {
    let mut g = with_photos();
    let id = to_photo(&mut g);
    let at = g.step;
    g.kick(id, 0).unwrap();
    // Dafür kommt gleich ein anderes.
    assert!(g.step > at && g.on_stage().is_some_and(|(p, _)| p.id != id));
    step(&mut g, 0);
    step(&mut g, 0);
    assert!(g.phase == Phase::Frage && g.on_stage().is_none());
}

#[test]
fn zwei_bis_vier_antworten_und_mehrere_richtige() {
    let mut g = lobby(3);
    g.set_rules(Rules { rounds: 1, per_player: 1, vote: false, surprises: 0, partners: false, bets: 0, ..Rules::default() }).unwrap();
    explain(&mut g);
    let d = |n: usize, correct, also: &[usize]| Draft { title: "?".into(), options: ["a", "b", "c", "d", "e"][..n].iter().map(|o| o.to_string()).collect(), correct, also: also.to_vec(), ..Draft::default() };
    for bad in [d(1, 0, &[]), d(5, 0, &[]), d(2, 2, &[]), d(3, 0, &[3])] {
        assert!(g.write_question("t1", 0, bad).is_err());
    }
    g.write_question("t1", 0, d(2, 1, &[1])).unwrap();
    assert!(g.players[0].tasks[0].question.as_ref().unwrap().also.is_empty(), "doppelt markiert ist einmal");
    g.write_question("t1", 0, d(4, 2, &[0])).unwrap();
    while g.phase != Phase::Frage { step(&mut g, 0); }
    let q = g.question().unwrap().clone();
    let mut right: Vec<_> = q.corrects().iter().map(|i| q.options[*i].clone()).collect();
    right.sort();
    assert_eq!((right, q.is_multi()), (vec!["a".to_string(), "c".into()], true));
    let mask: i64 = q.corrects().iter().map(|i| 1 << i).sum();
    assert!(g.answer("t2", g.step, 0, 4_000).is_err() && g.answer("t2", g.step, 16, 4_000).is_err());
    g.answer("t2", g.step, mask, 4_000).unwrap();
    // Nur ein Teil des Richtigen ist falsch.
    g.answer("t3", g.step, 1 << q.correct, 4_000).unwrap();
    g.close(0);
    assert_eq!(["t2", "t3"].map(|t| g.by_token(t).unwrap().right), [true, false]);
}
