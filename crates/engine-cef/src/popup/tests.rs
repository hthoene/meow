use super::*;

#[test]
fn click_that_took_the_focus_from_a_menu_only_closes_it() {
    let button = |x| meow_core::Rect {
        x,
        y: 40.0,
        width: 30.0,
        height: 30.0,
    };
    let click = |pressed_at| Anchor {
        button: button(100.0),
        pressed_at,
    };
    let popup = Popup::default();
    popup.place.set(Some(Place {
        button: button(100.0),
        alignment: Alignment::End,
    }));
    popup.address.replace("meow://ui/menu.html".to_owned());
    assert!(!popup.is_dismissed_by("meow://ui/menu.html", &click(Some(1000.0))));

    popup.lost_focus_at.set(Some(1000.4));
    assert!(popup.is_dismissed_by("meow://ui/menu.html", &click(Some(1000.0))));
    // On Windows, the focus is gone before the click arrives.
    assert!(popup.is_dismissed_by("meow://ui/menu.html", &click(Some(1020.0))));
    // A click beside the menu closed it before, or another button was pressed.
    assert!(!popup.is_dismissed_by("meow://ui/menu.html", &click(Some(1200.0))));
    assert!(!popup.is_dismissed_by("meow://ui/other.html", &click(Some(1000.0))));
    let neighbour = Anchor {
        button: button(130.0),
        pressed_at: Some(1000.0),
    };
    assert!(!popup.is_dismissed_by("meow://ui/menu.html", &neighbour));
    // The button can have another width by now.
    let wider = Anchor {
        button: meow_core::Rect {
            width: 40.0,
            ..button(90.0)
        },
        pressed_at: Some(1000.0),
    };
    assert!(popup.is_dismissed_by("meow://ui/menu.html", &wider));
    // The keyboard always opens it.
    assert!(!popup.is_dismissed_by("meow://ui/menu.html", &click(None)));
}
