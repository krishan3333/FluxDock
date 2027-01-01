//! Assistants on the web, a click away. Their pages open in the user's own
//! browser; the dock itself sends them nothing.

use serde::{Deserialize, Serialize};

use crate::{
    clipboard::Content,
    platform::{actions, clipboard},
    utils::{address::encode, Result},
};

/// In the order they are shown in until the user arranges them. Named the same
/// in `src/utils/assistants.ts`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Assistant {
    ChatGpt,
    Claude,
    Gemini,
    Copilot,
    Perplexity,
    Grok,
    DeepSeek,
    Mistral,
    NotebookLm,
    Poe,
    Qwen,
    Kimi,
    MetaAi,
    HuggingFace,
}

/// Windows opens no longer ones.
const LONGEST_ADDRESS: usize = 2000;
const LONGEST_QUESTION: usize = 8000;

impl Assistant {
    /// The only pages that can be opened from here.
    fn page(self) -> &'static str {
        match self {
            Self::ChatGpt => "https://chatgpt.com/",
            Self::Claude => "https://claude.ai/new",
            Self::Gemini => "https://gemini.google.com/app",
            Self::Copilot => "https://copilot.microsoft.com/",
            Self::Perplexity => "https://www.perplexity.ai/",
            Self::Grok => "https://grok.com/",
            Self::DeepSeek => "https://chat.deepseek.com/",
            Self::Mistral => "https://chat.mistral.ai/chat",
            Self::NotebookLm => "https://notebooklm.google.com/",
            Self::Poe => "https://poe.com/",
            Self::Qwen => "https://chat.qwen.ai/",
            Self::Kimi => "https://www.kimi.com/",
            Self::MetaAi => "https://www.meta.ai/",
            Self::HuggingFace => "https://huggingface.co/chat/",
        }
    }

    /// For those that take a question in their address.
    fn question_page(self) -> Option<&'static str> {
        match self {
            Self::ChatGpt => Some("https://chatgpt.com/?q="),
            Self::Claude => Some("https://claude.ai/new?q="),
            Self::Copilot => Some("https://copilot.microsoft.com/?q="),
            Self::Perplexity => Some("https://www.perplexity.ai/search?q="),
            Self::Grok => Some("https://grok.com/?q="),
            Self::Mistral => Some("https://chat.mistral.ai/chat?q="),
            Self::HuggingFace => Some("https://huggingface.co/chat/?q="),
            _ => None,
        }
    }

    /// What to open, and whether the question is in it.
    fn address(self, question: &str) -> (String, bool) {
        let with_question = self
            .question_page()
            .filter(|_| !question.is_empty())
            .map(|page| format!("{page}{}", encode(question)))
            .filter(|address| address.len() <= LONGEST_ADDRESS);
        match with_question {
            Some(address) => (address, true),
            None => (self.page().to_owned(), false),
        }
    }
}

/// Opens an assistant. Returns whether the question had to be copied, because
/// it cannot be given along.
#[tauri::command(async)]
pub fn ask_assistant(assistant: Assistant, question: String) -> Result<bool> {
    let question: String = question.trim().chars().take(LONGEST_QUESTION).collect();
    let (address, asked) = assistant.address(&question);
    let copy = !question.is_empty() && !asked;
    if copy {
        clipboard::write(&Content::Text(question))?;
    }
    actions::open_address(&address)?;
    Ok(copy)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn questions_are_encoded_or_left_to_the_clipboard() {
        let ask = |assistant: Assistant, question: &str| assistant.address(question);
        assert_eq!(
            ask(Assistant::ChatGpt, "a & b?"),
            ("https://chatgpt.com/?q=a%20%26%20b%3F".into(), true)
        );
        let page = |assistant: Assistant| (assistant.page().to_owned(), false);
        assert_eq!(ask(Assistant::ChatGpt, ""), page(Assistant::ChatGpt));
        assert_eq!(ask(Assistant::Gemini, "a"), page(Assistant::Gemini));
        let long = "\u{e9}".repeat(400);
        assert_eq!(ask(Assistant::Claude, &long), page(Assistant::Claude));
    }

    #[test]
    fn a_question_goes_to_the_same_site_as_the_page() {
        let host = |address: &str| address.split('/').nth(2).map(str::to_owned);
        for name in [
            "chatGpt",
            "claude",
            "gemini",
            "copilot",
            "perplexity",
            "grok",
            "deepSeek",
            "mistral",
            "notebookLm",
            "poe",
            "qwen",
            "kimi",
            "metaAi",
            "huggingFace",
        ] {
            let assistant: Assistant = serde_json::from_value(name.into()).unwrap();
            assert!(assistant.page().starts_with("https://"));
            if let Some(page) = assistant.question_page() {
                assert_eq!(host(page), host(assistant.page()), "{name}");
            }
        }
    }
}
