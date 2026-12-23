use super::*;

const NOW: Timestamp = Timestamp(1);

fn tab(id: u32) -> OpenTab {
    OpenTab::new(TabId(id), "", id.into(), NOW)
}

fn tabs(ids: &[u32], active: u32) -> Tabs {
    let mut tabs = Tabs::default();
    for id in ids {
        tabs.insert(tab(*id), Place::End);
    }
    tabs.activate(TabId(active), NOW);
    tabs
}

/// Tabs of the websites `a`, `b` and so on, one per letter.
fn websites(names: &str, active: u32) -> Tabs {
    let mut tabs = Tabs::default();
    for (id, name) in (1..).zip(names.chars()) {
        let address = format!("https://{name}.example/");
        tabs.insert(OpenTab::new(TabId(id), &address, 0, NOW), Place::End);
    }
    tabs.activate(TabId(active), NOW);
    tabs.arrange(true);
    tabs
}

fn grouped(tabs: &Tabs) -> Vec<u32> {
    let tabs = tabs.all().iter();
    let tabs = tabs.filter(|tab| tab.shown.group.is_some());
    tabs.map(|tab| tab.id().0).collect()
}

fn order(tabs: &Tabs) -> Vec<u32> {
    tabs.ids().map(|id| id.0).collect()
}

#[test]
fn a_tab_opened_by_a_page_appears_next_to_it() {
    let mut tabs = tabs(&[1, 2, 3], 1);
    assert_eq!(tabs.insert(tab(4), Place::After(TabId(1))), 1);
    assert_eq!(order(&tabs), [1, 4, 2, 3]);
}

#[test]
fn closing_the_active_tab_activates_a_neighbour() {
    let mut tabs = tabs(&[1, 2, 3], 2);
    tabs.remove(TabId(2));
    assert_eq!(tabs.active(), Some(TabId(3)));
    tabs.remove(TabId(3));
    assert_eq!(tabs.active(), Some(TabId(1)));
    tabs.remove(TabId(1));
    assert_eq!(tabs.active(), None);
}

#[test]
fn closing_another_tab_keeps_the_active_one() {
    let mut tabs = tabs(&[1, 2], 2);
    assert!(tabs.remove(TabId(1)).is_some());
    assert!(tabs.remove(TabId(1)).is_none());
    assert_eq!(tabs.active(), Some(TabId(2)));
}

#[test]
fn a_tab_moves_in_front_of_another_or_to_the_end() {
    let mut tabs = tabs(&[1, 2, 3, 4], 2);
    assert_eq!(tabs.move_before(TabId(1), Some(TabId(4))), Some(2));
    assert_eq!(order(&tabs), [2, 3, 1, 4]);
    assert_eq!(tabs.move_before(TabId(4), Some(TabId(2))), Some(0));
    assert_eq!(order(&tabs), [4, 2, 3, 1]);
    assert_eq!(tabs.move_before(TabId(4), None), Some(3));
    assert_eq!(order(&tabs), [2, 3, 1, 4]);
    assert_eq!(tabs.active(), Some(TabId(2)));
}

#[test]
fn a_tab_stays_if_its_new_neighbour_is_gone() {
    let mut tabs = tabs(&[1, 2, 3], 1);
    assert_eq!(tabs.move_before(TabId(2), Some(TabId(9))), Some(1));
    assert_eq!(tabs.move_before(TabId(2), Some(TabId(2))), Some(1));
    assert_eq!(tabs.move_before(TabId(9), None), None);
    assert_eq!(order(&tabs), [1, 2, 3]);
}

#[test]
fn the_active_tab_moves_up_to_the_ends() {
    let mut tabs = tabs(&[1, 2, 3], 2);
    assert_eq!(tabs.move_active(1), Some((TabId(2), 2)));
    assert_eq!(tabs.move_active(1), None);
    assert_eq!(order(&tabs), [1, 3, 2]);
    tabs.move_active(-1);
    tabs.move_active(-1);
    assert_eq!(tabs.move_active(-1), None);
    assert_eq!(order(&tabs), [2, 1, 3]);
}

#[test]
fn pinned_tabs_stay_in_front() {
    let mut tabs = tabs(&[1, 2, 3, 4], 2);
    assert_eq!(tabs.pin(TabId(3), true), Some(0));
    assert_eq!(tabs.pin(TabId(2), true), Some(1));
    assert_eq!(tabs.pin(TabId(2), true), None);
    assert_eq!(order(&tabs), [3, 2, 1, 4]);
    // Neither moves nor new tabs mix them with the others.
    assert_eq!(tabs.move_before(TabId(4), Some(TabId(3))), Some(2));
    assert_eq!(tabs.move_before(TabId(3), None), Some(1));
    assert_eq!(order(&tabs), [2, 3, 4, 1]);
    assert_eq!(tabs.insert(tab(5), Place::After(TabId(2))), 2);
    tabs.activate(TabId(3), NOW);
    assert_eq!(tabs.move_active(1), None);
    assert_eq!(tabs.pin(TabId(2), false), Some(1));
    assert_eq!(order(&tabs), [3, 2, 5, 4, 1]);
}

