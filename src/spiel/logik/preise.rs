//! Preise vor der Siegerehrung. Bei Gleichstand bekommen ihn alle, die gleichauf liegen.

use serde::Serialize;

use super::{Game, Headline, Player};

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Prize {
    pub title: &'static str,
    pub who: Vec<u32>,
    pub text: String,
}

impl Game {
    pub fn prizes(&self) -> Vec<Prize> {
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
            best("Mutigste Seele", 1, &|p| p.brave.into(), &|n| format!("{n}-mal Wahrheit oder Pflicht durchgezogen")),
            best("Pechvogel", 2, &|p| p.punished.into(), &|n| format!("{n}-mal ausgelost")),
            best("Längste Serie", 2, &|p| p.best_streak.into(), &|n| format!("{n} richtige Antworten in Folge")),
            // Der Schnellste hat die kleinste Zeit, also die größte negative.
            best("Schnellster Finger", -120_000, &|p| p.best_ms.map_or(i64::MIN, |ms| -ms), &|ms| {
                format!("In {} Sekunden richtig getippt", format!("{:.1}", -ms as f64 / 1000.0).replace('.', ","))
            }),
            best("Bester Riecher", 1, &|p| p.bet_sum, &|n| format!("{n} Punkte mit Wetten gewonnen")),
            self.front_page(),
            self.meanest(),
            best("Schluckspecht des Abends", 1, &|p| p.sips.into(), &|n| if n == 1 { "1 Schluck".into() } else { format!("{n} Schlucke") }),
        ]
        .into_iter()
        .flatten()
        .chain(teams)
        .collect()
    }

    /// Das beste und das schwächste Team, gemessen am Schnitt je Kopf.
    fn team_prizes(&self) -> Vec<Prize> {
        let teams = self.teams();
        let (Some(first), Some(last)) = (teams.first(), teams.last()) else { return Vec::new() };
        if first.score == last.score {
            return Vec::new();
        }
        let prize = |title, score, text: String| Prize { title, who: self.players.iter().filter(|p| p.team.is_some_and(|t| teams.iter().any(|o| o.id == t && o.score == score))).map(|p| p.id).collect(), text };
        vec![
            prize(if self.rules.dry { "Schlusslicht mit Herz" } else { "Trinken noch einmal zusammen" }, last.score, "Das schwächste Team des Abends".into()),
            prize("Siegerteam", first.score, format!("Im Schnitt {} Punkte", first.score)),
        ]
    }

    /// Das Foto mit den meisten Daumen nach oben, die nach unten abgezogen.
    fn front_page(&self) -> Option<Prize> {
        let shown = || self.players.iter().filter_map(|p| p.headline.as_ref().filter(|h| h.played && h.up > h.down).map(|h| (p, h)));
        let lead = |h: &Headline| h.up - h.down;
        let top = shown().map(|(_, h)| lead(h)).max()?;
        let who: Vec<_> = shown().filter(|(_, h)| lead(h) == top).collect();
        let text = match who[..] {
            [(p, h)] => format!("„{}“", h.headline(&p.name)),
            _ => format!("Je {top} Daumen mehr nach oben als nach unten"),
        };
        Some(Prize { title: "Titelseite des Abends", who: who.iter().map(|w| w.0.id).collect(), text })
    }

    /// Die Frage, bei der der größte Anteil daneben lag.
    fn meanest(&self) -> Option<Prize> {
        let played = self.questions.iter().filter(|q| q.wrong > 0 && self.player(q.author).is_some());
        let q = played.max_by_key(|q| (q.wrong * 1000 / q.asked.max(1), q.wrong))?;
        Some(Prize { title: "Gemeinste Frage", who: vec![q.author], text: format!("„{}“ {} von {} lagen daneben", q.title, q.wrong, q.asked) })
    }
}
