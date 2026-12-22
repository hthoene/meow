//! Commands of modules in context menus and behind keyboard shortcuts.

use std::sync::{Mutex, mpsc};

use meow_module_api::{
    ApiVersion, Context, Event, Manifest, Module, ModuleEntry, Result, Shortcut,
    contribute::{Command, Contributions, MenuEntry as Declared, MenuLocation},
    ui::CommandSource,
};

use super::fixture::Fixture;
use crate::{
    ClickTarget, EventHandler, Key, KeyPress, MenuAction, TabEvent, TabId, WindowEvent, WindowId,
};

type Call = (String, CommandSource, Option<String>);

/// Where the module below tells what it was asked to do.
static CALLS: Mutex<Option<mpsc::Sender<Call>>> = Mutex::new(None);

struct Reader;

impl Module for Reader {
    fn on_event(&mut self, _: &Context, event: &Event) -> Result<()> {
        if let Event::CommandInvoked(call) = event {
            let call = (call.command.clone(), call.source, call.link_url.clone());
            let calls = CALLS.lock().unwrap();
            calls.as_ref().unwrap().send(call).unwrap();
        }
        Ok(())
    }
}

fn manifest() -> Manifest {
    Manifest::new("reader", "Reader", "1.0.0", ApiVersion::CURRENT).contributes(
        Contributions::new()
            .commands([
                Command::new("keep", "Keep link"),
                Command::new("read", "Read page")
                    .shortcut("Mod+Shift+E".parse::<Shortcut>().unwrap()),
            ])
            .menus([
                Declared::new(MenuLocation::Link, "keep"),
                Declared::new(MenuLocation::Page, "read"),
            ]),
    )
}

const ENTRY: ModuleEntry = ModuleEntry::new(manifest, || Box::new(Reader));

#[test]
fn modules_get_what_the_user_chose() {
    let (sender, calls) = mpsc::channel();
    *CALLS.lock().unwrap() = Some(sender);
    let mut fixture = Fixture::with_modules(&[ENTRY]);

    let target = ClickTarget {
        link: Some("https://example.org/".to_owned()),
        ..ClickTarget::default()
    };
    let mut menu = fixture.browser.page_menu(TabId(1), &target);
    assert_eq!(menu.len(), 1);
    let MenuAction::Invoke(choice) = menu.remove(0).action else {
        panic!("the entry opens another menu");
    };
    fixture.tab(1, TabEvent::MenuChosen { choice, target });
    let link = Some("https://example.org/".to_owned());
    let expected = ("keep".to_owned(), CommandSource::Menu, link);
    assert_eq!(calls.recv().unwrap(), expected);

    let key = KeyPress {
        key: Key::Character('E'),
        command: true,
        control: false,
        shift: true,
        alt: false,
        alt_graph: false,
    };
    assert!(fixture.browser.uses_key(WindowId(1), key));
    fixture.window(1, WindowEvent::Shortcut(key));
    let expected = ("read".to_owned(), CommandSource::Shortcut, None);
    assert_eq!(calls.recv().unwrap(), expected);
    let typed = KeyPress {
        alt: true,
        alt_graph: true,
        ..key
    };
    assert!(!fixture.browser.uses_key(WindowId(1), typed));
}
