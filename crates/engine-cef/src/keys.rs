//! Translates key events of CEF, which use the key codes of Windows on every system.

use cef::{KeyEvent, KeyEventType, sys::cef_event_flags_t};
use meow_core::{Key, KeyPress};

const COMMAND: cef_event_flags_t = if cfg!(target_os = "macos") {
    cef_event_flags_t::EVENTFLAG_COMMAND_DOWN
} else {
    cef_event_flags_t::EVENTFLAG_CONTROL_DOWN
};

/// The key and its modifiers, if the event is the press of a key that shortcuts use.
pub(crate) fn pressed(event: &KeyEvent) -> Option<KeyPress> {
    if event.type_ != KeyEventType::RAWKEYDOWN {
        return None;
    }
    let has = |flag: cef_event_flags_t| event.modifiers & flag_bits(flag) != 0;
    Some(KeyPress {
        key: key(event.windows_key_code)?,
        command: has(COMMAND),
        shift: has(cef_event_flags_t::EVENTFLAG_SHIFT_DOWN),
        alt: has(cef_event_flags_t::EVENTFLAG_ALT_DOWN)
            || has(cef_event_flags_t::EVENTFLAG_ALTGR_DOWN),
    })
}

pub(crate) fn is_escape(event: &KeyEvent) -> bool {
    event.type_ == KeyEventType::RAWKEYDOWN && event.windows_key_code == 0x1B
}

/// The bindings use a signed type on Windows and an unsigned one elsewhere.
#[cfg_attr(
    not(target_os = "windows"),
    expect(clippy::useless_conversion, reason = "needed on Windows")
)]
fn flag_bits(flag: cef_event_flags_t) -> u32 {
    u32::try_from(flag.0).unwrap_or_default()
}

fn key(code: i32) -> Option<Key> {
    Some(match code {
        0x09 => Key::Tab,
        0x21 => Key::PageUp,
        0x22 => Key::PageDown,
        0x25 => Key::Left,
        0x27 => Key::Right,
        0x30..=0x39 | 0x41..=0x5A => Key::Character(char::from(u8::try_from(code).ok()?)),
        0x73 => Key::F4,
        0x74 => Key::F5,
        0x75 => Key::F6,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_become_keys() {
        assert_eq!(key(0x54), Some(Key::Character('T')));
        assert_eq!(key(0x31), Some(Key::Character('1')));
        assert_eq!(key(0x74), Some(Key::F5));
        assert_eq!(key(0x0D), None);
    }
}
