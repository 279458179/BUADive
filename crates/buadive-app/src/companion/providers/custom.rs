//! Standalone OpenAI-compatible Custom channel provider card.
//!
//! The channel has its own credentials and Base URL, independent from the
//! built-in OpenAI-compatible presets.

use super::super::*;
use super::ByokUi;

fn key_edit(s: &CompanionState) -> &TextEdit {
    &s.openai_key_edit
}

fn key_edit_mut(s: &mut CompanionState) -> &mut TextEdit {
    &mut s.openai_key_edit
}

fn url_edit(s: &CompanionState) -> &TextEdit {
    &s.openai_url_edit
}

fn url_edit_mut(s: &mut CompanionState) -> &mut TextEdit {
    &mut s.openai_url_edit
}

pub(super) const UI: ByokUi = ByokUi {
    key_label: "Custom channel API key",
    key_placeholder: "Your API key",
    key_edit,
    key_edit_mut,
    endpoint_label: "Base URL",
    url_placeholder: "https://example.com/v1",
    url_edit: Some(url_edit),
    url_edit_mut: Some(url_edit_mut),
    url_note: None,
    presets: &[],
    extras: super::no_extras,
};
