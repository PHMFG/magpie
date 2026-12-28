use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use rookery::store::{Error, FolderId, ItemId, Library, format_day};

pub struct PastedImage {
    pub bytes: Vec<u8>,
    pub extension: &'static str,
}

pub fn add_image(
    library: &mut Library,
    image: &PastedImage,
    destination: Option<FolderId>,
) -> Result<ItemId, Error> {
    let temp_dir = tempfile::tempdir().map_err(|cause| failure(&std::env::temp_dir(), cause))?;
    let file = temp_dir.path().join(todays_name(image.extension)?);
    std::fs::write(&file, &image.bytes).map_err(|cause| failure(&file, cause))?;
    let item = library.add(&file)?.item();
    if let Some(folder) = destination {
        library.add_to_folder(&[item], folder)?;
    }
    Ok(item)
}

fn todays_name(extension: &str) -> Result<String, Error> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|since_epoch| i64::try_from(since_epoch.as_millis()).ok())
        .unwrap_or_default();
    Ok(format!("Imagem colada {}.{extension}", format_day(now)?))
}

fn failure(path: &Path, cause: std::io::Error) -> Error {
    Error::File {
        path: path.to_owned(),
        cause,
    }
}

#[cfg(test)]
mod tests {
    use rookery::store::{Error, Library};

    use super::{PastedImage, add_image};
    use crate::location::author;

    const IMAGE: PastedImage = PastedImage {
        bytes: Vec::new(),
        extension: "png",
    };

    #[test]
    fn a_pasted_image_stays_in_the_open_folder_with_the_same_bytes() {
        let place = tempfile::tempdir().expect("the temporary folder accepts writes");
        let mut library = Library::open_or_create(place.path().join("library"), author())
            .expect("the folder is new");
        let folder = library
            .create_folder("Birds", None)
            .expect("the folder is created");
        let image = PastedImage {
            bytes: b"an image".to_vec(),
            ..IMAGE
        };
        let item = add_image(&mut library, &image, Some(folder)).expect("the image goes in");
        let details = library
            .reader()
            .and_then(|reader| reader.details(item))
            .expect("the item exists");
        assert_eq!(details.folders, [folder]);
        assert!(details.name.starts_with("Imagem colada 20"));
        assert_eq!(details.format, "png");
        assert_eq!(
            std::fs::read(details.original).expect("the original opens"),
            b"an image"
        );
    }

    #[test]
    fn a_missing_folder_does_not_lose_the_image() {
        let place = tempfile::tempdir().expect("the temporary folder accepts writes");
        let mut library = Library::open_or_create(place.path().join("library"), author())
            .expect("the folder is new");
        let folder = library
            .create_folder("Birds", None)
            .and_then(|folder| library.delete_folder(folder).map(|()| folder))
            .expect("the folder is created and removed");
        let result = add_image(&mut library, &IMAGE, Some(folder));
        assert!(matches!(result, Err(Error::FolderNotFound)));
        let count = library.reader().and_then(|reader| reader.total());
        assert_eq!(count.ok(), Some(1));
    }
}
