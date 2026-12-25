//! Checks that what lies above a page really covers it: the menu of a tab, the suggestions of the address bar
//! and the image of a dragged tab. The last two never get the focus, which would bring them to the front. The
//! card with a question of the page must not take it either.

use serde_json::{Value, json};

use super::{
    Start, close,
    page::evaluate,
    profiles::{EMPTY, INTERFACE, send, target, wait_for_windows},
    screen::{self, SELECT_SCREEN, WHITE},
    supervise, targets, wait, wait_for_end,
};
use crate::error::Error;

const TAB_MENU: &str = "meow://ui/tab-menu.html";
const SUGGESTIONS: &str = "meow://ui/suggestions.html";
const DRAG_IMAGE: &str = "meow://ui/drag-image.html";
/// Puts the keyboard into the address bar, and counts how often the interface loses it from then on.
const TYPE_ADDRESS: &str = "\
(() => {
  document.getElementById('address').focus();
  if (!document.hasFocus()) return false;
  window.lostFocus = 0;
  window.addEventListener('blur', () => { window.lostFocus += 1; });
  return true;
})()";
const ASK: &str = "navigator.geolocation.getCurrentPosition(() => {}); true";
const IS_CARD_OPEN: &str = "document.getElementById('question').hasAttribute('data-open')";
const IS_TYPING: &str = "\
document.hasFocus() && window.lostFocus === 0 && document.activeElement.id === 'address'";
/// Where the window is on the screen.
const PLACE: &str = "[screenX, screenY, innerWidth, innerHeight]";

pub(super) fn check(start: &Start<'_>, address: &str) -> Result<(), Error> {
    screen::use_dark_mode(start)?;
    let [page, other] = ["above-page", "other"].map(|name| format!("{address}/{name}"));
    let meow = start.meow(&[SELECT_SCREEN.to_owned(), page.clone(), other.clone()])?;
    supervise(meow, |meow| {
        // Chromium itself puts the menu and the list above the pages that were created in the same window. The
        // first tab of the program therefore moves to a new one.
        wait("the other page", || target(start, &other))?;
        send(start, &json!({ "type": "activateTab", "id": 2 }))?;
        screen::watch(start, &other)?;
        send_to(
            start,
            "transfer",
            &json!({ "type": "move", "id": 1, "window": null }),
        )?;
        wait_for_windows(start, 2)?;
        // A menu closes when the new window takes the focus.
        wait("the focus in the new window", || {
            let page = target(start, &page)?;
            (evaluate(start.devtools, &page, "document.hasFocus()")? == true).then_some(())
        })?;
        // That tab appeared last, so Chromium would put the menu right above it.
        open_tab_menu(start, &other)?;
        expect_above(start, &other, TAB_MENU)?;
        close(start.devtools, "url", &other)?;
        wait_for_windows(start, 1)?;
        // Its page comes to the front after the window with the list is there.
        send_to(start, "suggestions", &json!({ "type": "prepare" }))?;
        wait("the page with the list", || target(start, SUGGESTIONS))?;
        send(start, &json!({ "type": "newTab" }))?;
        wait("an empty tab", || target(start, EMPTY))?;
        send(start, &json!({ "type": "activateTab", "id": 1 }))?;
        screen::watch(start, &page)?;

        // An address bar in the middle of the page.
        let place = json!({ "x": 100, "y": 200, "width": 300, "height": 30 });
        let find =
            json!({ "type": "find", "tab": 1, "number": 1, "text": "127.0.0.1", "place": place });
        send_to(start, "suggestions", &find)?;
        expect_above(start, &page, SUGGESTIONS)?;
        send_to(start, "suggestions", &json!({ "type": "hide" }))?;

        let pointer = json!({ "x": 100, "y": 300 });
        let drag =
            json!({ "type": "drag", "id": 1, "pointer": pointer, "width": 200, "height": 40 });
        send_to(start, "transfer", &drag)?;
        expect_above(start, &page, DRAG_IMAGE)?;
        send_to(start, "transfer", &json!({ "type": "cancel" }))?;

        // The other systems have no window manager here, so the focused window would cover the page, and
        // Chromium asks nothing for a page that nobody sees.
        if cfg!(windows) {
            ask_while_typing(start, &page)?;
        }

        for page in [EMPTY, &page] {
            close(start.devtools, "url", page)?;
        }
        wait_for_end(meow)
    })
}

