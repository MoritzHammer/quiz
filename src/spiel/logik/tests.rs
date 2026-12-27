use super::*;

fn lobby(players: usize) -> Game {
    let cats = (0..10).map(|i| Category { title: format!("K{i}"), hint: String::new() }).collect();
    let mut g = Game::new("ABCD".into(), 1, cats, vec![(Penalty::Wahrheit, "Vorrat W".into()), (Penalty::Pflicht, "Vorrat P".into())]);
    for i in 1..=players {
        g.join(format!("t{i}"), &format!("Spieler {i}"), true, 0).unwrap();
    }
    g
}

fn step(g: &mut Game, now: i64) {
    g.next(g.step, now).unwrap();
}

/// Aus der Lobby über die Erklärung in die Überlegungsphase.
fn explain(g: &mut Game) {
    step(g, 0);
    assert_eq!(g.phase, Phase::Erklaerung);
    step(g, 0);
}

fn write_all(g: &mut Game) {
    for i in 1..=g.players.len() {
        let token = format!("t{i}");
        for slot in 0..g.by_token(&token).unwrap().tasks.len() {
            let d = Draft { title: format!("Frage {i}/{slot}"), options: ["richtig", "b", "c", "d"].map(String::from).to_vec(), correct: 0 };
            g.write_question(&token, slot, d).unwrap();
        }
        g.write_penalty(&token, &format!("W{i}"), &format!("P{i}")).unwrap();
    }
}

/// Spiel mit einer Frage je Person, bei der ersten offenen Frage.
fn playing(players: usize, rounds: usize) -> Game {
    let mut g = lobby(players);
    g.set_rules(Rules { rounds, per_player: 1, seconds: 20, losers: 3, ..Rules::default() }).unwrap();
    explain(&mut g);
    write_all(&mut g);
    step(&mut g, 0);
    assert_eq!(g.phase, Phase::Kategorie);
    step(&mut g, 0);
    assert_eq!(g.phase, Phase::Frage);
    g
}

/// Schlüssel aller, die antworten dürfen.
fn guessers(g: &Game) -> Vec<String> {
    g.players.iter().filter(|p| p.id != g.question().unwrap().author).map(|p| p.token.clone()).collect()
}

fn say(g: &mut Game, token: &str, right: bool, at: i64) {
    let correct = g.question().unwrap().correct;
    g.answer(token, g.step, if right { correct } else { (correct + 1) % 4 }, at).unwrap();
}

#[test]
fn zwanzig_passen_hinein_der_einundzwanzigste_nicht() {
    let mut g = lobby(1);
    assert!(g.next(0, 0).is_err(), "allein geht es nicht");
    for i in 2..=MAX_PLAYERS {
        g.join(format!("t{i}"), &format!("P{i}"), false, 0).unwrap();
    }
    assert!(g.join("x".into(), "Zu viel", false, 0).is_err());
    g.kick(3, 0).unwrap();
    assert!(g.join("x".into(), " p5 ", false, 0).is_err());
    g.join("x".into(), "Doch   noch", false, 0).unwrap();
    assert_eq!(g.players.last().unwrap().name, "Doch noch");
}

#[test]
fn kategorien_sind_gleich_verteilt_und_je_spieler_verschieden() {
    for (players, per_player) in [(20, 3), (10, 3), (7, 2), (3, 5)] {
        let mut g = lobby(players);
        g.set_rules(Rules { per_player, ..Rules::default() }).unwrap();
        explain(&mut g);
        let mut load = [0; 10];
        for p in &g.players {
            let mut mine: Vec<_> = p.tasks.iter().map(|t| t.category).collect();
            mine.iter().for_each(|c| load[*c] += 1);
            mine.sort();
            mine.dedup();
            assert_eq!(mine.len(), per_player);
        }
        assert!(load.iter().max().unwrap() - load.iter().min().unwrap() <= 1, "{load:?}");
    }
    // Mehr Fragen je Person als Kategorien: dann eben nur so viele, wie es gibt.
    let mut g = lobby(2);
    g.set_rules(Rules { rounds: 2, per_player: 5, ..Rules::default() }).unwrap();
    explain(&mut g);
    assert_eq!(g.players[0].tasks.len(), 2);
    assert!(g.set_rules(Rules::default()).is_err(), "Regeln stehen fest");
}

