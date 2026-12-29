use rookery::store::{Error, Library, Reader};
use rookery::ui::ViewMode;

use crate::location::APP;
use crate::place::Place;

const NAMES: [(ViewMode, &str); 3] = [
    (ViewMode::Mosaic, "mosaic"),
    (ViewMode::Grid, "grid"),
    (ViewMode::List, "list"),
];

pub fn remembered(reader: &Reader, place: Place) -> Result<ViewMode, Error> {
    let kept = reader.data(APP, &key(place))?;
    Ok(NAMES
        .into_iter()
        .find(|(_, name)| kept.as_deref() == Some(name.as_bytes()))
        .map_or(ViewMode::Mosaic, |(view, _)| view))
}

pub fn remember(library: &mut Library, place: Place, view: ViewMode) -> Result<(), Error> {
    match NAMES.into_iter().find(|(named, _)| *named == view) {
        Some((_, name)) => library.set_data(&key(place), name.as_bytes()),
        None => Ok(()),
    }
}

fn key(place: Place) -> String {
    match place {
        Place::All => "view/all".to_owned(),
        Place::Inbox => "view/inbox".to_owned(),
        Place::Recent => "view/recent".to_owned(),
        Place::Untagged => "view/untagged".to_owned(),
        Place::Trash => "view/trash".to_owned(),
        Place::Folder(folder) => format!("view/folder/{folder}"),
    }
}

#[cfg(test)]
mod tests {
    use rookery::store::Library;
    use rookery::ui::ViewMode;

    use super::{key, remember, remembered};
    use crate::location::author;
    use crate::place::Place;

    fn library(place: &tempfile::TempDir) -> Library {
        Library::open_or_create(place.path().join("library"), author()).expect("the folder is new")
    }

    fn view_of(library: &Library, place: Place) -> ViewMode {
        let reader = library.reader().expect("the library answers");
        remembered(&reader, place).expect("the library answers")
    }

    #[test]
    fn each_place_keeps_its_own_view() {
        let place = tempfile::tempdir().expect("the temporary folder accepts writes");
        let mut library = library(&place);
        let birds = library.create_folder("Birds", None).expect("it is created");
        let cats = library.create_folder("Cats", None).expect("it is created");
        for (place, view) in [
            (Place::All, ViewMode::Grid),
            (Place::Folder(birds), ViewMode::List),
        ] {
            remember(&mut library, place, view).expect("it is kept");
        }
        assert_eq!(view_of(&library, Place::All), ViewMode::Grid);
        assert_eq!(view_of(&library, Place::Folder(birds)), ViewMode::List);
        assert_eq!(view_of(&library, Place::Folder(cats)), ViewMode::Mosaic);
        assert_eq!(view_of(&library, Place::Inbox), ViewMode::Mosaic);
        remember(&mut library, Place::All, ViewMode::Mosaic).expect("it is kept");
        assert_eq!(view_of(&library, Place::All), ViewMode::Mosaic);
    }

    #[test]
    fn a_view_from_a_newer_version_opens_as_mosaic() {
        let place = tempfile::tempdir().expect("the temporary folder accepts writes");
        let mut library = library(&place);
        for value in [&b"timeline"[..], b"", b"\xff\x00"] {
            library
                .set_data(&key(Place::All), value)
                .expect("it is kept");
            assert_eq!(view_of(&library, Place::All), ViewMode::Mosaic);
        }
    }

    #[test]
    fn a_deleted_folder_leaves_no_error_and_comes_back_with_its_view() {
        let place = tempfile::tempdir().expect("the temporary folder accepts writes");
        let mut library = library(&place);
        let birds = library.create_folder("Birds", None).expect("it is created");
        remember(&mut library, Place::Folder(birds), ViewMode::List).expect("it is kept");
        library.delete_folder(birds).expect("it is deleted");
        assert_eq!(view_of(&library, Place::Folder(birds)), ViewMode::List);
        library.restore_folder(birds).expect("it comes back");
        assert_eq!(view_of(&library, Place::Folder(birds)), ViewMode::List);
    }
}
