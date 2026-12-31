use super::*;

#[test]
fn antwort_aendern_bis_die_zeit_um_ist() {
    let mut g = playing(4, 1);
    let who = guessers(&g);
    say(&mut g, &who[0], false, 4_000);
    say(&mut g, &who[0], true, 9_000);
    // Dasselbe noch einmal kostet kein Tempo.
    say(&mut g, &who[0], true, 15_000);
    say(&mut g, &who[1], true, 9_000);
    say(&mut g, &who[2], true, 5_000);
    say(&mut g, &who[2], false, 16_000);
    let correct = g.question().unwrap().correct as i64;
    assert!(g.answer(&who[2], g.step, correct, 23_000).is_err(), "zu spät");
    g.close(23_000);
    let gained = |t: &str| g.by_token(t).unwrap().gained;
    assert!(gained(&who[0]) > 0 && gained(&who[0]) == gained(&who[1]), "das Tempo zählt ab der letzten Änderung");
    assert_eq!(gained(&who[2]), 0);
    assert!(g.players.iter().all(|p| p.score == p.gained), "gewertet wird nur einmal");
}

#[test]
fn eigene_frage_kostet_keinen_einsatz() {
    for poll in [false, true] {
        let mut g = playing(4, 1);
        let author = g.question().unwrap().author;
        let own = g.player(author).unwrap().token.clone();
        let who = guessers(&g);
        g.questions[0].poll = poll;
        g.rules.bets = 2;
        for p in &mut g.players { p.score = 500; p.online = 1; }
        g.begin_question(0);
        assert_eq!(g.phase, Phase::Wette);
        assert!(g.bet(&own, g.step, 100, 0).is_err(), "eigene Frage, Abstimmung: {poll}");
        for t in &who { g.bet(t, g.step, 100, 0).unwrap(); }
        assert!(g.is_due(1), "auf den Autor wartet niemand");
        g.close(1);
        // Ein Einsatz, der vor dem Update schon stand.
        g.player_mut(author).unwrap().bet = Some(250);
        g.close(30_000);
        let p = g.player(author).unwrap();
        assert_eq!((p.score, p.bet_sum, p.bet), (500, 0, None));
        assert_eq!(g.by_token(&who[0]).unwrap().score, 400, "die anderen verlieren wie bisher");
    }
}

#[test]
fn angetipptes_zaehlt_ohne_abschicken() {
    // Alle Mischungen: drei von vier richtig, jede Reihenfolge.
    for wrong in 0..4usize {
        let mut g = playing(4, 1);
        let who = guessers(&g);
        let rights: Vec<usize> = (0..4).filter(|i| *i != wrong).collect();
        g.questions[0].correct = rights[2];
        g.questions[0].also = rights[..2].to_vec();
        for p in &mut g.players { p.online = 1; }
        let mask: i64 = rights.iter().map(|i| 1 << i).sum();
        let step = g.step;
        let mut value = 0;
        for i in &rights {
            value |= 1 << i;
            g.pick(&who[0], step, value, 5_000).unwrap();
        }
        g.answer(&who[1], step, mask, 5_000).unwrap();
        g.pick(&who[2], step, 15, 5_000).unwrap();
        g.pick(&who[2], step, 0, 6_000).unwrap();
        assert!(g.by_token(&who[2]).unwrap().answer.is_none(), "alles abgewählt");
        g.pick(&who[2], step, 15, 7_000).unwrap();
        assert!(!g.is_due(15_000), "wer noch nicht abgeschickt hat, bekommt seine Zeit");
        g.answer(&who[0], step, mask, 9_000).unwrap();
        assert!(!g.is_due(15_000) && g.is_due(23_000));
        g.close(23_000);
        let p = |i: usize| g.by_token(&who[i]).unwrap();
        assert_eq!([0, 1, 2].map(|i| p(i).right), [true, true, false]);
        assert_eq!(p(0).gained, p(1).gained, "Abschicken kostet kein Tempo");
        let q = g.question().unwrap();
        assert_eq!(q.said(mask, Lang::De), q.solution(Lang::De));
    }
}
