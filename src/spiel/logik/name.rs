//! Name des Quiz. Leer heißt: einfach „Quiz“, das entscheidet die Oberfläche.

use bauhaus_kit::{AppError, AppResult};

use super::Game;

/// Spiele von vor Version 0.1.4 hatten noch keinen eigenen Namen.
pub(super) fn before_names() -> String {
    "Silvesterquiz".into()
}

impl Game {
    pub fn paint(&mut self, color: &str) -> AppResult<()> {
        let hex = color.strip_prefix('#').is_some_and(|c| c.len() == 6 && c.bytes().all(|b| b.is_ascii_hexdigit()));
        if !hex && !color.is_empty() {
            return Err(AppError::bad("Die Farbe sieht aus wie #1450b4."));
        }
        self.color = color.to_lowercase();
        Ok(())
    }

    pub fn rename(&mut self, name: &str) -> AppResult<()> {
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        if name.chars().count() > 30 || name.chars().any(char::is_control) {
            return Err(AppError::bad("Der Name hat höchstens 30 Zeichen."));
        }
        self.name = name;
        Ok(())
    }
}
