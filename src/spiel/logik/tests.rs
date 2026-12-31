use super::*;

mod abstimmung;
mod aendern;
mod kategorien;
mod runde;
mod schlagzeile;
mod vorrat;

pub(super) fn lobby(players: usize) -> Game {
    let cats = (0..10).map(|i| Category { title: format!("K{i}"), hint: String::new(), question: None }).collect();
    let mut g = Game::new("ABCD".into(), 1, cats, vec![(Penalty::Wahrheit, "Vorrat W".into()), (Penalty::Pflicht, "Vorrat P".into()), (Penalty::Ersatz, "Kniebeugen".into())]);
    for i in 1..=players {
        g.join(format!("t{i}"), &format!("Spieler {i}"), true, 0).unwrap();
    }
    g
}

pub(super) fn step(g: &mut Game, now: i64) {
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
            let d = Draft { title: format!("Frage {i}/{slot}"), options: ["richtig", "b", "c", "d"].map(String::from).to_vec(), correct: 0, ..Draft::default() };
            g.write_question(&token, slot, d).unwrap();
        }
        g.write_penalty(&token, &format!("W{i}"), &format!("P{i}")).unwrap();
    }
}

/// Spiel mit einer Frage je Person, bei der ersten offenen Frage.
pub(super) fn playing(players: usize, rounds: usize) -> Game {
    let mut g = lobby(players);
    g.set_rules(Rules { rounds, per_player: 1, seconds: 20, losers: 3, vote: false, surprises: 0, partners: false, bets: 0, ..Rules::default() }).unwrap();
    explain(&mut g);
    write_all(&mut g);
    step(&mut g, 0);
    assert_eq!(g.phase, Phase::Kategorie);
    step(&mut g, 0);
    assert_eq!(g.phase, Phase::Frage);
    g
}

/// Von der Auswertung über die Auslosung zur ersten Strafe.
pub(super) fn to_penalties(g: &mut Game, now: i64) {
    step(g, now);
    assert_eq!(g.phase == Phase::Auslosung, g.victims.len() > 1);
    if g.phase == Phase::Auslosung { step(g, now); }
}

/// Weiter bis zur nächsten Frage, ohne dass jemand etwas wählt.
pub(super) fn to_question(g: &mut Game) {
    while g.phase != Phase::Frage { step(g, 0); }
}

/// Schlüssel aller, die antworten dürfen.
fn guessers(g: &Game) -> Vec<String> {
    g.players.iter().filter(|p| p.id != g.question().unwrap().author).map(|p| p.token.clone()).collect()
}

fn say(g: &mut Game, token: &str, right: bool, at: i64) {
    let correct = g.question().unwrap().correct as i64;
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
    let d = |options: [&str; 4], correct| Draft { title: "?".into(), options: options.map(String::from).to_vec(), correct, ..Draft::default() };
    assert!(g.write_question("t1", 0, d(["a", "b", "c", "d"], 0)).is_err(), "noch nicht dran");
    explain(&mut g);
    assert!(g.write_question("t1", 0, d(["a", "A ", "c", "d"], 0)).is_err());
    assert!(g.write_question("t1", 0, d(["a", "", "c", "d"], 0)).is_err());
    assert!(g.write_question("t1", 0, d(["a", "b", "c", "d"], 4)).is_err());
    assert!(g.write_question("t1", 2, d(["a", "b", "c", "d"], 0)).is_err());
    assert!(g.next(g.step, 0).is_err(), "ohne eine einzige Frage geht es nicht los");
    let (long, too_long) = ("ä".repeat(120), "ä".repeat(121));
    assert!(g.write_question("t1", 0, d(["a", &too_long, "c", "d"], 0)).is_err());
    g.write_question("t1", 0, d(["a", &long, "c", "d"], 0)).unwrap();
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
    assert!(g.answer(&who[2], g.step, 0, 23_000).is_err(), "zu spät");
    g.close(0);
    let score = |g: &Game, t: &str| g.by_token(t).unwrap().score;
    assert_eq!((score(&g, &who[0]), score(&g, &who[1]), score(&g, &who[2]), score(&g, &author_token)), (1000, 750, 0, AUTHOR));
    assert_eq!(g.winner().unwrap().token, who[0]);
    assert_eq!(g.victim().unwrap().token, who[2]);

    to_penalties(&mut g, 30_000);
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
    g.close(0);
    assert_eq!(g.victims.len(), 2);
    assert_eq!(g.players.iter().map(|p| p.score).sum::<u32>(), 0, "weiß es niemand, bekommt auch der Autor nichts");
    to_penalties(&mut g, 0);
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
        g.close(0);
        assert_eq!(g.victims.len(), 3);
        to_question(&mut g);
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
    g.set_rules(Rules { per_player: 3, vote: false, surprises: 0, partners: false, bets: 0, ..Rules::default() }).unwrap();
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
                assert!(g.is_due(now + READING_MS + 3_000));
                g.close(0);
                continue;
            }
            Phase::Kategorie => intros += 1,
            Phase::Rangliste => tables += 1,
            Phase::Strafe => g.choose(g.step, Penalty::Trinken).unwrap(),
            _ => {}
        }
        step(&mut g, now);
    }
    assert_eq!((asked, intros, tables), (60, 10, 9), "nach der letzten Frage kommt keine Rangliste");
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
    assert!(!g.is_due(4_500) && g.is_due(7_000), "der Letzte darf noch kurz ändern");
    assert!(playing(4, 1).is_due(23_000));
}

