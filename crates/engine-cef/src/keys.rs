//! Translates key events of CEF, which use the key codes of Windows on every system.

use cef::{KeyEvent, KeyEventType, sys::cef_event_flags_t};
use meow_core::{Key, KeyPress};

const COMMAND: cef_event_flags_t = if cfg!(target_os = "macos") {
    cef_event_flags_t::EVENTFLAG_COMMAND_DOWN
} else {
    cef_event_flags_t::EVENTFLAG_CONTROL_DOWN
};

fn has(event: &KeyEvent, flag: cef_event_flags_t) -> bool {
    event.modifiers & flag_bits(flag) != 0
}

/// The key and its modifiers, if the event is the press of a key that shortcuts can use.
pub(crate) fn pressed(event: &KeyEvent) -> Option<KeyPress> {
    if event.type_ != KeyEventType::RAWKEYDOWN {
        return None;
    }
    let alt_graph = has(event, cef_event_flags_t::EVENTFLAG_ALTGR_DOWN);
    let alt = alt_graph || has(event, cef_event_flags_t::EVENTFLAG_ALT_DOWN);
    // Alt and digits of the number pad type characters on Windows.
    let digit = number_pad_digit(event.windows_key_code).filter(|_| !alt);
    Some(KeyPress {
        key: digit.or_else(|| key(event.windows_key_code))?,
        command: has(event, COMMAND),
        control: cfg!(target_os = "macos") && has(event, cef_event_flags_t::EVENTFLAG_CONTROL_DOWN),
        shift: has(event, cef_event_flags_t::EVENTFLAG_SHIFT_DOWN),
        alt,
        alt_graph,
    })
}

/// Whether the key was held down for a while already.
pub(crate) fn is_repeated(event: &KeyEvent) -> bool {
    has(event, cef_event_flags_t::EVENTFLAG_IS_REPEAT)
}

pub(crate) fn is_escape(event: &KeyEvent) -> bool {
    event.type_ == KeyEventType::RAWKEYDOWN && event.windows_key_code == 0x1B
}

/// Whether Shift is held, if the event is the press of Enter.
pub(crate) fn enter(event: &KeyEvent) -> Option<bool> {
    let is_enter = event.type_ == KeyEventType::RAWKEYDOWN && event.windows_key_code == 0x0D;
    is_enter.then(|| has(event, cef_event_flags_t::EVENTFLAG_SHIFT_DOWN))
}

/// The bindings use a signed type on Windows and an unsigned one elsewhere.
#[cfg_attr(
    not(target_os = "windows"),
    expect(clippy::useless_conversion, reason = "needed on Windows")
)]
fn flag_bits(flag: cef_event_flags_t) -> u32 {
    u32::try_from(flag.0).unwrap_or_default()
}

/// Those for characters are where an American keyboard has them.
const NAMED: [(i32, &str); 22] = [
    (0x08, "Backspace"),
    (0x09, "Tab"),
    (0x0D, "Enter"),
    (0x1B, "Escape"),
    (0x20, "Space"),
    (0x21, "PageUp"),
    (0x22, "PageDown"),
    (0x23, "End"),
    (0x24, "Home"),
    (0x25, "Left"),
    (0x26, "Up"),
    (0x27, "Right"),
    (0x28, "Down"),
    (0x2D, "Insert"),
    (0x2E, "Delete"),
    (0xBB, "Plus"),
    (0x6B, "Plus"),
    (0xBC, "Comma"),
    (0xBD, "Minus"),
    (0x6D, "Minus"),
    (0xBE, "Period"),
    (0xBF, "Slash"),
];
const FIRST_FUNCTION_KEY: i32 = 0x70;
const LAST_FUNCTION_KEY: i32 = 0x87;

fn key(code: i32) -> Option<Key> {
    match code {
        0x30..=0x39 | 0x41..=0x5A => Some(Key::Character(char::from(u8::try_from(code).ok()?))),
        FIRST_FUNCTION_KEY..=LAST_FUNCTION_KEY => {
            Key::function(usize::try_from(code - FIRST_FUNCTION_KEY + 1).ok()?)
        }
        _ => {
            let (_, name) = NAMED.iter().find(|(known, _)| *known == code)?;
            Key::from_name(name)
        }
    }
}

fn number_pad_digit(code: i32) -> Option<Key> {
    const ZERO: i32 = 0x60;
    let digit = u32::try_from(code.checked_sub(ZERO)?).ok()?;
    char::from_digit(digit, 10).map(Key::Character)
}

/// The first code that belongs to a key.
pub(crate) fn code(wanted: Key) -> Option<i32> {
    let mut codes = 0..=0xFF;
    codes.find(|code| key(*code) == Some(wanted))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_become_keys() {
        assert_eq!(key(0x54), Some(Key::Character('T')));
        assert_eq!(key(0x31), Some(Key::Character('1')));
        assert_eq!(key(0x74), Key::from_name("F5"));
        assert_eq!(key(0x78), Key::from_name("F9"));
        assert_eq!(key(0x0D), Key::from_name("Enter"));
        assert_eq!(key(0x10), None);
        assert_eq!(number_pad_digit(0x60), Some(Key::Character('0')));
        assert_eq!(number_pad_digit(0x6A), None);
        assert_eq!(code(Key::Character('T')), Some(0x54));
    }
}
