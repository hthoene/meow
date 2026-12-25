use meow_ui_protocol::SearchText;

use super::*;

mod completion;

const NOW: u64 = 1_000 * 24 * 60 * 60 * 1000;
const WINDOW: WindowId = WindowId(1);

struct Fixture {
    folder: tempfile::TempDir,
    history: History,
}

fn open(folder: &tempfile::TempDir) -> History {
    let files = Files::readable(folder.path().join("Meow"));
    History::open(files, || Timestamp(NOW), Box::new(|| {}))
}

impl Fixture {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let history = open(&folder);
        Self { folder, history }
    }

    fn restart(&mut self) {
        self.history = History::default();
        self.history = open(&self.folder);
    }

    fn visit(&self, address: &str, title: &str, at: u64) {
        self.history.send(Request::Learn(News::Visit {
            address: address.to_owned(),
            title: Some(title.to_owned()),
            icon: Some(format!("data:{title}")),
            terms: address.split_once("?q=").map(|(_, terms)| terms.to_owned()),
            is_typed: false,
            at: Timestamp(at),
        }));
    }

    fn list(&self, text: &str, before: Option<u64>, limit: u32) -> HistoryList {
        self.history.send(Request::Find {
            window: WINDOW,
            search: HistorySearch {
                number: 1,
                text: SearchText(text.to_owned()),
                before,
                limit,
            },
            closed: Vec::new(),
        });
        match self.history.wait() {
            Answer::Found { list, .. } => list,
            _ => panic!("another answer"),
        }
    }

    fn times(&self, text: &str) -> Vec<u64> {
        let visits = self.list(text, None, 100).visits;
        visits.iter().map(|visit| visit.at).collect()
    }

    fn search(&self, terms: &str, at: u64) {
        let (terms, at) = (terms.to_owned(), Timestamp(at));
        let news = News::Search { terms, at };
        self.history.send(Request::Learn(news));
    }

    fn forget(&self, suggestion: Forgotten) -> Vec<(String, u64)> {
        self.history.send(Request::Forget(suggestion));
        match self.history.wait() {
            Answer::Forgotten { visits } => {
                let visits = visits.into_iter();
                visits.map(|(page, at)| (page.to_string(), at.0)).collect()
            }
            _ => panic!("another answer"),
        }
    }

    /// The visited pages and the earlier searches.
    fn all_suggestions(&self, text: &str) -> (Vec<String>, Vec<String>) {
        let Suggested {
            pages, searches, ..
        } = self.ask(text, &[]);
        let pages = pages.into_iter().map(|page| page.address);
        (pages.collect(), searches)
    }

    fn ask(&self, text: &str, bookmarks: &[&str]) -> Suggested {
        self.history.send(Request::Suggest {
            window: WINDOW,
            number: 1,
            question: Question {
                query: Query::new(text),
                typed: Typed::new(text),
                bookmarks: bookmarks
                    .iter()
                    .map(|address| (*address).to_owned())
                    .collect(),
            },
        });
        match self.history.wait() {
            Answer::Suggested { suggested, .. } => suggested,
            _ => panic!("another answer"),
        }
    }

    fn suggestions(&self, text: &str) -> Vec<String> {
        self.all_suggestions(text).0
    }

    fn searches(&self, text: &str) -> Vec<String> {
        self.all_suggestions(text).1
    }

    fn clear(&self, since: u64) -> bool {
        let since = Timestamp(since);
        self.history.send(Request::Clear { since });
        matches!(self.history.wait(), Answer::Cleared { is_complete: true })
    }

    /// Everything in the folder of the history.
    fn stored(&self) -> String {
        let folder = std::fs::read_dir(self.folder.path().join("Meow")).unwrap();
        folder
            .map(|entry| std::fs::read_to_string(entry.unwrap().path()).unwrap())
            .collect()
    }
}

#[test]
fn all_words_are_found_in_title_and_address_after_a_restart() {
    let mut fixture = Fixture::new();
    fixture.visit("https://shop.example/lamps", "Älteste Lampen", NOW - 3);
    fixture.visit("https://news.example/", "News", NOW - 2);
    fixture.visit("https://shop.example/lamps", "Älteste Lampen", NOW - 1);
    for _ in 0..2 {
        assert_eq!(fixture.times(""), [NOW - 1, NOW - 2, NOW - 3]);
        assert_eq!(fixture.times("shop älteste"), [NOW - 1, NOW - 3]);
        assert!(fixture.times("https").is_empty());
        let list = fixture.list("lamp", None, 100);
        assert_eq!(list.icons, ["data:Älteste Lampen"]);
        assert_eq!(list.visits[1].icon, Some(0));
        fixture.restart();
    }
}

#[test]
fn a_long_list_comes_in_parts_without_gaps() {
    let fixture = Fixture::new();
    for at in [1, 2, 2, 2, 3] {
        fixture.visit("https://a.example/", "A", NOW + at);
    }
    let first = fixture.list("", None, 2);
    assert_eq!(first.visits.len(), 4);
    let rest = fixture.list("", first.next, 2);
    assert_eq!(rest.visits.len(), 1);
    assert_eq!(rest.next, None);
}

#[test]
fn a_page_can_be_described_until_it_is_removed() {
    let mut fixture = Fixture::new();
    let address = "https://a.example/";
    let describe = |fixture: &Fixture, title: &str| {
        fixture.history.send(Request::Learn(News::Describe {
            address: address.to_owned(),
            title: Some(title.to_owned()),
            icon: None,
        }));
    };
    fixture.visit(address, "A", NOW - 5);
    describe(&fixture, "Better");
    assert_eq!(fixture.times("better"), [NOW - 5]);

    fixture.history.send(Request::Remove {
        address: address.to_owned(),
        since: Timestamp(NOW - 5),
        until: Timestamp(NOW),
    });
    describe(&fixture, "Late");
    fixture.restart();
    assert!(fixture.times("").is_empty());
}

