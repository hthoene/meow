//! The icons of websites, which every browser keeps in a database of its own.

use std::{
    collections::{HashMap, HashSet},
    ops::ControlFlow,
    path::Path,
    sync::Arc,
};

use base64::{Engine as _, prelude::BASE64_STANDARD};
use meow_sqlite::{Database, Value};
use tracing::warn;

use crate::{
    Error,
    file::{Reader, with_database},
};

/// The size in which Meow keeps icons, in pixels.
const WIDTH: i64 = 32;
const MAX_ICON_BYTES: usize = 16 * 1024;
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

/// Where the browsers store what belongs together.
struct Names {
    file: &'static str,
    pages: &'static str,
    /// The columns of a page: its number or the one of its icon, and its address.
    page: [&'static str; 2],
    images: &'static str,
    /// The columns of an image: the number of the icon, its width and the content.
    image: [&'static str; 3],
}

const CHROMIUM: Names = Names {
    file: "Favicons",
    pages: "icon_mapping",
    page: ["icon_id", "page_url"],
    images: "favicon_bitmaps",
    image: ["icon_id", "width", "image_data"],
};
const FIREFOX: Names = Names {
    file: "favicons.sqlite",
    pages: "moz_pages_w_icons",
    page: ["id", "page_url"],
    images: "moz_icons",
    image: ["id", "width", "data"],
};

/// Adds the icons to pages. They stay without if something fails, because Meow learns icons itself.
pub(crate) fn add<'a>(
    folder: &Path,
    is_firefox: bool,
    pages: impl Iterator<Item = (&'a str, &'a mut Option<Arc<str>>)>,
) {
    let mut pages: Vec<_> = pages.collect();
    let wanted: HashSet<_> = pages.iter().map(|(url, _)| *url).collect();
    let names = if is_firefox { FIREFOX } else { CHROMIUM };
    let icons = with_database(&folder.join(names.file), |database| {
        read(database, &names, is_firefox, &wanted)
    });
    let icons = icons.unwrap_or_else(|cause| {
        warn!(%cause, "cannot read the icons of another browser");
        None
    });
    let Some(icons) = icons else { return };
    for (url, icon) in &mut pages {
        **icon = icons.get(*url).cloned();
    }
}

fn read(
    database: &Database<Reader>,
    names: &Names,
    is_firefox: bool,
    wanted: &HashSet<&str>,
) -> Result<HashMap<String, Arc<str>>, Error> {
    let mut pages = Vec::new();
    database.read(names.pages, names.page, |[number, url]| {
        if let (Some(number), Value::Text(url)) = (number.number(), url)
            && wanted.contains(&*url)
        {
            pages.push((number, url));
        }
        ControlFlow::Continue(())
    })?;
    let mut icons_of: HashMap<i64, Vec<i64>> = HashMap::new();
    if is_firefox {
        let used: HashSet<_> = pages.iter().map(|(page, _)| *page).collect();
        let columns = ["page_id", "icon_id"];
        database.read("moz_icons_to_pages", columns, |[page, icon]| {
            if let (Some(page), Some(icon)) = (page.number(), icon.number())
                && used.contains(&page)
            {
                icons_of.entry(page).or_default().push(icon);
            }
            ControlFlow::Continue(())
        })?;
    } else {
        icons_of.extend(pages.iter().map(|(icon, _)| (*icon, vec![*icon])));
    }
    let used: HashSet<_> = icons_of.values().flatten().copied().collect();
    let images = read_images(database, names, &used)?;
    let icons = pages.into_iter().filter_map(|(number, url)| {
        let icons = icons_of.get(&number)?.iter();
        let (_, image) = icons
            .filter_map(|icon| images.get(icon))
            .min_by_key(|(distance, _)| *distance)?;
        Some((url, Arc::clone(image)))
    });
    Ok(icons.collect())
}

/// The image of each icon that is closest to the size Meow wants, with the difference.
fn read_images(
    database: &Database<Reader>,
    names: &Names,
    used: &HashSet<i64>,
) -> Result<HashMap<i64, (u64, Arc<str>)>, Error> {
    let mut images: HashMap<i64, (u64, Arc<str>)> = HashMap::new();
    database.read(names.images, names.image, |[icon, width, content]| {
        let (Some(icon), Some(width), Value::Blob(content)) =
            (icon.number(), width.number(), content)
        else {
            return ControlFlow::Continue(());
        };
        let distance = width.abs_diff(WIDTH);
        let is_better = images.get(&icon).is_none_or(|(known, _)| distance < *known);
        let is_usable = content.starts_with(PNG) && content.len() <= MAX_ICON_BYTES;
        if used.contains(&icon) && is_better && is_usable {
            let image = format!("data:image/png;base64,{}", BASE64_STANDARD.encode(content));
            images.insert(icon, (distance, image.into()));
        }
        ControlFlow::Continue(())
    })?;
    Ok(images)
}
