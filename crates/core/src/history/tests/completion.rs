//! What the address bar completes.

use super::*;

fn completed(fixture: &Fixture, text: &str, bookmarks: &[&str]) -> Option<(String, String)> {
    let completion = fixture.ask(text, bookmarks).completion?;
    Some((completion.text, completion.page.address))
}

const HOUR: u64 = 60 * 60 * 1000;

fn visit_often(fixture: &Fixture, address: &str, times: u64) {
    for ago in (1..=times).rev() {
        fixture.visit(address, "", NOW - ago * HOUR);
    }
}

#[test]
fn the_website_someone_uses_most_is_completed() {
    let mut fixture = Fixture::new();
    // Its start page leads to another one.
    visit_often(&fixture, "https://www.lamps.example/shop/", 5);
    visit_often(&fixture, "https://ladders.example/", 3);
    visit_often(&fixture, "http://router.example:81/a", 2);
    let expect = |fixture: &Fixture, typed: &str, text: &str, address: &str| {
        let found = completed(fixture, typed, &[]);
        assert_eq!(
            found,
            Some((text.to_owned(), address.to_owned())),
            "{typed}"
        );
    };
    let lamps = "https://www.lamps.example/";
    for _ in 0..2 {
        expect(&fixture, "l", "lamps.example", lamps);
        expect(&fixture, "LAM", "LAMps.example", lamps);
        expect(&fixture, "www.l", "www.lamps.example", lamps);
        expect(&fixture, "https://l", "https://lamps.example", lamps);
        expect(
            &fixture,
            "lad",
            "ladders.example",
            "https://ladders.example/",
        );
        expect(
            &fixture,
            "r",
            "router.example:81",
            "http://router.example:81/",
        );
        for typed in [
            "",
            "x",
            "l x",
            "l ",
            "www.",
            "https://",
            "https://r",
            "lamps.example",
            "amps",
        ] {
            assert_eq!(completed(&fixture, typed, &[]), None, "{typed}");
        }
        fixture.restart();
    }
}

#[test]
fn a_website_that_was_only_read_once_is_not_completed() {
    let mut fixture = Fixture::new();
    for minute in 0..20 {
        let address = format!("https://python.example/{}", minute % 3);
        fixture.visit(&address, "", NOW - HOUR + minute * 60 * 1000);
    }
    assert_eq!(completed(&fixture, "py", &[]), None);
    let bookmark = ["https://python.example/docs"];
    let start = Some((
        "python.example".to_owned(),
        "https://python.example/".to_owned(),
    ));
    assert_eq!(completed(&fixture, "py", &bookmark), start);
    let unvisited = completed(&fixture, "b", &["https://b.example/x"]);
    assert_eq!(unvisited.unwrap().1, "https://b.example/");

    fixture.history.send(Request::Learn(News::Visit {
        address: "https://python.example/1".to_owned(),
        title: None,
        icon: None,
        terms: None,
        is_typed: true,
        at: Timestamp(NOW),
    }));
    for _ in 0..2 {
        assert_eq!(completed(&fixture, "py", &[]), start);
        fixture.restart();
    }
}

#[test]
fn searches_are_no_use_of_the_search_engine() {
    let fixture = Fixture::new();
    visit_often(&fixture, "https://search.example/?q=lamp", 5);
    assert_eq!(completed(&fixture, "s", &[]), None);
}

#[test]
fn behind_the_name_of_a_website_its_pages_are_completed() {
    let fixture = Fixture::new();
    let page = "https://code.example/Lamps/shade/";
    visit_often(&fixture, page, 3);
    fixture.visit("https://code.example/lattice", "", NOW);
    let expected = Some(("code.example/lamps/shade".to_owned(), page.to_owned()));
    assert_eq!(completed(&fixture, "code.example/la", &[]).unwrap().1, page);
    assert_eq!(completed(&fixture, "code.example/lamps", &[]), expected);
    for typed in ["code.example/", "code.example/lattice", "code.example/x"] {
        assert_eq!(completed(&fixture, typed, &[]), None, "{typed}");
    }
    let bookmark = ["https://code.example/x/y"];
    assert_eq!(
        completed(&fixture, "code.example/x", &bookmark).unwrap().1,
        bookmark[0]
    );
}

#[test]
fn a_removed_website_is_not_completed_until_it_is_used_again() {
    let mut fixture = Fixture::new();
    visit_often(&fixture, "https://lamps.example/shop", 5);
    fixture.forget(Forgotten::Page("https://lamps.example/".to_owned()));
    for _ in 0..2 {
        assert_eq!(completed(&fixture, "l", &[]), None);
        assert_eq!(fixture.times("").len(), 5);
        fixture.restart();
    }
    fixture.visit("https://lamps.example/shop", "", NOW);
    fixture.visit("https://lamps.example/shop", "", NOW + HOUR);
    assert!(completed(&fixture, "l", &[]).is_some());
    assert!(fixture.clear(0));
    assert_eq!(fixture.stored(), "");
}