fn ask_while_typing(start: &Start<'_>, page: &str) -> Result<(), Error> {
    let interface = |script| evaluate(start.devtools, &target(start, INTERFACE)?, script);
    let expect = |name, script| {
        wait(name, || {
            interface(script).filter(|answer| *answer == true).map(drop)
        })
    };
    send(start, &json!({ "type": "focusInterface" }))?;
    expect("the focus in the address bar", TYPE_ADDRESS)?;
    wait("a page that asks for the location", || {
        evaluate(start.devtools, &target(start, page)?, ASK)
    })?;
    std::thread::sleep(std::time::Duration::from_secs(3));
    eprintln!("STATE {:?} {:?}", interface("[document.getElementById('question').hidden, document.getElementById('question').outerHTML.slice(0,200), document.documentElement.outerHTML.slice(0,300), document.hasFocus(), window.lostFocus, document.getElementById('address').value].join(' | ')"), evaluate(start.devtools, &target(start, page).unwrap(), "navigator.permissions.query({name:'geolocation'}).then(r=>r.state+' '+location.href+' '+document.visibilityState+' '+isSecureContext)"));
    for t in targets(start.devtools) { eprintln!("STATE target {} {}", t["type"], t["url"]); }
    expect("the card with the question", IS_CARD_OPEN)?;
    if interface(IS_TYPING) == Some(Value::Bool(true)) {
        Ok(())
    } else {
        Err(Error::Smoke(
            "the focus in the address bar beside the card".to_owned(),
        ))
    }
}

/// Clicks the tab of this page with the right button, whose menu opens in the middle of the page.
fn open_tab_menu(start: &Start<'_>, page: &str) -> Result<(), Error> {
    let name = page.rsplit('/').next().unwrap_or(page);
    let script = format!(
        "(() => {{
            const tabs = [...document.querySelectorAll('.meow-tab')];
            const tab = tabs.find((tab) => tab.textContent.includes('{name}'));
            tab?.dispatchEvent(new MouseEvent('contextmenu', {{ clientX: 100, clientY: 200 }}));
            return Boolean(tab);
        }})()"
    );
    wait("the window of a page", || {
        let targets = targets(start.devtools);
        let mut windows = targets.iter().filter(|target| target["url"] == INTERFACE);
        windows
            .any(|window| evaluate(start.devtools, window, &script) == Some(Value::Bool(true)))
            .then_some(())
    })
}

fn send_to(start: &Start<'_>, part: &str, command: &Value) -> Result<(), Error> {
    send(start, &json!({ "type": part, "command": command }))
}

/// The window has to be visible from its top to its bottom, and the page right below it.
fn expect_above(start: &Start<'_>, page: &str, window: &str) -> Result<(), Error> {
    wait(&format!("{window} above the page"), || {
        let place = evaluate(start.devtools, &target(start, window)?, PLACE)?;
        let [left, top, width, height] = serde_json::from_value::<[Value; 4]>(place).ok()?;
        // No text reaches the right edge.
        let points = format!(
            "[8, {height} - 8, {height} + 8]
                .map((y) => [{left} + {width} - 8 - screenX, {top} + y - screenY])"
        );
        let colors = screen::colors(start, page, &points)?;
        eprintln!("COLORS {window} {colors:?}");
        let is_page: Vec<_> = colors.iter().map(|color| color == WHITE).collect();
        (is_page == [false, false, true]).then_some(())
    })
}
