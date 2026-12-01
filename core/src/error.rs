//! Forme unique des erreurs rendues aux appelants (AD-21) : `{code, message, step?}`.

use serde::Serialize;

/// Erreur telle qu'elle sort du noyau : code stable `domaine.cause`, message en
/// français, et numéro d'étape (à partir de 1) quand l'erreur vient d'un plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ErrorReport {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<usize>,
}

impl ErrorReport {
    /// Erreur sans étape, à partir d'un code et d'un message.
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        ErrorReport {
            code: code.into(),
            message: message.into(),
            step: None,
        }
    }

    /// Rattache l'erreur à une étape d'un plan.
    pub fn at_step(mut self, step: usize) -> Self {
        self.step = Some(step);
        self
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::registry::RegistryError;

    use super::*;

    #[test]
    fn a_registry_error_has_no_step_in_its_json() {
        let report = ErrorReport::from(RegistryError::UnknownCommand("a.b".into()));
        let v = serde_json::to_value(&report).unwrap();
        assert_eq!(v["code"], "registry.unknown_command");
        assert!(v.get("step").is_none());
        assert!(v["message"].as_str().unwrap().contains("a.b"));
    }

    #[test]
    fn a_step_is_rendered_from_one() {
        let report = ErrorReport::from(RegistryError::InvalidParams("x".into())).at_step(2);
        assert_eq!(serde_json::to_value(&report).unwrap()["step"], json!(2));
    }
}
