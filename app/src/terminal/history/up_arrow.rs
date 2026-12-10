use std::collections::HashSet;

use warpui::{AppContext, SingletonEntity};

use super::History;
use crate::input_suggestions::HistoryInputSuggestion;
use crate::suggestions::ignored_suggestions_model::{IgnoredSuggestionsModel, SuggestionType};
use crate::terminal::model::session::SessionId;

impl History {
    pub(crate) fn up_arrow_commands<'a>(
        &'a self,
        session_id: Option<SessionId>,
        ctx: &AppContext,
    ) -> Vec<HistoryInputSuggestion<'a>> {
        let ignored_suggestions = ctx
            .has_singleton_model::<IgnoredSuggestionsModel>()
            .then(|| IgnoredSuggestionsModel::as_ref(ctx));
        let mut suggestions: Vec<_> = session_id
            .and_then(|session_id| self.commands(session_id))
            .unwrap_or_default()
            .into_iter()
            .filter(|entry| {
                ignored_suggestions.is_none_or(|ignored_suggestions| {
                    !ignored_suggestions.is_ignored(&entry.command, SuggestionType::ShellCommand)
                })
            })
            .map(|entry| HistoryInputSuggestion { entry })
            .collect();
        suggestions.sort_by(|a, b| a.cmp(b, session_id));

        let mut seen = HashSet::new();
        suggestions.reverse();
        suggestions.retain(|suggestion| {
            let command = suggestion.normalized_text();
            !command.is_empty() && seen.insert(command)
        });
        suggestions.reverse();
        suggestions
    }
}

#[cfg(test)]
#[path = "up_arrow_tests.rs"]
mod tests;
