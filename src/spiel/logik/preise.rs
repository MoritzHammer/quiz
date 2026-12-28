//! Preise vor der Siegerehrung. Bei Gleichstand bekommen ihn alle, die gleichauf liegen.

use serde::Serialize;

use super::{Game, Headline, Lang, Player};

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Prize {
    pub title: &'static str,
    pub who: Vec<u32>,
    pub text: String,
}

impl Game {
    pub fn prizes(&self) -> Vec<Prize> {
        let (en, say) = (self.lang == Lang::En, |de, en| self.lang.pick(de, en));
        let best = |title, least: i64, value: &dyn Fn(&Player) -> i64, text: &dyn Fn(i64) -> String| {
            let top = self.players.iter().map(value).max().filter(|v| *v >= least)?;
            let who = self.players.iter().filter(|p| value(p) == top).map(|p| p.id).collect();
            Some(Prize { title, who, text: text(top) })
        };
        let teams = self.team_prizes();
        if !self.rules.prizes {
            return teams;
        }
        [
            best(say("Mutigste Seele", "Bravest soul"), 1, &|p| p.brave.into(), &|n| if en { format!("Went through with truth or dare {} {}", n, if n == 1 { "time" } else { "times" }) } else { format!("{n}-mal Wahrheit oder Pflicht durchgezogen") }),
            best(say("Pechvogel", "Unluckiest of all"), 2, &|p| p.punished.into(), &|n| if en { format!("Picked {} {}", n, if n == 1 { "time" } else { "times" }) } else { format!("{n}-mal ausgelost") }),
            best(say("Längste Serie", "Longest streak"), 2, &|p| p.best_streak.into(), &|n| if en { format!("{n} correct answers in a row") } else { format!("{n} richtige Antworten in Folge") }),
            // Der Schnellste hat die kleinste Zeit, also die größte negative.
            best(say("Schnellster Finger", "Fastest finger"), -120_000, &|p| p.best_ms.map_or(i64::MIN, |ms| -ms), &|ms| {
                let seconds = format!("{:.1}", -ms as f64 / 1000.0);
                if en { format!("Correct after {seconds} seconds") } else { format!("In {} Sekunden richtig getippt", seconds.replace('.', ",")) }
            }),
            best(say("Bester Riecher", "Best instinct"), 1, &|p| p.bet_sum, &|n| if en { format!("Won {n} points by betting") } else { format!("{n} Punkte mit Wetten gewonnen") }),
            self.front_page(),
            self.meanest(),
            best(say("Schluckspecht des Abends", "Thirstiest of the night"), 1, &|p| p.sips.into(), &|n| match (n, en) { (1, false) => "1 Schluck".into(), (1, true) => "1 sip".into(), (_, false) => format!("{n} Schlucke"), (_, true) => format!("{n} sips") }),
        ]
        .into_iter()
        .flatten()
        .chain(teams)
        .collect()
    }

    /// Das beste und das schwächste Team, gemessen am Schnitt je Kopf.
    fn team_prizes(&self) -> Vec<Prize> {
        let (en, say) = (self.lang == Lang::En, |de, en| self.lang.pick(de, en));
        let teams = self.teams();
        let (Some(first), Some(last)) = (teams.first(), teams.last()) else { return Vec::new() };
        if first.score == last.score {
            return Vec::new();
        }
        let prize = |title, score, text: String| Prize { title, who: self.players.iter().filter(|p| p.team.is_some_and(|t| teams.iter().any(|o| o.id == t && o.score == score))).map(|p| p.id).collect(), text };
        vec![
            prize(if self.rules.dry { say("Schlusslicht mit Herz", "Last but loved") } else { say("Trinken noch einmal zusammen", "One more drink together") }, last.score, say("Das schwächste Team des Abends", "The weakest team of the night").into()),
            prize(say("Siegerteam", "Winning team"), first.score, if en { format!("{} points on average", first.score) } else { format!("Im Schnitt {} Punkte", first.score) }),
        ]
    }

    /// Das Foto mit den meisten Daumen nach oben, die nach unten abgezogen.
    fn front_page(&self) -> Option<Prize> {
        let (en, say) = (self.lang == Lang::En, |de, en| self.lang.pick(de, en));
        let shown = || self.players.iter().filter_map(|p| p.headline.as_ref().filter(|h| h.played && h.up > h.down).map(|h| (p, h)));
        let lead = |h: &Headline| h.up - h.down;
        let top = shown().map(|(_, h)| lead(h)).max()?;
        let who: Vec<_> = shown().filter(|(_, h)| lead(h) == top).collect();
        let text = match who[..] {
            [(p, h)] if en => format!("“{}”", h.headline(&p.name)),
            [(p, h)] => format!("„{}“", h.headline(&p.name)),
            _ if en => format!("{top} more thumbs up than down each"),
            _ => format!("Je {top} Daumen mehr nach oben als nach unten"),
        };
        Some(Prize { title: say("Titelseite des Abends", "Front page of the night"), who: who.iter().map(|w| w.0.id).collect(), text })
    }

    /// Die Frage, bei der der größte Anteil daneben lag.
    fn meanest(&self) -> Option<Prize> {
        let (en, say) = (self.lang == Lang::En, |de, en| self.lang.pick(de, en));
        let played = self.questions.iter().filter(|q| q.wrong > 0 && self.player(q.author).is_some());
        let q = played.max_by_key(|q| (q.wrong * 1000 / q.asked.max(1), q.wrong))?;
        let text = if en { format!("“{}” {} of {} got it wrong", q.title, q.wrong, q.asked) } else { format!("„{}“ {} von {} lagen daneben", q.title, q.wrong, q.asked) };
        Some(Prize { title: say("Gemeinste Frage", "Meanest question"), who: vec![q.author], text })
    }
}
