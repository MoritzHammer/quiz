use super::*;

#[test]
fn gespeicherte_fragen_kommen_ins_naechste_quiz() {
    let mut old = lobby(2);
    assert!(old.as_set().is_err(), "noch nichts geschrieben");
    explain(&mut old);
    write_all(&mut old);
    let mut set = old.as_set().unwrap();
    assert_eq!((set.questions.len(), set.truths.len(), set.dares.len()), (4, 2, 2));
    set.id = 7;
    set.questions[0].category.title = "Nur von früher".into();
    set.questions[0].draft.image = Some("altes-foto".into());

    let mut g = lobby(3);
    assert!(g.set_rules(Rules { per_player: 0, ..g.rules }).is_err(), "ohne Vorrat muss jeder schreiben");
    // „Nur von früher“ kommt neu dazu, alles andere gibt es schon.
    g.choose_categories(&["K0".into()]).unwrap();
    g.add_set(set.clone()).unwrap();
    assert!(g.add_set(set.clone()).is_err(), "nur einmal");
    let chosen: Vec<_> = g.categories.iter().take(g.rules.rounds).map(|c| c.title.as_str()).collect();
    assert!(chosen.contains(&"Nur von früher") && set.questions.iter().all(|q| chosen.contains(&q.category.title.as_str())));
    assert!(g.images().any(|i| i == "altes-foto"));
    g.set_rules(Rules { per_player: 0, headlines: false, ..g.rules }).unwrap();
    // Der Stand übersteht das Speichern.
    let mut g: Game = serde_json::from_str(&serde_json::to_string(&g).unwrap()).unwrap();
    explain(&mut g);
    step(&mut g, 0);
    assert_eq!(g.questions.len(), 4, "niemand musste schreiben");
    for q in &g.questions {
        // Wer die Frage damals geschrieben hat und wieder dabei ist, setzt aus.
        assert_eq!(g.player(q.author).map(|p| p.name.as_str()), Some(q.author_name.as_str()));
        assert!(q.options[q.correct] == "richtig");
    }
    assert_eq!(g.categories[g.questions.iter().find(|q| q.image.is_some()).unwrap().category].title, "Nur von früher");
}

#[test]
fn herausnehmen_geht_nur_in_der_lobby() {
    let mut old = lobby(2);
    explain(&mut old);
    write_all(&mut old);
    let set = QuestionSet { id: 1, ..old.as_set().unwrap() };
    let mut g = lobby(2);
    g.add_set(set.clone()).unwrap();
    g.set_rules(Rules { per_player: 0, ..g.rules }).unwrap();
    g.drop_set(1).unwrap();
    assert_eq!((g.stock.len(), g.rules.per_player), (0, 1));
    g.add_set(set.clone()).unwrap();
    // Fremde Autoren bleiben mit ihrem Namen stehen, dann raten alle.
    g.stock[0].questions.iter_mut().for_each(|q| q.author = "Oma".into());
    explain(&mut g);
    assert!(g.drop_set(1).is_err() && g.add_set(QuestionSet { id: 2, ..set }).is_err());
    write_all(&mut g);
    step(&mut g, 0);
    assert_eq!(g.questions.iter().filter(|q| q.author == 0 && q.author_name == "Oma").count(), 4);
    while g.phase != Phase::Frage { step(&mut g, 0); }
    while g.phase != Phase::Frage || g.question().unwrap().author != 0 { step(&mut g, 0); }
    assert_eq!(guessers(&g).len(), 2);
}