#[test]
fn fragen_werden_geprueft_und_gemischt() {
    let mut g = lobby(2);
    let d = |options: [&str; 4], correct| Draft { title: "?".into(), options: options.map(String::from).to_vec(), correct };
    assert!(g.write_question("t1", 0, d(["a", "b", "c", "d"], 0)).is_err(), "noch nicht dran");
    explain(&mut g);
    assert!(g.write_question("t1", 0, d(["a", "A ", "c", "d"], 0)).is_err());
    assert!(g.write_question("t1", 0, d(["a", "", "c", "d"], 0)).is_err());
    assert!(g.write_question("t1", 0, d(["a", "b", "c", "d"], 4)).is_err());
    assert!(g.write_question("t1", 2, d(["a", "b", "c", "d"], 0)).is_err());
    assert!(g.next(g.step, 0).is_err(), "ohne eine einzige Frage geht es nicht los");
    write_all(&mut g);
    assert!(g.players.iter().all(Player::is_ready));
    step(&mut g, 0);
    assert_eq!(g.questions.len(), 4);
    assert!(g.questions.iter().all(|q| q.options[q.correct] == "richtig"));
    assert!(g.questions.is_sorted_by_key(|q| q.category));
}

#[test]
fn schneller_gibt_mehr_punkte_und_falsche_werden_bestraft() {
    let mut g = playing(4, 1);
    let who = guessers(&g);
    let author = g.question().unwrap().author;
    let author_token = g.players.iter().find(|p| p.id == author).unwrap().token.clone();
    assert!(g.answer(&author_token, g.step, 0, 5_000).is_err(), "eigene Frage");
    assert!(g.answer(&who[0], g.step, 0, 2_999).is_err(), "noch in der Lesezeit");
    assert!(g.answer(&who[0], g.step, 4, 5_000).is_err());
    assert!(g.answer(&who[0], g.step + 1, 0, 5_000).is_err());
    say(&mut g, &who[1], true, 13_000);
    say(&mut g, &who[0], true, 3_000);
    assert!(g.answer(&who[0], g.step, 0, 5_000).is_err(), "nur eine Antwort");
    assert!(g.answer(&who[2], g.step, 0, 23_000).is_err(), "zu spät");
    g.close();
    let score = |g: &Game, t: &str| g.by_token(t).unwrap().score;
    assert_eq!((score(&g, &who[0]), score(&g, &who[1]), score(&g, &who[2]), score(&g, &author_token)), (1000, 750, 0, AUTHOR));
    assert_eq!(g.winner().unwrap().token, who[0]);
    assert_eq!(g.victim().unwrap().token, who[2]);

    step(&mut g, 30_000);
    assert_eq!(g.phase, Phase::Strafe);
    g.choose(g.step, Penalty::Wahrheit).unwrap();
    let text = g.choice.clone().unwrap().text;
    assert!(text.starts_with('W') && text != format!("W{}", g.victim().unwrap().id), "von jemand anderem: {text}");
    assert!(g.choose(g.step, Penalty::Pflicht).is_err());
    step(&mut g, 30_000);
    assert_eq!(score(&g, &who[2]), COURAGE);
    // Dieselbe Kategorie: gleich die nächste Frage.
    assert_eq!((g.phase, g.index, g.opens_at), (Phase::Frage, 1, 33_000));
}

#[test]
fn kneifen_heisst_trinken() {
    let mut g = playing(3, 1);
    g.close();
    assert_eq!(g.victims.len(), 2);
    assert_eq!(g.players.iter().map(|p| p.score).sum::<u32>(), 0, "weiß es niemand, bekommt auch der Autor nichts");
    step(&mut g, 0);
    let first = g.victims[0];
    g.choose(g.step, Penalty::Pflicht).unwrap();
    g.choose(g.step, Penalty::Trinken).unwrap();
    assert!(g.choose(g.step, Penalty::Trinken).is_err());
    let old = g.step;
    step(&mut g, 0);
    g.next(old, 0).unwrap();
    assert_eq!(g.victims.len(), 1, "doppelter Druck überspringt niemanden");
    let p = g.players.iter().find(|p| p.id == first).unwrap();
    assert_eq!((p.sips, p.score), (2, 0));
    // Wer mitten in der Strafe geht, hält das Spiel nicht auf.
    g.kick(g.victims[0], 0).unwrap();
    assert_eq!(g.phase, Phase::Frage);
}

