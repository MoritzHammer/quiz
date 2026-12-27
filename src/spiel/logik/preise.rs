//! Preise vor der Siegerehrung. Bei Gleichstand bekommen ihn alle, die gleichauf liegen.

use serde::Serialize;

use super::{Game, Player};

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
        [
            best("Mutigste Seele", 1, &|p| p.brave.into(), &|n| format!("{n}-mal Wahrheit oder Pflicht durchgezogen")),
            best("Pechvogel", 2, &|p| p.punished.into(), &|n| format!("{n}-mal ausgelost")),
            best("Längste Serie", 2, &|p| p.best_streak.into(), &|n| format!("{n} richtige Antworten in Folge")),
            // Der Schnellste hat die kleinste Zeit, also die größte negative.
            best("Schnellster Finger", -120_000, &|p| p.best_ms.map_or(i64::MIN, |ms| -ms), &|ms| {
                format!("In {} Sekunden richtig getippt", format!("{:.1}", -ms as f64 / 1000.0).replace('.', ","))
            }),
            self.meanest(),
            best("Schluckspecht des Abends", 1, &|p| p.sips.into(), &|n| if n == 1 { "1 Schluck".into() } else { format!("{n} Schlucke") }),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    /// Die Frage, bei der der größte Anteil daneben lag.
    fn meanest(&self) -> Option<Prize> {
        let played = self.questions.iter().filter(|q| q.wrong > 0 && self.player(q.author).is_some());
        let q = played.max_by_key(|q| (q.wrong * 1000 / q.asked.max(1), q.wrong))?;
        Some(Prize { title: "Gemeinste Frage", who: vec![q.author], text: format!("„{}“ {} von {} lagen daneben", q.title, q.wrong, q.asked) })
    }
}
