use std::fs;

use meow_files::Files;
use serde_json::{Value, json};
use tempfile::TempDir;

use super::*;

const NOW: Timestamp = Timestamp(5);

fn stored(folder: &TempDir) -> StoredFile {
    let folder = Files::readable(folder.path().to_owned());
    StoredFile::new(folder, "bookmarks.json").irreplaceable()
}

fn add(bookmarks: &mut Bookmarks, name: &str) -> BookmarkId {
    let url = format!("https://{name}.example/");
    bookmarks.add_page(url, name, Some("data:icon"), NOW)
}

/// Creates a folder for a new page.
fn add_folder(bookmarks: &mut Bookmarks, name: &str) -> BookmarkId {
    let page = add(bookmarks, "inside");
    assert!(bookmarks.wrap_in_folder(page, name, NOW));
    bookmarks.get(page).unwrap().folder.unwrap()
}

fn names(bookmarks: &Bookmarks, folder: Option<BookmarkId>) -> Vec<String> {
    let entries = bookmarks.describe().entries.into_iter();
    entries
        .filter(|entry| entry.folder == folder)
        .map(|entry| entry.name.0)
        .collect()
}

#[test]
fn entries_move_within_and_between_folders() {
    let mut bookmarks = Bookmarks::default();
    let folder = add_folder(&mut bookmarks, "Folder");
    let [a, b, c] = ["a", "b", "c"].map(|name| add(&mut bookmarks, name));
    assert!(bookmarks.move_to(c, None, Some(a)));
    assert_eq!(names(&bookmarks, None), ["Folder", "c", "a", "b"]);
    assert!(bookmarks.move_to(b, Some(folder), None));
    assert!(bookmarks.move_to(a, Some(folder), Some(b)));
    assert_eq!(names(&bookmarks, None), ["Folder", "c"]);
    assert_eq!(names(&bookmarks, Some(folder)), ["inside", "a", "b"]);
    // A page contains nothing, and the neighbour may have gone to another folder.
    assert!(!bookmarks.move_to(a, Some(c), None));
    assert!(bookmarks.move_to(a, None, Some(b)));
    assert_eq!(names(&bookmarks, None), ["Folder", "c", "a"]);
}

#[test]
fn a_new_folder_takes_the_place_of_what_moves_into_it() {
    let mut bookmarks = Bookmarks::default();
    let [_, b, _] = ["a", "b", "c"].map(|name| add(&mut bookmarks, name));
    assert!(bookmarks.wrap_in_folder(b, " Travel ", NOW));
    assert_eq!(names(&bookmarks, None), ["a", "Travel", "c"]);
}

#[test]
fn a_folder_never_gets_into_itself_and_goes_with_its_content() {
    let mut bookmarks = Bookmarks::default();
    let outer = add_folder(&mut bookmarks, "Outer");
    let inner = add_folder(&mut bookmarks, "Inner");
    let rest = add(&mut bookmarks, "rest");
    assert!(bookmarks.move_to(inner, Some(outer), None));
    assert!(!bookmarks.move_to(outer, Some(inner), None));
    assert!(!bookmarks.move_to(outer, Some(outer), None));
    assert!(bookmarks.remove(outer));
    assert_eq!(bookmarks.entries.len(), 1);
    assert!(bookmarks.contains(rest));
    assert!(!bookmarks.remove(inner));
}

#[test]
fn everything_returns_from_the_file_and_numbers_are_never_used_again() {
    let folder = tempfile::tempdir().unwrap();
    let mut bookmarks = Bookmarks::open(stored(&folder));
    let travel = add_folder(&mut bookmarks, "Travel");
    add(&mut bookmarks, "a");
    let last = add(&mut bookmarks, "b");
    bookmarks.remove(last);
    let before = bookmarks.describe();
    bookmarks.save();
    drop(bookmarks);
    let text = fs::read_to_string(folder.path().join("bookmarks.json")).unwrap();
    assert_eq!(text.matches("data:icon").count(), 1);

    let mut bookmarks = Bookmarks::open(stored(&folder));
    assert_eq!(bookmarks.describe(), before);
    assert_eq!(bookmarks.get(travel).unwrap().added, NOW);
    assert!(add(&mut bookmarks, "c") > last);
}

