//! Name des Quiz. Leer heißt: einfach „Quiz“, das entscheidet die Oberfläche.

use bauhaus_kit::{AppError, AppResult};

use super::Game;

/// Spiele von vor Version 0.1.4 hatten noch keinen eigenen Namen.
pub(super) fn before_names() -> String {
    "Silvesterquiz".into()
}

impl Game {
    pub fn rename(&mut self, name: &str) -> AppResult<()> {
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        if name.chars().count() > 30 || name.chars().any(char::is_control) {
            return Err(AppError::bad("Der Name hat höchstens 30 Zeichen."));
        }
        self.name = name;
        Ok(())
    }
}
