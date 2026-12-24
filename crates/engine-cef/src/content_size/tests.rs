use super::*;

const MIN: Size = Size {
    width: 25,
    height: 25,
};
const MAX: Size = Size {
    width: 800,
    height: 600,
};

fn window(width: f64, height: f64) -> (i32, i32) {
    let content = ContentSize { width, height };
    let size = content.window(&MIN, &MAX);
    (size.width, size.height)
}

#[test]
fn window_has_space_for_the_last_line_of_its_content() {
    assert_eq!(window(238.0, 308.5), (238, 309));
    assert_eq!(window(224.51, 40.14), (225, 41));
    // Chromium's steps make a whole number a bit larger.
    assert_eq!(window(238.000_015, 385.015_625), (238, 385));
    assert_eq!(window(238.0, 0.0), (238, 25));
    assert_eq!(window(308.0, 700.0), (308, 600));
}
