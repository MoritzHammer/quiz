use super::*;

#[test]
fn auswahl_verliert_keine_fragen() {
    let mut g = lobby(2);
    g.set_rules(Rules { per_player: 2, early: true, ..g.rules }).unwrap();
    let d = Draft { title: "Schon da".into(), options: ["a", "b", "c", "d"].map(String::from).to_vec(), correct: 0, image: None, number: None, poll: false };
    g.write_question("t1", 0, d).unwrap();
    let kept = g.categories[g.players[0].tasks[0].category].title.clone();
    let wanted: Vec<String> = g.categories.iter().map(|c| c.title.clone()).filter(|t| *t != kept).take(3).collect();
    g.choose_categories(&wanted).unwrap();
    assert_eq!((g.rules.rounds, g.categories.len()), (4, 10));
    assert!(g.categories[..4].iter().all(|c| c.title == kept || wanted.contains(&c.title)));
    let task = &g.players[0].tasks[0];
    assert_eq!((g.categories[task.category].title.as_str(), task.question.is_some()), (kept.as_str(), true));
    assert!(g.players.iter().all(|p| p.tasks.len() == 2 && p.tasks.iter().all(|t| t.category < 4)));
    // Zu wenige Kategorien für zwei Fragen je Person: Es gibt eben weniger Aufträge.
    let mut g = lobby(2);
    assert!(g.choose_categories(&["Gibt es nicht".into()]).is_err());
    g.choose_categories(&["K3".into()]).unwrap();
    explain(&mut g);
    assert!(g.players.iter().all(|p| p.tasks.len() == 1 && g.categories[p.tasks[0].category].title == "K3"));
    assert!(g.choose_categories(&["K1".into()]).is_err(), "läuft schon");
}