#[test]
fn what_is_cleared_is_gone_from_the_disk() {
    let mut fixture = Fixture::new();
    fixture.visit("https://old.example/", "Old", NOW - 100);
    fixture.visit("https://secret.example/", "Secret", NOW - 100);
    fixture.visit("https://secret.example/", "Secret", NOW - 10);
    fixture.visit("https://new.example/", "New", NOW - 10);
    fixture.restart();
    assert!(fixture.stored().contains("New"));
    assert!(fixture.clear(NOW - 50));
    assert!(!fixture.stored().contains("New"));
    assert_eq!(fixture.times(""), [NOW - 100, NOW - 100]);
    assert!(fixture.clear(0));
    assert_eq!(fixture.stored(), "");
}

#[test]
fn damaged_lines_and_old_visits_are_left_out() {
    let mut fixture = Fixture::new();
    fixture.visit("https://old.example/", "Old", 5);
    fixture.visit("https://a.example/", "A", NOW);
    fixture.history = History::default();
    let path = fixture.folder.path().join("Meow/history.jsonl");
    let damaged = std::fs::read_to_string(&path).unwrap() + "{\"url\":\"https://b";
    std::fs::write(&path, damaged).unwrap();
    fixture.restart();
    fixture.visit("https://c.example/", "C", NOW);
    fixture.restart();
    assert_eq!(fixture.times("").len(), 2);
    fixture.restart();
    assert!(!fixture.stored().contains("old"));
}

#[test]
fn the_pages_someone_visits_most_are_suggested_until_they_are_gone() {
    let mut fixture = Fixture::new();
    let day = 24 * 60 * 60 * 1000;
    fixture.visit("https://long.example/", "Lamps of the past", NOW - 80 * day);
    fixture.visit("https://shop.example/a", "Lamps", NOW - day);
    for ago in 1..4 {
        fixture.visit("https://shop.example/b", "Lamps", NOW - ago * day);
    }
    fixture.visit("https://www.lamps.example/", "Shop", NOW - 40 * day);
    fixture.visit("https://other.example/", "Clamps", NOW - 1);
    let expected = [
        "https://www.lamps.example/",
        "https://shop.example/b",
        "https://shop.example/a",
        "https://long.example/",
    ];
    assert_eq!(fixture.suggestions("lam"), expected);
    fixture.restart();
    assert_eq!(fixture.suggestions("lam"), expected);
    // No website begins like this, so the visits decide.
    let of_both = [expected[1], expected[2], expected[0]];
    assert_eq!(fixture.suggestions("shop lamps"), of_both);
    assert!(fixture.suggestions("lamps missing").is_empty());

    assert!(fixture.clear(NOW - 60 * day));
    assert_eq!(fixture.suggestions("lam"), expected[3..]);
    fixture.visit("https://shop.example/a", "Lamps", NOW);
    assert_eq!(fixture.suggestions("lam"), [expected[2], expected[3]]);
}

#[test]
fn earlier_searches_stand_for_their_results_until_they_are_gone() {
    let mut fixture = Fixture::new();
    let results = "https://search.example/?q=lamp";
    fixture.search("lamps", NOW - 9);
    fixture.search("night lamp", NOW - 8);
    fixture.search("Night  Lamp", NOW - 7);
    fixture.search("lamp", NOW - 6);
    fixture.visit(results, "lamp - Search", NOW - 6);
    fixture.visit("https://search.example/?q=lampion", "lampion", NOW - 5);
    for _ in 0..2 {
        let (pages, searches) = fixture.all_suggestions("l");
        assert_eq!(pages, ["https://search.example/?q=lampion"]);
        assert_eq!(searches, ["lamp", "lamps", "Night  Lamp"]);
        assert_eq!(fixture.times("").len(), 2);
        fixture.restart();
    }
    let gone = fixture.forget(Forgotten::Search("Lamp".to_owned()));
    assert_eq!(gone, [(results.to_owned(), NOW - 6)]);
    assert_eq!(fixture.searches("lamp"), ["lamps", "Night  Lamp"]);
    assert!(!fixture.stored().contains("lamp - Search"));

    assert!(fixture.clear(NOW - 8));
    assert_eq!(
        fixture.all_suggestions("l"),
        (vec![], vec!["lamps".to_owned()])
    );
    fixture.search("night lamp", 5);
    fixture.restart();
    assert_eq!(fixture.searches("night"), [""; 0]);
}

#[test]
fn a_search_goes_with_its_page_in_the_history() {
    let fixture = Fixture::new();
    let results = "https://search.example/?q=lamp";
    fixture.search("lamp", NOW - 6);
    fixture.visit(results, "lamp - Search", NOW - 5);
    fixture.visit("http://www.a.example/", "Lamps", NOW - 4);
    fixture.visit("https://a.example", "Lamps", NOW - 3);
    fixture.history.send(Request::Remove {
        address: results.to_owned(),
        since: Timestamp(NOW - 5),
        until: Timestamp(NOW),
    });
    assert_eq!(fixture.searches("lamp"), [""; 0]);
    let gone = fixture.forget(Forgotten::Page("https://a.example".to_owned()));
    assert_eq!(gone.len(), 2);
    assert_eq!(fixture.suggestions("lamp"), [""; 0]);
}
