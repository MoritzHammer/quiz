//! Trinkpartner, Wetten, Teams, Beweisfotos und Emojis.

use super::*;

#[test]
fn trinkpartner_trinken_zusammen() {
    let mut g = lobby(6);
    g.set_rules(Rules { rounds: 1, per_player: 1, vote: false, surprises: 0, bets: 0, losers: 1, ..Rules::default() }).unwrap();
    explain(&mut g);
    write_all(&mut g);
    step(&mut g, 0);
    assert_eq!((g.phase, g.pair.len()), (Phase::Partner, 2));
    step(&mut g, 0);
    step(&mut g, 0);
    // Nur einer der beiden liegt falsch und trinkt, der andere mit. Beide falsch heißt nicht doppelt.
    let author = g.question().unwrap().author;
    g.pair = g.players.iter().map(|p| p.id).filter(|id| *id != author).take(2).collect();
    let [a, b] = [g.pair[0], g.pair[1]];
    g.pour(a, 2);
    assert_eq!([a, b].map(|id| { let p = g.player(id).unwrap(); (p.sips, p.joined) }), [(2, false), (2, true)]);
    g.pour(b, 1);
    assert_eq!([a, b].map(|id| { let p = g.player(id).unwrap(); (p.sips, p.joined) }), [(2, false), (2, false)]);
    g.clear_glasses();
    // Auch wer bei der Strafe kneift, zieht den anderen mit.
    g.close(0);
    g.clear_glasses();
    g.victims = vec![a];
    to_penalties(&mut g, 0);
    g.choose(g.step, Penalty::Trinken).unwrap();
    step(&mut g, 0);
    assert_eq!((g.phase, g.player(b).unwrap().sips_now), (Phase::Prost, 2));
    g.kick(a, 0).unwrap();
    assert!(g.pair.is_empty() && g.mate(b).is_none());
}

#[test]
fn wetten_vor_der_letzten_frage_der_kategorie() {
    let mut g = playing(3, 1);
    g.rules.bets = 1;
    for p in &mut g.players { p.score = 300; p.online = 1; }
    g.close(0);
    while g.phase != Phase::Frage { step(&mut g, 0); }
    assert_eq!(g.index, 1, "vor der zweiten von drei Fragen wird nicht gewettet");
    g.close(0);
    while g.phase != Phase::Wette { step(&mut g, 0); }
    assert_eq!(g.index, 2);
    let who = guessers(&g);
    let author = g.players.iter().find(|p| !who.contains(&p.token)).unwrap().token.clone();
    assert!(g.bet(&author, g.step, 100, 0).is_err(), "eigene Frage");
    assert!(g.bet(&who[0], g.step, 500, 0).is_err(), "mehr als man hat");
    assert!(g.bet(&who[0], g.step, 99, 0).is_err());
    g.bet(&who[0], g.step, 250, 0).unwrap();
    assert!(g.bet(&who[0], g.step, 100, 0).is_err(), "nur einmal");
    assert!(!g.is_due(1_000));
    g.bet(&who[1], g.step, 100, 0).unwrap();
    assert!(g.is_due(1_000));
    g.close(1_000);
    assert_eq!((g.phase, g.opens_at), (Phase::Frage, 4_000));
    say(&mut g, &who[0], true, 4_000);
    g.close(0);
    let p = |i: usize| g.by_token(&who[i]).unwrap();
    assert_eq!((p(0).score, p(0).bet_sum), (300 + p(0).gained + 250, 250));
    assert_eq!((p(1).score, p(1).bet_sum), (200, -100));
    assert!(g.prizes().iter().any(|z| z.title == "Bester Riecher"));

    // Schätzfrage: Die bessere Hälfte gewinnt. Ohne Punkte gibt es keine Wette.
    let (mut g, who) = estimating();
    for p in &mut g.players { p.bet = Some(100); p.score = 100; }
    for (t, v) in who.iter().zip([100, 110, 200]) { g.answer(t, g.step, v, 4_000).unwrap(); }
    g.close(0);
    assert_eq!([0, 1, 2, 3].map(|i| g.by_token(&who[i]).unwrap().bet_won), [true, true, false, false]);
    let mut g = playing(3, 1);
    g.rules.bets = 2;
    g.begin_question(0);
    assert_eq!(g.phase, Phase::Frage);
}