#[test]
fn switching_counts_as_use_of_both_tabs() {
    let mut tabs = tabs(&[1, 2, 3], 1);
    tabs.activate(TabId(2), Timestamp(5));
    let used: Vec<_> = tabs.all().iter().map(|tab| tab.shown.last_used).collect();
    assert_eq!(used, [5, 5, 1]);
}

#[test]
fn switching_starts_over_at_the_ends() {
    let tabs = tabs(&[1, 2, 3], 3);
    assert_eq!(tabs.relative_to_active(1), Some(TabId(1)));
    assert_eq!(tabs.relative_to_active(-1), Some(TabId(2)));
    assert_eq!(Tabs::default().relative_to_active(1), None);
}

#[test]
fn several_tabs_of_a_website_stand_together_and_a_single_one_has_no_group() {
    let mut tabs = websites("abac", 1);
    assert_eq!(
        (order(&tabs), grouped(&tabs)),
        (vec![1, 3, 2, 4], vec![1, 3])
    );
    assert!(!tabs.arrange(true));
    // A new tab moves to the others, wherever it opens.
    let tab = OpenTab::new(TabId(5), "https://www.a.example/5", 0, NOW);
    tabs.insert(tab, Place::End);
    assert!(tabs.arrange(true));
    assert_eq!(order(&tabs), [1, 3, 5, 2, 4]);
    let tab = OpenTab::new(TabId(6), "https://c.example/6", 0, NOW);
    tabs.insert(tab, Place::At(0));
    tabs.arrange(true);
    assert_eq!(order(&tabs), [1, 3, 5, 2, 4, 6]);

    tabs.remove(TabId(6));
    assert!(tabs.arrange(true));
    assert_eq!(grouped(&tabs), [1, 3, 5]);
    // Pinned tabs stay outside.
    tabs.pin(TabId(3), true);
    tabs.arrange(true);
    assert_eq!(
        (order(&tabs), grouped(&tabs)),
        (vec![3, 1, 5, 2, 4], vec![1, 5])
    );
    assert!(tabs.arrange(false));
    assert_eq!(
        (order(&tabs), grouped(&tabs)),
        (vec![3, 1, 5, 2, 4], vec![])
    );
}

#[test]
fn a_tab_that_opens_inside_a_group_leaves_it_only_for_another_website() {
    let mut tabs = websites("aab", 1);
    let tab = OpenTab::new(TabId(4), "https://a.example/4", 0, NOW);
    tabs.insert(tab, Place::After(TabId(1)));
    tabs.arrange(true);
    assert_eq!(order(&tabs), [1, 4, 2, 3]);
    let tab = OpenTab::new(TabId(5), "https://c.example/", 0, NOW);
    tabs.insert(tab, Place::After(TabId(1)));
    tabs.arrange(true);
    assert_eq!(
        (order(&tabs), grouped(&tabs)),
        (vec![1, 4, 2, 5, 3], vec![1, 4, 2])
    );
}

#[test]
fn neither_tabs_nor_groups_mix_when_they_move() {
    let mut tabs = websites("aabccd", 2);
    let group = |name: &str| GroupName(format!("{name}.example"));
    // A tab stays in its group, a single one passes a whole group.
    assert_eq!(tabs.move_active(1), None);
    assert_eq!(tabs.move_before(TabId(1), None), Some(1));
    assert_eq!(order(&tabs), [2, 1, 3, 4, 5, 6]);
    tabs.activate(TabId(3), NOW);
    assert_eq!(tabs.move_active(1), Some((TabId(3), 4)));
    assert_eq!(tabs.move_active(-1), Some((TabId(3), 2)));
    assert_eq!(tabs.move_active(-1), Some((TabId(3), 0)));

    assert!(tabs.move_group(&group("a"), None));
    assert_eq!(order(&tabs), [3, 4, 5, 6, 2, 1]);
    assert!(tabs.move_group(&group("a"), Some(TabId(5))));
    assert_eq!(order(&tabs), [3, 2, 1, 4, 5, 6]);
    assert!(tabs.move_group(&group("a"), Some(TabId(9))));
    assert_eq!(order(&tabs), [3, 2, 1, 4, 5, 6]);
    assert!(!tabs.move_group(&group("b"), None));
}

#[test]
fn closing_the_visible_tab_stays_in_its_group() {
    let mut tabs = websites("aaab", 3);
    tabs.remove(TabId(3));
    assert_eq!(tabs.active(), Some(TabId(2)));
    tabs.remove(TabId(2));
    tabs.remove(TabId(1));
    assert_eq!(tabs.active(), Some(TabId(4)));
}
