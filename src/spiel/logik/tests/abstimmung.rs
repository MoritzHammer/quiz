use super::*;

/// Vier Leute, nur Spieler 1 hat eine Frage geschrieben, und die ist eine Abstimmung.
fn polling(bets: u8) -> Game {
    let mut g = lobby(4);
    g.set_rules(Rules { rounds: 1, per_player: 1, surprises: 0, partners: false, bets, sips: 3, ..Rules::default() }).unwrap();
    explain(&mut g);
    let d = Draft { title: "Wer von uns?".into(), options: vec![], correct: 0, image: None, number: None, poll: true };
    g.write_question("t1", 0, d).unwrap();
    for p in &mut g.players { p.online = 1; p.score = 1000; }
    step(&mut g, 0);
    step(&mut g, 0);
    g
}

#[test]
fn gewaehlte_trinken_und_bekommen_punkte() {
    let mut g = polling(0);
    g.players[1].alcohol = false;
    assert_eq!(g.phase, Phase::Frage);
    assert!(g.answer("t1", g.step, 1, 4_000).is_err(), "nicht sich selbst");
    assert!(g.answer("t1", g.step, 99, 4_000).is_err(), "nur Leute aus der Runde");
    for (t, v) in [("t2", 3), ("t3", 2), ("t4", 2)] { g.answer(t, g.step, v, 4_000).unwrap(); }
    assert!(!g.is_due(4_000), "wer gefragt hat, stimmt auch ab");
    g.answer("t1", g.step, 3, 4_000).unwrap();
    assert!(g.is_due(4_000));
    g.close(4_000);
    assert_eq!(g.elected(), (vec![2, 3], 2));
    assert_eq!(g.players.iter().map(|p| p.score).collect::<Vec<_>>(), [1000, 1500, 1500, 1000]);
    assert_eq!((g.players[1].task_now.as_str(), g.players[2].sips, g.players[0].sips), ("Kniebeugen", 3, 0));
    assert_eq!(g.questions[0].elected, ["Spieler 2", "Spieler 3"]);
    assert!(g.victims.is_empty());
    step(&mut g, 4_000);
    assert_eq!(g.phase, Phase::Prost);
}

#[test]
fn ohne_stimmen_trifft_es_niemanden() {
    let mut g = polling(0);
    g.close(0);
    assert_eq!(g.elected(), (vec![], 0));
    assert!(g.players.iter().all(|p| p.score == 1000 && p.sips == 0));
}

#[test]
fn wette_auf_die_mehrheit() {
    let mut g = polling(2);
    assert_eq!(g.phase, Phase::Wette);
    for t in ["t1", "t2"] { g.bet(t, g.step, 100, 0).unwrap(); }
    g.close(0);
    for (t, v) in [("t1", 4), ("t2", 1), ("t3", 4)] { g.answer(t, g.step, v, 4_000).unwrap(); }
    g.close(4_000);
    assert_eq!(g.players.iter().map(|p| p.score).collect::<Vec<_>>(), [1100, 900, 1000, 1500]);
}

#[test]
fn abstimmungen_lassen_sich_abschalten() {
    let mut g = lobby(2);
    g.set_rules(Rules { polls: false, ..Rules::default() }).unwrap();
    explain(&mut g);
    let d = Draft { title: "Wer?".into(), options: vec![], correct: 0, image: None, number: None, poll: true };
    assert!(g.write_question("t1", 0, d).is_err());
}