#[test]
fn a_file_with_circles_and_lost_folders_loses_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let content = json!({"entries": [
        {"id": 1, "folder": 2, "name": "a"},
        {"id": 2, "folder": 1, "name": "b"},
        {"id": 3, "folder": 9, "name": "c", "url": "https://c.example/"},
        {"id": 4, "folder": 3, "name": "d", "url": "https://d.example/", "icon": 7},
    ]});
    fs::write(folder.path().join("bookmarks.json"), content.to_string()).unwrap();
    let bookmarks = Bookmarks::open(stored(&folder));
    assert_eq!(names(&bookmarks, None), ["a", "b", "c", "d"]);
    assert_eq!(bookmarks.last_id, 4);
}

#[test]
fn a_damaged_file_is_kept_beside_the_new_one() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("bookmarks.json");
    for number in 1..=2 {
        fs::write(&path, format!("{{ {number}")).unwrap();
        let mut bookmarks = Bookmarks::open(stored(&folder));
        add(&mut bookmarks, "a");
        bookmarks.save();
        drop(bookmarks);
        let kept = folder
            .path()
            .join(format!("bookmarks.json.damaged-{number}"));
        assert_eq!(fs::read_to_string(kept).unwrap(), format!("{{ {number}"));
        let saved: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved["entries"][0]["name"], "a");
    }
}

#[test]
fn a_file_that_cannot_be_read_now_is_never_replaced() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("bookmarks.json");
    // Reading a folder fails without telling anything about bookmarks.
    fs::create_dir(&path).unwrap();
    let mut bookmarks = Bookmarks::open(stored(&folder));
    add(&mut bookmarks, "a");
    bookmarks.save();
    drop(bookmarks);
    assert!(path.is_dir());
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
}

#[test]
fn what_could_not_be_saved_is_saved_in_the_end() {
    let folder = tempfile::tempdir().unwrap();
    let blocked = folder.path().join("bookmarks.json.tmp");
    let mut bookmarks = Bookmarks::open(stored(&folder));
    fs::create_dir(&blocked).unwrap();
    let (writer, file) = (Writer::new(stored(&folder), "test"), stored(&folder));
    add(&mut bookmarks, "a");
    writer.save(BookmarkFile::new(bookmarks.entries.clone(), 1));
    fs::remove_dir(&blocked).unwrap();
    drop(writer);
    assert_eq!(names(&Bookmarks::open(file), None), ["a"]);
}

#[test]
fn the_bar_gets_the_beginning_of_the_top_level() {
    let mut bookmarks = Bookmarks::default();
    add_folder(&mut bookmarks, "Folder");
    let [_, b] = ["a", "b"].map(|name| add(&mut bookmarks, name));
    let bar = bookmarks.describe_bar(2);
    let shown: Vec<_> = bar.list.entries.iter().map(|entry| &entry.name.0).collect();
    assert_eq!(shown, ["Folder", "a"]);
    assert_eq!(bar.next, Some(b));
    assert_eq!(bookmarks.describe_bar(3).next, None);
}

#[test]
fn a_new_icon_reaches_the_bookmarks_of_the_page() {
    let mut bookmarks = Bookmarks::default();
    add(&mut bookmarks, "a");
    assert!(!bookmarks.update_icon("https://a.example/", "data:icon"));
    assert!(!bookmarks.update_icon("https://b.example/", "data:new"));
    assert!(bookmarks.update_icon("https://a.example/", "data:new"));
    assert_eq!(bookmarks.describe().icons, ["data:new"]);
}
