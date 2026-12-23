//! Takes what the user types into a find bar that is still loading.
//!
//! The bar is a page, which needs a moment until it can have the keyboard focus. The website would get the
//! keys until then. A text field of Chromium's own interface exists at once and handles them like any
//! other field, including input methods. The bar takes over its text and then replaces it.

use cef::{
    CefString, DockingMode, ImplOverlayController, ImplTextfield, ImplTextfieldDelegate, ImplView,
    ImplViewDelegate, ImplWindow, KeyEvent, OverlayController, Rect, Textfield, TextfieldDelegate,
    View, Window, WrapTextfieldDelegate, rc::Rc, textfield_create, wrap_textfield_delegate,
};
use meow_core::{FindCommand, FindText, TabEvent, TabId};

use crate::{chrome_keys, client::Role, commands, keys, state};

/// The user does not notice a single pixel in the colour of the window. Chromium gives no focus to what is
/// hidden or empty.
const PLACE: Rect = Rect {
    x: 0,
    y: 0,
    width: 1,
    height: 1,
};

#[derive(Clone)]
pub(crate) struct EarlyTyping {
    field: Textfield,
    overlay: OverlayController,
}

impl EarlyTyping {
    /// Begins with this text, which the first character replaces.
    pub(crate) fn begin(window: &Window, tab: TabId, text: &str) -> Option<Self> {
        let field = textfield_create(Some(&mut Typing::new(tab)))?;
        field.set_background_color(window.background_color());
        field.set_text(Some(&CefString::from(text)));
        field.select_all(0);
        let mut content = View::from(&field);
        let overlay = window.add_overlay_view(Some(&mut content), DockingMode::CUSTOM, 1)?;
        overlay.set_bounds(Some(&PLACE));
        overlay.set_visible(1);
        field.request_focus();
        Some(Self { field, overlay })
    }

    pub(crate) fn has_focus(&self) -> bool {
        self.field.has_focus() != 0
    }

    /// Must not happen while the field handles a key.
    pub(crate) fn end(&self) {
        self.overlay.destroy();
    }
}

/// What a key asks the find bar for, apart from the text.
fn find_command(event: &KeyEvent) -> Option<FindCommand> {
    if keys::is_escape(event) {
        return Some(FindCommand::Close);
    }
    keys::enter(event).map(|with_shift| {
        if with_shift {
            FindCommand::Previous
        } else {
            FindCommand::Next
        }
    })
}

wrap_textfield_delegate! {
    struct Typing {
        tab: TabId,
    }

    impl ViewDelegate {}

    impl TextfieldDelegate {
        fn on_key_event(
            &self,
            _textfield: Option<&mut Textfield>,
            event: Option<&KeyEvent>,
        ) -> i32 {
            let Some(event) = event else { return 0 };
            if let Some(command) = find_command(event) {
                state::with(|state| state.emit_for_tab(self.tab, TabEvent::FindTyped(command)));
                return 1;
            }
            let window = state::with(|state| state.window_of(self.tab)).flatten();
            let is_used = commands::use_key(Role::FindBar(self.tab), event)
                || window.is_some_and(|window| chrome_keys::pass_on(window.id, event));
            is_used.into()
        }

        fn on_after_user_action(&self, textfield: Option<&mut Textfield>) {
            // Something is only selected as long as nothing was typed.
            let Some(field) = textfield.filter(|field| field.has_selection() == 0) else {
                return;
            };
            let text = FindText(CefString::from(&field.text()).to_string());
            let command = FindCommand::Search { text };
            state::with(|state| state.emit_for_tab(self.tab, TabEvent::FindTyped(command)));
        }
    }
}