#[test]
fn strafen_treffen_reihum_und_hoechstens_so_viele_wie_eingestellt() {
    let mut g = playing(10, 1);
    for _ in 0..3 {
        g.close();
        assert_eq!(g.victims.len(), 3);
        step(&mut g, 0);
        for _ in 0..3 { step(&mut g, 0); }
    }
    let max = g.players.iter().map(|p| p.punished).max().unwrap();
    assert!(max <= 2, "neun Strafen auf zehn Leute, höchstens einmal doppelt wegen des Autors: {max}");
}

#[test]
fn eigene_strafen_zuerst_dann_der_vorrat() {
    let mut g = playing(3, 1);
    let mut seen: Vec<String> = (0..3).map(|_| g.draw(Penalty::Wahrheit, 1)).collect();
    assert_eq!(seen.pop().unwrap(), "Vorrat W");
    seen.sort();
    assert_eq!(seen, ["W2", "W3"]);
}

#[test]
fn ganzes_spiel_mit_zwanzig_leuten_kommt_ans_ende() {
    let mut g = lobby(20);
    g.set_rules(Rules { per_player: 3, ..Rules::default() }).unwrap();
    explain(&mut g);
    write_all(&mut g);
    step(&mut g, 0);
    assert_eq!((g.questions.len(), g.round()), (60, (1, 10)));
    let (mut now, mut asked, mut intros, mut tables) = (0, 0, 0, 0);
    while g.phase != Phase::Ende {
        now += 1_000;
        match g.phase {
            Phase::Frage => {
                asked += 1;
                for (i, t) in guessers(&g).iter().enumerate() { say(&mut g, t, i % 3 == 0, now + READING_MS); }
                for p in &mut g.players { p.online = 1; }
                assert!(g.is_due(now));
                g.close();
                continue;
            }
            Phase::Kategorie => intros += 1,
            Phase::Rangliste => tables += 1,
            Phase::Strafe => g.choose(g.step, Penalty::Trinken).unwrap(),
            _ => {}
        }
        step(&mut g, now);
    }
    assert_eq!((asked, intros, tables), (60, 10, 10));
    assert_eq!(g.players.iter().map(|p| p.punished).sum::<u32>(), 120);
    assert_eq!(g.players.iter().map(|p| p.sips).sum::<u32>(), 840);
}

#[test]
fn schlafende_handys_halten_niemanden_auf() {
    let mut g = playing(4, 1);
    let who = guessers(&g);
    for t in &who[..2] { g.by_token_mut(t).unwrap().online = 1; }
    say(&mut g, &who[0], true, 4_000);
    assert!(!g.is_due(4_000));
    say(&mut g, &who[1], true, 4_000);
    assert!(g.is_due(4_000));
    assert!(playing(4, 1).is_due(23_000));
}

#[test]
fn der_rest_der_falschtipper_trinkt() {
    let mut g = playing(10, 1);
    g.rules.losers = 2;
    let who = guessers(&g);
    say(&mut g, &who[0], true, 4_000);
    g.close();
    assert_eq!(g.victims.len(), 2);
    let author = g.question().unwrap().author;
    for p in &g.players {
        let spared = p.right || p.id == author || g.victims.contains(&p.id);
        assert_eq!(p.sips_now, u32::from(!spared), "{}", p.name);
    }
    assert_eq!(g.players.iter().map(|p| p.sips).sum::<u32>(), 6);
    // Ganz ohne Strafen geht es auch, dann trinken alle Falschen.
    let mut g = playing(4, 1);
    g.rules.losers = 0;
    g.close();
    assert!(g.victims.is_empty());
    assert_eq!(g.players.iter().map(|p| p.sips_now).sum::<u32>(), 3);
    step(&mut g, 0);
    assert_eq!(g.phase, Phase::Frage);
    assert!(g.players.iter().all(|p| p.sips_now == 0));
}

#[test]
fn begrenzte_fragenzahl_nimmt_von_jedem_gleich_viel() {
    let mut g = lobby(6);
    g.set_rules(Rules { per_player: 3, questions: 9, ..Rules::default() }).unwrap();
    explain(&mut g);
    write_all(&mut g);
    step(&mut g, 0);
    assert_eq!(g.questions.len(), 9);
    for id in 1..=6 {
        let n = g.questions.iter().filter(|q| q.author == id).count();
        assert!((1..=2).contains(&n), "{n}");
    }
    assert!(g.questions.is_sorted_by_key(|q| q.category));
}
