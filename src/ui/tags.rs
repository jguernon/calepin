//! Hashtag autocomplete: typing `#` in a note offers the existing hashtags,
//! most used first, filtered by what follows the `#`.

use std::cell::RefCell;
use std::rc::Rc;

use anyhow::Result;
use gpui::{App, Task, Window};
use gpui_component::input::{CompletionProvider, Rope, RopeExt};
use lsp_types::{CompletionContext, CompletionItem, CompletionItemKind, CompletionResponse, CompletionTextEdit, TextEdit};

/// Shared with the app, which refreshes it when notes change.
pub type TagList = Rc<RefCell<Vec<(String, usize)>>>;

pub struct TagCompletion {
    pub tags: TagList,
}

impl CompletionProvider for TagCompletion {
    fn completions(
        &self,
        rope: &Rope,
        offset: usize,
        _trigger: CompletionContext,
        _window: &mut Window,
        _cx: &mut App,
    ) -> Task<Result<CompletionResponse>> {
        // Only the current line matters: no need to copy the whole note.
        let line_start = rope.slice(..offset).to_string().rfind('\n').map(|i| i + 1).unwrap_or(0);
        let line = rope.slice(line_start..offset).to_string();
        let Some((start, typed)) = calepin::analysis::tag_prefix_at(&line, line.len()) else {
            return Task::ready(Ok(CompletionResponse::Array(vec![])));
        };
        let typed_lower = typed.to_lowercase();
        let start_pos = rope.offset_to_position(line_start + start);
        let end_pos = rope.offset_to_position(offset);
        let items: Vec<CompletionItem> = self
            .tags
            .borrow()
            .iter()
            .filter(|(t, _)| t.starts_with(&typed_lower) && *t != typed_lower)
            .take(12)
            .map(|(t, n)| CompletionItem {
                label: format!("#{t}"),
                filter_text: Some(format!("#{t}")),
                kind: Some(CompletionItemKind::KEYWORD),
                detail: Some(format!("{n}")),
                text_edit: Some(CompletionTextEdit::Edit(TextEdit {
                    range: lsp_types::Range { start: start_pos, end: end_pos },
                    new_text: format!("#{t} "),
                })),
                ..Default::default()
            })
            .collect();
        Task::ready(Ok(CompletionResponse::Array(items)))
    }

    fn is_completion_trigger(&self, _offset: usize, new_text: &str, _cx: &mut App) -> bool {
        // Typing letters after a `#` keeps the menu updated; completions()
        // returns nothing when the cursor is not in a hashtag.
        new_text.chars().all(|c| c == '#' || c.is_alphanumeric() || c == '_' || c == '-' || c == '/')
    }
}
