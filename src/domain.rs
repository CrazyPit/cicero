//! The words the rest of the program speaks: quick actions, and the text to work on. No work is done here.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

/// An instruction the user needs often. The first nine have the keys ⌘1 to ⌘9.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuickAction {
    /// Tells one action from another.
    pub id: String,
    /// What the button says.
    pub name: String,
    /// What the model is asked to do.
    pub prompt: String,
}

/// The window could not tell these actions apart.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ActionError {
    /// An action has no id.
    #[error("the action “{0}” needs an id")]
    NoId(String),
    /// Two actions have the same id.
    #[error("two actions have the id “{0}”")]
    SameId(String),
}

/// Checks the actions the user wants to keep.
pub(crate) fn check_actions(actions: &[QuickAction]) -> Result<(), ActionError> {
    let mut seen = BTreeSet::new();
    for action in actions {
        if action.id.trim().is_empty() {
            return Err(ActionError::NoId(action.name.clone()));
        }
        if !seen.insert(action.id.as_str()) {
            return Err(ActionError::SameId(action.id.clone()));
        }
    }
    Ok(())
}

/// Where the text in the window came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TextOrigin {
    /// It was selected in the application in front.
    Selection,
    /// Nothing was selected, so it is what the user copied last.
    Clipboard,
    /// There was neither. The user types it.
    Empty,
}

/// The text to work on, as it was when the hotkey fired.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CapturedText {
    /// The text.
    pub text: String,
    /// Where it came from.
    pub origin: TextOrigin,
    /// Why the selection could not be read, for the user. The text is then what was copied last, and
    /// without a word the user would take it for the selection.
    pub problem: Option<String>,
}

impl CapturedText {
    /// Takes the selection, or else the clipboard.
    #[must_use]
    pub fn choose(selection: String, clipboard: String) -> Self {
        let (text, origin) = if !selection.is_empty() {
            (selection, TextOrigin::Selection)
        } else if !clipboard.is_empty() {
            (clipboard, TextOrigin::Clipboard)
        } else {
            (String::new(), TextOrigin::Empty)
        };
        Self {
            text,
            origin,
            problem: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn action(id: &str) -> QuickAction {
        QuickAction {
            id: id.to_owned(),
            name: "Name".to_owned(),
            prompt: String::new(),
        }
    }

    #[test]
    fn the_selection_goes_before_the_clipboard() {
        let choose = |selection: &str, clipboard: &str| {
            let chosen = CapturedText::choose(selection.to_owned(), clipboard.to_owned());
            (chosen.text, chosen.origin)
        };

        assert_eq!(choose("a", "b"), ("a".to_owned(), TextOrigin::Selection));
        assert_eq!(choose(" ", "b"), (" ".to_owned(), TextOrigin::Selection));
        assert_eq!(choose("", "b"), ("b".to_owned(), TextOrigin::Clipboard));
        assert_eq!(choose("", ""), (String::new(), TextOrigin::Empty));
    }

    #[test]
    fn the_window_gets_the_origin_as_a_word() {
        let captured = CapturedText::choose("a".to_owned(), String::new());

        assert_eq!(
            serde_json::to_string(&captured).unwrap(),
            r#"{"text":"a","origin":"selection","problem":null}"#
        );
    }

    #[test]
    fn actions_have_ids_of_their_own() {
        assert_eq!(check_actions(&[action("a"), action("b")]), Ok(()));
        assert_eq!(
            check_actions(&[action("a"), action("a")]),
            Err(ActionError::SameId("a".to_owned()))
        );
        assert_eq!(
            check_actions(&[action(" ")]),
            Err(ActionError::NoId("Name".to_owned()))
        );
    }
}
