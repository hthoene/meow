use meow_ui_protocol::{MessageReply, PageText};

/// Identifies a request within its tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DialogId(pub u64);

/// Something waits until the user answers, which leads to
/// [`Engine::answer_dialog`](crate::Engine::answer_dialog).
#[derive(PartialEq, Eq)]
#[expect(
    missing_debug_implementations,
    reason = "addresses must not be printed"
)]
pub struct DialogRequest {
    pub id: DialogId,
    pub kind: DialogKind,
}

#[derive(PartialEq, Eq)]
#[expect(
    missing_debug_implementations,
    reason = "addresses must not be printed"
)]
pub enum DialogKind {
    /// The page stands still until then.
    Message {
        /// Of the frame that wants it, which can belong to another website than the page.
        origin: String,
        text: PageText,
        reply: MessageReply,
    },
    /// The page has something to lose.
    Leave {
        /// Whether the tab closes. Otherwise another page takes its place.
        closes: bool,
    },
    /// A server wants to know who the user is.
    SignIn { origin: String, is_proxy: bool },
}
