//! Several accounts on one website.

use meow_ui_protocol::{AccountCommand, UiEvent};

use super::Profile;
use crate::{WindowId, engine::Engine};

impl<E: Engine> Profile<E> {
    pub(super) fn account_command(&mut self, window: WindowId, command: &AccountCommand) {
        // Without a second storage in the engine, no website can have several accounts.
        if matches!(command, AccountCommand::Describe) {
            self.emit(window, &UiEvent::Accounts { menu: None });
        }
    }
}
