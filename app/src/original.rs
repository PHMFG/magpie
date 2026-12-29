use std::path::Path;

use rookery::preview::{self, Drawing};
use rookery::store::{Reader, Sequence};

const LARGEST_REDUCED_SIDE: u32 = 2048;

pub fn open_original(library: &Path, sequence: Sequence) -> Option<Drawing> {
    let reader = Reader::open(library).ok()?;
    let original = reader.original_path(reader.item_id(sequence).ok()?).ok()?;
    preview::open(&original, LARGEST_REDUCED_SIDE).ok()
}

#[cfg(test)]
mod tests {
    use image::{Rgb, RgbImage};
    use rookery::store::{Library, Query};

    use super::{LARGEST_REDUCED_SIDE, open_original};
    use crate::location::author;

    #[test]
    fn a_photo_larger_than_the_reduced_copy_opens_with_all_its_pixels() {
        let place = tempfile::tempdir().expect("the temporary folder accepts writes");
        let folder = place.path().join("library");
        let mut library = Library::open_or_create(&folder, author()).expect("the folder is new");
        let (width, height) = (LARGEST_REDUCED_SIDE * 2, LARGEST_REDUCED_SIDE + 1);
        let photo = place.path().join("magpie.png");
        RgbImage::from_fn(width, height, |x, y| {
            Rgb([(x % 251) as u8, (y % 241) as u8, 7])
        })
        .save(&photo)
        .expect("the temporary folder accepts writes");
        library.add(&photo).expect("the photo is added");
        let entries = library
            .reader()
            .and_then(|reader| reader.find(&Query::default()))
            .expect("the library answers");
        let drawing = open_original(&folder, entries[0].sequence).expect("the photo opens");
        let image = drawing.image.into_rgb8();
        assert_eq!(image.dimensions(), (width, height));
        assert_eq!(image.get_pixel(3001, 2002), &Rgb([240, 74, 7]));
    }
}