#[test]
fn teams_sind_gleich_gross_und_das_schwaechste_trinkt() {
    let mut g = lobby(7);
    assert!(g.set_rules(Rules { teams: 1, ..Rules::default() }).is_err());
    g.set_rules(Rules { rounds: 2, per_player: 1, vote: false, surprises: 0, partners: false, bets: 0, teams: 3, ..Rules::default() }).unwrap();
    step(&mut g, 0);
    step(&mut g, 0);
    assert_eq!(g.phase, Phase::Teams);
    let size = |g: &Game, t: u8| g.players.iter().filter(|p| p.team == Some(t)).count();
    let mut sizes = [0, 1, 2].map(|t| size(&g, t));
    sizes.sort();
    assert_eq!(sizes, [2, 2, 3]);
    g.join("t8".into(), "Spät", true, 0).unwrap();
    g.join("t9".into(), "Später", true, 0).unwrap();
    assert_eq!([0, 1, 2].map(|t| size(&g, t)), [3, 3, 3]);
    step(&mut g, 0);
    write_all(&mut g);
    step(&mut g, 0);
    for p in &mut g.players { p.score = 100 * u32::from(p.team.unwrap()) + 100; }
    g.end_category();
    assert_eq!((g.team_losers(), g.teams()[0].id, g.teams()[0].score), (vec![0], 2, 300));
    assert!(g.players.iter().all(|p| p.sips_now == u32::from(p.team == Some(0))));
    step(&mut g, 0);
    assert!(g.team_losers().is_empty(), "neue Kategorie, alle wieder bei null");
    g.rules.prizes = false;
    assert_eq!(g.prizes().iter().map(|p| (p.title, p.who.len())).collect::<Vec<_>>(), [("Trinken noch einmal zusammen", 3), ("Siegerteam", 3)]);
}

#[test]
fn beweisfotos_werden_zur_diashow() {
    let mut g = playing(4, 1);
    g.close(0);
    to_penalties(&mut g, 0);
    g.choose(g.step, Penalty::Pflicht).unwrap();
    assert!(g.prove(g.step, "a".into()).is_err(), "nur wenn es eingestellt ist");
    step(&mut g, 0);
    g.rules.proofs = true;
    g.choose(g.step, Penalty::Pflicht).unwrap();
    let at = g.step;
    let name = g.victim().unwrap().name.clone();
    step(&mut g, 0);
    // Das Hochladen darf länger dauern als die Strafe.
    for i in ["a", "b", "c"] { g.prove(at, i.into()).unwrap(); }
    assert!(g.prove(at, "d".into()).is_err(), "drei reichen");
    assert!(g.images().any(|i| i == "a"));
    while g.phase != Phase::Diashow { step(&mut g, 0); }
    let slides: Vec<_> = g.slides().map(|(p, i)| (p.name.clone(), i.clone())).collect();
    assert_eq!(slides, ["a", "b", "c"].map(|i| (name.clone(), i.to_string())));
    step(&mut g, 0);
    assert_eq!(g.phase, Phase::Preise);
}

#[test]
fn emojis_mit_kurzer_pause() {
    let mut g = lobby(2);
    g.react("t1", 0, 10_000).unwrap();
    g.react("t1", 1, 10_100).unwrap();
    g.react("t2", 11, 10_100).unwrap();
    assert_eq!(g.reactions.iter().map(|r| (r.n, r.id, r.emoji)).collect::<Vec<_>>(), [(1, 1, 0), (2, 2, 11)]);
    assert!(g.react("t1", 12, 20_000).is_err());
    for i in 0..50 { g.react("t1", 0, 30_000 + i * 1_000).unwrap(); }
    assert_eq!((g.reactions.len(), g.reactions.last().unwrap().n), (20, 52));
    g.rules.reactions = false;
    assert!(g.react("t1", 0, 99_000).is_err());
}

#[test]
fn ohne_trinken_gibt_es_nur_kleine_aufgaben() {
    let mut g = playing(4, 1);
    g.rules.dry = true;
    g.rules.losers = 1;
    g.close(0);
    assert!(g.players.iter().all(|p| p.sips_now == 0 && !g.drinks(p)));
    assert_eq!(g.players.iter().filter(|p| !p.task_now.is_empty()).count(), 2, "zwei übrige Falschtipper");
    to_penalties(&mut g, 0);
    g.choose(g.step, Penalty::Trinken).unwrap();
    assert_eq!(g.choice.as_ref().unwrap().text, "Kniebeugen");
    for _ in 0..30 {
        g.happen(Event::Regel, 0);
        let text = g.house_rule.take().unwrap().text;
        assert!(!text.contains("trinkt") && !text.contains("Schluck"), "{text}");
    }
    g.rules.duels = false;
    g.rules.surprises = 1;
    for _ in 0..30 {
        g.surprise(0);
        assert_ne!(g.event, Some(Event::Runde));
    }
    while g.phase != Phase::Ende { step(&mut g, 0); }
    assert_eq!(g.players.iter().map(|p| p.sips).sum::<u32>(), 0);
}

#[test]
fn countdown_auf_jeden_moment() {
    let mut g = playing(2, 1);
    assert!(g.set_countdown(Some(1_000), "", 1_000).is_err(), "vorbei");
    assert!(g.set_countdown(Some(2_000), &"x".repeat(41), 1_000).is_err());
    g.set_countdown(Some(500_000), " Alles  Gute! ", 1_000).unwrap();
    assert_eq!(g.wish, "Alles Gute!");
    assert!(!g.count_down(400_000), "eine offene Frage geht vorher zu Ende");
    assert!(g.count_down(450_000));
    assert_eq!(g.paused.unwrap().until, Some(500_000));
    g.resume(501_000);
    g.set_countdown(None, "", 501_000).unwrap();
    assert!(!g.rules.midnight && !g.count_down(502_000));
}