#[test]
fn der_rest_der_falschtipper_trinkt() {
    let mut g = playing(10, 1);
    g.rules.losers = 2;
    let who = guessers(&g);
    say(&mut g, &who[0], true, 4_000);
    g.close(0);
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
    g.close(0);
    assert!(g.victims.is_empty());
    assert_eq!(g.players.iter().map(|p| p.sips_now).sum::<u32>(), 3);
    step(&mut g, 0);
    assert_eq!(g.phase, Phase::Prost);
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

#[test]
fn pause_haelt_die_zeit_an() {
    let mut g = playing(4, 1);
    let who = guessers(&g);
    say(&mut g, &who[0], true, 4_000);
    g.pause(false, 10_000);
    assert!(!g.is_due(99_000), "in der Pause läuft nichts ab");
    assert!(g.answer(&who[1], g.step, 0, 11_000).is_err());
    assert!(g.next(g.step, 11_000).is_err());
    g.pause(false, 50_000);
    g.resume(110_000);
    assert_eq!((g.opens_at, g.ends_at), (103_000, 123_000));
    say(&mut g, &who[1], true, 104_000);
    g.close(0);
    assert_eq!(g.by_token(&who[0]).unwrap().gained, g.by_token(&who[1]).unwrap().gained, "gleich schnell, trotz Pause dazwischen");
    g.resume(200_000);
    assert_eq!(g.opens_at, 103_000, "ohne Pause passiert nichts");
}

#[test]
fn countdown_zu_mitternacht_kommt_von_selbst_und_nur_einmal() {
    let mut g = playing(4, 1);
    g.midnight = Some(1_000_000);
    assert!(!g.count_down(900_000), "eine offene Frage darf erst zu Ende gehen");
    assert!(g.count_down(945_000));
    assert_eq!(g.paused.unwrap().until, Some(1_000_000));
    assert!(!g.count_down(946_000));
    g.resume(1_300_000);
    assert!(g.paused.is_none() && g.midnight.is_none());

    let mut g = lobby(2);
    g.midnight = Some(1_000_000);
    assert!(!g.count_down(819_000));
    g.pause(false, 819_500);
    assert!(g.count_down(820_000), "aus der Pause von Hand wird der Countdown");
    assert_eq!(g.paused.unwrap().at, 819_500);
    // Die Probe verbraucht den echten Countdown nicht.
    let mut g = lobby(2);
    g.midnight = Some(1_000_000);
    g.pause(true, 0);
    g.resume(20_000);
    assert_eq!(g.midnight, Some(1_000_000));
    assert!(!g.count_down(1_000_000), "verpasst ist verpasst");
    g.rules.midnight = false;
    assert!(!g.count_down(999_000));
}

#[test]
fn wiedereinstieg_behaelt_name_und_punkte() {
    let mut g = lobby(3);
    g.players[0].score = 700;
    g.players[0].online = 1;
    assert!(g.take_seat(1, "neu".into(), false).is_err(), "spielt gerade");
    g.release(1, "niemand".into()).unwrap();
    assert!(g.by_token("t1").is_none(), "das alte Handy ist draußen");
    g.take_seat(1, "zwei".into(), false).unwrap();
    g.players[0].online = 1;
    g.take_seat(1, "neu".into(), true).unwrap();
    assert!(g.by_token("zwei").is_none(), "wer übernimmt, wirft das andere Gerät raus");
    assert_eq!(g.players[0].online, 0);
    assert_eq!((g.by_token("neu").unwrap().score, g.players.len()), (700, 3));
}

#[test]
fn ohne_alkohol_gibt_es_kleine_aufgaben() {
    let mut g = playing(6, 1);
    g.rules.losers = 1;
    for p in &mut g.players { p.alcohol = false; }
    g.close(0);
    assert_eq!(g.players.iter().filter(|p| p.task_now == "Kniebeugen").count(), 4);
    to_penalties(&mut g, 0);
    assert!(g.choose(g.step, Penalty::Ersatz).is_err());
    g.choose(g.step, Penalty::Trinken).unwrap();
    assert_eq!(g.choice.as_ref().unwrap().text, "Kniebeugen");
    step(&mut g, 0);
    assert_eq!(g.phase, Phase::Prost);
    step(&mut g, 0);
    assert!(g.players.iter().all(|p| p.sips == 0 && p.sips_now == 0 && p.task_now.is_empty()));
}

/// Vier Leute, alle lagen falsch, der Erste hat Pflicht gewählt. Gibt die Schlüssel der anderen zurück.
fn judged() -> (Game, Vec<String>) {
    let mut g = playing(4, 1);
    g.rules.vote = true;
    g.close(0);
    to_penalties(&mut g, 0);
    let others: Vec<String> = g.players.iter().filter(|p| p.id != g.victims[0]).map(|p| p.token.clone()).collect();
    assert!(g.vote(&others[0], g.step, true).is_err(), "erst wählen");
    g.choose(g.step, Penalty::Pflicht).unwrap();
    for p in &mut g.players { p.online = 1; }
    (g, others)
}

#[test]
fn gruppe_urteilt_ueber_die_strafe() {
    let (mut g, others) = judged();
    let victim = g.victim().unwrap().clone();
    assert!(g.vote(&victim.token, g.step, true).is_err(), "nicht über sich selbst");
    g.vote(&others[0], g.step, true).unwrap();
    g.vote(&others[0], g.step, false).unwrap();
    g.vote(&others[1], g.step, false).unwrap();
    assert_eq!(g.verdict(), None);
    g.vote(&others[2], g.step, true).unwrap();
    assert_eq!(g.verdict(), Some(false));
    step(&mut g, 0);
    assert!(g.failed && g.victims[0] == victim.id && !g.is_voting());
    step(&mut g, 0);
    let p = g.player(victim.id).unwrap();
    assert_eq!((p.sips, p.score, p.brave), (2, 0, 0));
    assert!(!g.failed);

    let (mut g, others) = judged();
    let id = g.victims[0];
    g.vote(&others[0], g.step, true).unwrap();
    g.vote(&others[1], g.step, false).unwrap();
    step(&mut g, 0);
    assert_eq!(g.player(id).unwrap().score, COURAGE, "Gleichstand gilt als geschafft");
}

#[test]
fn joker_gibt_die_strafe_einmal_weiter() {
    let mut g = playing(4, 1);
    g.close(0);
    to_penalties(&mut g, 0);
    let (me, to) = (g.victim().unwrap().clone(), g.players.iter().find(|p| p.id != g.victims[0]).unwrap().clone());
    assert!(g.pass(&me.token, g.step, me.id).is_err());
    assert!(g.pass(&to.token, g.step, me.id).is_err(), "nicht dran");
    g.pass(&me.token, g.step, to.id).unwrap();
    assert_eq!((g.victims[0], g.passed_by), (to.id, Some(me.id)));
    assert!(g.pass(&to.token, g.step, me.id).is_err(), "nicht zurück");
    g.choose(g.step, Penalty::Trinken).unwrap();
    assert!(g.pass(&to.token, g.step, 4).is_err(), "nach der Wahl zu spät");
    g.victims = vec![me.id];
    g.clear_penalty();
    assert!(g.pass(&me.token, g.step, to.id).is_err(), "nur einmal am Abend");
}

#[test]
fn letzte_frage_zaehlt_doppelt_und_dann_kommen_die_preise() {
    let mut g = playing(3, 1);
    while !g.is_last() { step(&mut g, 0); }
    if g.phase == Phase::Kategorie { step(&mut g, 0); }
    assert!(g.is_double() && g.phase == Phase::Frage);
    let who = guessers(&g);
    let at = g.opens_at + 800;
    say(&mut g, &who[0], true, at);
    g.close(0);
    assert_eq!(g.by_token(&who[0]).unwrap().gained, 2 * 980);
    let author = g.question().unwrap().author;
    assert_eq!(g.player(author).unwrap().gained, 2 * AUTHOR);
    while g.phase != Phase::Preise {
        if g.phase == Phase::Strafe { g.choose(g.step, Penalty::Trinken).unwrap(); }
        step(&mut g, 0);
    }
    let prizes = g.prizes();
    let find = |title: &str| prizes.iter().find(|p| p.title == title);
    assert_eq!(find("Schnellster Finger").unwrap().text, "In 0,8 Sekunden richtig getippt");
    assert_eq!(find("Schnellster Finger").unwrap().who, [g.by_token(&who[0]).unwrap().id]);
    assert!(find("Mutigste Seele").is_none(), "niemand hat etwas durchgezogen");
    assert!(find("Schluckspecht des Abends").is_some() && find("Gemeinste Frage").is_some());
    step(&mut g, 0);
    assert_eq!(g.phase, Phase::Ende);
}

#[test]
fn vorab_schreiben_behaelt_was_fertig_ist() {
    let mut g = lobby(2);
    let d = || Draft { title: "?".into(), options: ["a", "b", "c", "d"].map(String::from).to_vec(), correct: 1, ..Draft::default() };
    assert!(g.write_question("t1", 0, d()).is_err(), "nur wenn es eingestellt ist");
    g.set_rules(Rules { early: true, per_player: 3, ..Rules::default() }).unwrap();
    g.join("t3".into(), "Spät", true, 0).unwrap();
    assert!(g.players.iter().all(|p| p.tasks.len() == 3));
    g.write_question("t1", 2, d()).unwrap();
    let kept = g.players[0].tasks[2].category;
    g.set_rules(Rules { early: true, per_player: 1, ..Rules::default() }).unwrap();
    assert_eq!((g.players[0].tasks.len(), g.players[0].tasks[0].category), (1, kept));
    g.set_rules(Rules { early: true, per_player: 2, ..Rules::default() }).unwrap();
    explain(&mut g);
    assert!(g.players.iter().all(|p| p.tasks.len() == 2 && p.tasks[0].category != p.tasks[1].category));
    assert!(g.players[0].tasks.iter().any(|t| t.category == kept && t.question.is_some()));
}

#[test]
fn fotos_nur_aus_dem_eigenen_vorrat() {
    let mut g = lobby(2);
    explain(&mut g);
    let d = Draft { title: "?".into(), options: ["a", "b", "c", "d"].map(String::from).to_vec(), correct: 1, image: Some("foto".into()), ..Draft::default() };
    assert!(g.write_question("t1", 0, d.clone()).is_err());
    g.players[0].uploads.push("foto".into());
    g.write_question("t1", 0, d).unwrap();
    step(&mut g, 0);
    assert_eq!(g.questions[0].image.as_deref(), Some("foto"));
    assert!(g.images().any(|i| i == "foto"));
}

/// Fünf Leute, jeder mit einer Schätzfrage, Lösung 100.
fn estimating() -> (Game, Vec<String>) {
    let mut g = lobby(5);
    g.set_rules(Rules { rounds: 1, per_player: 1, vote: false, surprises: 0, partners: false, bets: 0, sips: 3, ..Rules::default() }).unwrap();
    explain(&mut g);
    for i in 1..=5 {
        let d = Draft { title: "Wie viele?".into(), number: Some(Number { value: 100, unit: " Stück ".into() }), ..Draft::default() };
        g.write_question(&format!("t{i}"), 0, d).unwrap();
    }
    step(&mut g, 0);
    step(&mut g, 0);
    let who = guessers(&g);
    (g, who)
}

#[test]
fn schaetzfrage_naechster_gewinnt_weitester_trinkt() {
    let (mut g, who) = estimating();
    assert_eq!(g.ends_at - g.opens_at, 25_000, "mehr Zeit zum Tippen");
    for (t, v) in who.iter().zip([90, 111, -500]) { g.answer(t, g.step, v, 4_000).unwrap(); }
    assert!(g.answer(&who[3], g.step, i64::MIN + 1, 4_000).is_err());
    g.close(0);
    let p = |i: usize| g.by_token(&who[i]).unwrap();
    assert_eq!([p(0).gained, p(1).gained, p(2).gained, p(3).gained], [1000, 750, 500, 0]);
    assert_eq!(g.winner().unwrap().token, who[0]);
    assert_eq!((p(3).sips, p(2).sips), (3, 0), "wer nichts sagt, liegt am weitesten daneben");
    assert!(g.victims.is_empty());
    step(&mut g, 0);
    assert_eq!(g.phase, Phase::Prost);

    // Niemand schätzt: Alle trinken, niemand bekommt Punkte.
    let (mut g, _) = estimating();
    g.close(0);
    assert_eq!((g.players.iter().map(|p| p.score).sum::<u32>(), g.players.iter().filter(|p| p.sips == 3).count()), (0, 4));
    // Alle gleich gut: niemand trinkt.
    let (mut g, who) = estimating();
    for t in &who { g.answer(t, g.step, 101, 4_000).unwrap(); }
    g.close(0);
    assert!(g.players.iter().all(|p| p.sips == 0));
}

#[test]
fn schaetzfragen_lassen_sich_abschalten() {
    let mut g = lobby(2);
    g.set_rules(Rules { estimates: false, ..Rules::default() }).unwrap();
    explain(&mut g);
    let d = Draft { title: "?".into(), number: Some(Number { value: 1, unit: String::new() }), ..Draft::default() };
    assert!(g.write_question("t1", 0, d).is_err());
}

#[test]
fn duell_im_schnelltippen() {
    let mut g = playing(4, 1);
    for p in &mut g.players { p.online = 1; }
    g.rules = Rules { surprises: 1, events: false, ..g.rules };
    g.close(0);
    to_question_or(&mut g, Phase::Duell);
    // Die erste Frage hat noch Ruhe, die Überraschung kommt nach der zweiten.
    if g.phase == Phase::Frage { g.close(0); to_question_or(&mut g, Phase::Duell); }
    assert_eq!(g.phase, Phase::Duell);
    let [a, b] = [0, 1].map(|i| g.player(g.duel[i].id).unwrap().clone());
    step(&mut g, 0);
    assert!(!g.is_due(11_000) && g.is_due(11_600));
    g.tap(&a.token, g.step, 500, 4_000).unwrap();
    assert_eq!(g.duel[0].taps, 20, "höchstens 20 je Sekunde");
    g.tap(&a.token, g.step, 30, 5_000).unwrap();
    g.tap(&a.token, g.step, 10, 5_000).unwrap();
    g.tap(&b.token, g.step, 12, 5_000).unwrap();
    let other = g.players.iter().find(|p| p.id != a.id && p.id != b.id).unwrap().token.clone();
    assert!(g.tap(&other, g.step, 1, 5_000).is_err());
    g.close(0);
    assert_eq!((g.phase, g.duel_losers()), (Phase::Duellende, vec![b.id]));
    assert_eq!(g.player(a.id).unwrap().score, a.score + 300);
    assert_eq!(g.player(b.id).unwrap().sips, b.sips + 2);
    step(&mut g, 0);
    assert!(g.duel.is_empty() && g.players.iter().all(|p| p.sips_now == 0));
}

fn to_question_or(g: &mut Game, phase: Phase) {
    while g.phase != Phase::Frage && g.phase != phase { step(g, 0); }
}

#[test]
fn ereignisse() {
    let mut g = playing(4, 1);
    g.happen(Event::Doppelt, 0);
    step(&mut g, 0);
    assert_eq!((g.phase, g.sips(), g.rest_sips()), (Phase::Frage, 4, 2));
    g.close(0);
    to_penalties(&mut g, 0);
    let id = g.victims[0];
    let before = g.player(id).unwrap().score;
    g.choose(g.step, Penalty::Pflicht).unwrap();
    step(&mut g, 0);
    assert_eq!(g.player(id).unwrap().score, before + 2 * COURAGE);
    while g.phase == Phase::Strafe || g.phase == Phase::Prost { step(&mut g, 0); }
    assert!(!g.doubled, "gilt nur für eine Frage");
    g.happen(Event::Regel, 5_000);
    assert_eq!(g.house_rule.as_ref().unwrap().until, 605_000);
    let before: u32 = g.players.iter().map(|p| p.sips).sum();
    g.happen(Event::Runde, 0);
    assert_eq!(g.players.iter().map(|p| p.sips).sum::<u32>(), before + 4);
}
