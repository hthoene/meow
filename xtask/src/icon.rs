//! Renders the drawings in `packaging/icon` into the files that programs and windows use.
//!
//! The results are committed, so that only a new drawing needs the renderer.

use std::{
    io::{self, Cursor},
    path::Path,
};

use ico::{IconDir, IconDirEntry, IconImage, ResourceType};
use resvg::{
    tiny_skia::{Pixmap, Transform},
    usvg::{Options, Resolvers, Tree},
};

use crate::{error::Error, files};

const FOLDER: &str = "packaging/icon";
const ICON: &str = "meow.ico";
/// The sizes Windows asks for between 100 and 250 percent, and what each one is drawn from. Small
/// ones have drawings of their own, because details of the large one would blur.
const SIZES: [(u16, &str); 9] = [
    (16, "meow-16.svg"),
    (20, "meow-20.svg"),
    (24, "meow-24.svg"),
    (32, "meow-32.svg"),
    (40, "meow.svg"),
    (48, "meow.svg"),
    (64, "meow.svg"),
    (128, "meow.svg"),
    (256, "meow.svg"),
];
/// For windows on Linux, which has no icons inside of programs.
const WINDOW_SIZES: [u16; 2] = [16, 128];

pub(crate) fn update(root: &Path) -> Result<(), Error> {
    for (name, content) in render(root)? {
        files::write(&root.join(FOLDER).join(name), &content)?;
    }
    Ok(())
}

/// The icon for Windows programs.
pub(crate) fn load(root: &Path) -> Result<Vec<u8>, Error> {
    files::read_bytes(&root.join(FOLDER).join(ICON))
}

fn render(root: &Path) -> Result<Vec<(String, Vec<u8>)>, Error> {
    let mut images = Vec::new();
    let mut rendered = Vec::new();
    for (size, drawing) in SIZES {
        let image = draw(&root.join(FOLDER).join(drawing), size)?;
        if WINDOW_SIZES.contains(&size) {
            rendered.push((format!("meow-{size}.png"), image.clone()));
        }
        images.push((size, image));
    }
    let icon = join(&images).map_err(Error::file(&root.join(FOLDER).join(ICON)))?;
    rendered.push((ICON.to_owned(), icon));
    Ok(rendered)
}

/// Returns a PNG file.
fn draw(drawing: &Path, size: u16) -> Result<Vec<u8>, Error> {
    let failed = || Error::Drawing(drawing.to_owned());
    let tree = Tree::from_str(
        &files::read(drawing)?,
        &Options::default(),
        &Resolvers::default(),
    )
    .map_err(|_| failed())?;
    let mut image = Pixmap::new(size.into(), size.into()).ok_or_else(failed)?;
    let scale = Transform::from_scale(
        f32::from(size) / tree.size().width(),
        f32::from(size) / tree.size().height(),
    );
    resvg::render(&tree, scale, &mut image.as_mut());
    image.encode_png().map_err(|_| failed())
}

/// Older programs cannot read small images that are compressed, so only large ones are.
fn join(images: &[(u16, Vec<u8>)]) -> io::Result<Vec<u8>> {
    let mut icon = IconDir::new(ResourceType::Icon);
    for (size, image) in images {
        let image = IconImage::read_png(Cursor::new(image))?;
        icon.add_entry(if *size < 128 {
            IconDirEntry::encode_as_bmp(&image)?
        } else {
            IconDirEntry::encode_as_png(&image)?
        });
    }
    let mut file = Vec::new();
    icon.write(&mut file)?;
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_committed_files_match_the_drawings() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        for (name, content) in render(&root).unwrap() {
            let committed = files::read_bytes(&root.join(FOLDER).join(&name)).unwrap();
            assert!(committed == content, "{name}: run `cargo xtask icon`");
        }
    }
}
