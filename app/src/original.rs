use std::path::Path;

use rookery::preview::{self, Drawing, Failure};
use rookery::store::{Reader, Sequence};

const LARGEST_REDUCED_SIDE: u32 = 2048;

pub fn open_original(library: &Path, sequence: Sequence) -> Option<Drawing> {
    let reader = Reader::open(library).ok()?;
    let original = reader.original_path(reader.item_id(sequence).ok()?).ok()?;
    match preview::open(&original, u32::MAX) {
        Err(Failure::NoPreview) => preview::open(&original, LARGEST_REDUCED_SIDE).ok(),
        opened => opened.ok(),
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::process::Command;

    use image::{Rgb, RgbImage};
    use rookery::store::{Library, Query};

    use super::{LARGEST_REDUCED_SIDE, open_original};
    use crate::location::author;

    const WIDTH: u32 = LARGEST_REDUCED_SIDE * 2;
    const HEIGHT: u32 = LARGEST_REDUCED_SIDE + 1;

    fn save_photo(folder: &Path) -> PathBuf {
        let photo = folder.join("magpie.png");
        RgbImage::from_fn(WIDTH, HEIGHT, |x, y| {
            Rgb([(x % 251) as u8, (y % 241) as u8, 7])
        })
        .save(&photo)
        .expect("the temporary folder accepts writes");
        photo
    }

    fn convert_to_heic(photo: &Path) -> PathBuf {
        let converted = photo.with_extension("heic");
        let conversion = Command::new("/usr/bin/sips")
            .args(["-s", "format", "heic"])
            .arg(photo)
            .arg("--out")
            .arg(&converted)
            .output()
            .expect("sips comes with macOS");
        assert!(conversion.status.success());
        converted
    }

    fn add_and_open(folder: &Path, photo: &Path) -> RgbImage {
        let folder = folder.join("library");
        let mut library = Library::open_or_create(&folder, author()).expect("the folder is new");
        library.add(photo).expect("the photo is added");
        let entries = library
            .reader()
            .and_then(|reader| reader.find(&Query::default()))
            .expect("the library answers");
        let drawing = open_original(&folder, entries[0].sequence).expect("the photo opens");
        drawing.image.into_rgb8()
    }

    #[test]
    fn a_photo_larger_than_the_reduced_copy_opens_with_all_its_pixels() {
        let place = tempfile::tempdir().expect("the temporary folder accepts writes");
        let image = add_and_open(place.path(), &save_photo(place.path()));
        assert_eq!(image.dimensions(), (WIDTH, HEIGHT));
        assert_eq!(image.get_pixel(3001, 2002), &Rgb([240, 74, 7]));
    }

    #[test]
    fn a_heic_photo_opens_with_all_its_pixels_too() {
        let place = tempfile::tempdir().expect("the temporary folder accepts writes");
        let photo = convert_to_heic(&save_photo(place.path()));
        let image = add_and_open(place.path(), &photo);
        assert_eq!(image.dimensions(), (WIDTH, HEIGHT));
    }
}
