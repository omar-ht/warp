//! A guard for a paste into a running program (fork only).
//!
//! When a program does not turn on bracketed paste, it reads each line break of a paste as
//! Enter. A paste of more than one line can then run commands at once, for example in `cat`,
//! a REPL or a command that reads stdin. The guard holds back such a paste the first time and
//! shows a toast. The same paste again in the same view, in [`CONFIRM_WINDOW`], goes through.
//!
//! A paste into the Warp input editor does not come here, because the editor only inserts the
//! text. A program that turns on bracketed paste (a modern shell, Claude Code, vim) is not
//! guarded, because it knows that the text is a paste.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Mutex;
use std::time::Duration;

use instant::Instant;

use warpui::{AppContext, EntityId, SingletonEntity, WindowId};

use crate::view_components::{DismissibleToast, ToastFlavor};
use crate::workspace::ToastStack;

#[cfg(test)]
#[path = "paste_guard_tests.rs"]
mod tests;

/// The time in which the same paste again goes through.
pub const CONFIRM_WINDOW: Duration = Duration::from_secs(8);

/// The paste that the guard held back last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct HeldPaste {
    key: u64,
    at: Instant,
}

/// The state of the guard. Only one held paste is kept, because a paste is a user action.
#[derive(Debug, Default)]
pub struct PasteGuard {
    held: Option<HeldPaste>,
}

/// What to do with a paste.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PasteDecision {
    /// Send the paste to the program.
    Send,
    /// Do not send the paste. Show the text to the user.
    HoldBack(String),
}

impl PasteGuard {
    /// Decides what to do with a paste of `text` into the program of the view `view`.
    pub fn check(
        &mut self,
        view: EntityId,
        text: &str,
        bracketed_paste: bool,
        now: Instant,
    ) -> PasteDecision {
        let breaks = line_break_count(text);
        if bracketed_paste || breaks == 0 || text.trim().is_empty() {
            return PasteDecision::Send;
        }

        let key = paste_key(view, text);
        if let Some(held) = self.held.take()
            && held.key == key
            && now.duration_since(held.at) <= CONFIRM_WINDOW
        {
            return PasteDecision::Send;
        }

        self.held = Some(HeldPaste { key, at: now });
        PasteDecision::HoldBack(warning_text(breaks))
    }
}

/// Counts the line breaks that a program reads as Enter. "\r\n" counts as one.
pub fn line_break_count(text: &str) -> usize {
    text.replace("\r\n", "\n")
        .chars()
        .filter(|c| *c == '\n' || *c == '\r')
        .count()
}

fn paste_key(view: EntityId, text: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    view.hash(&mut hasher);
    text.hash(&mut hasher);
    hasher.finish()
}

fn warning_text(breaks: usize) -> String {
    let what = if breaks == 1 {
        "1 line break".to_owned()
    } else {
        format!("{breaks} line breaks")
    };
    format!(
        "Paste stopped: the text has {what}, and the running program reads each one as Enter. \
         Paste again in {} seconds to send it.",
        CONFIRM_WINDOW.as_secs()
    )
}

static GUARD: Mutex<PasteGuard> = Mutex::new(PasteGuard { held: None });

/// Returns true when the paste must not go to the program. Then it shows a toast in the window.
pub fn hold_back_paste(
    view: EntityId,
    text: &str,
    bracketed_paste: bool,
    window_id: WindowId,
    ctx: &mut AppContext,
) -> bool {
    let decision = match GUARD.lock() {
        Ok(mut guard) => guard.check(view, text, bracketed_paste, Instant::now()),
        // A poisoned lock must not block all pastes.
        Err(_) => PasteDecision::Send,
    };
    match decision {
        PasteDecision::Send => false,
        PasteDecision::HoldBack(warning) => {
            ToastStack::handle(ctx).update(ctx, |toast_stack, ctx| {
                toast_stack.add_ephemeral_toast(
                    DismissibleToast::new(warning, ToastFlavor::Default),
                    window_id,
                    ctx,
                );
            });
            true
        }
    }
}
