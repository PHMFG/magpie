use std::path::{Path, PathBuf};

use rookery::store::{Author, Error, Library, UserSettings};

pub const APP: &str = "magpie";
const NEW_LIBRARY: &str = "Pictures/Biblioteca by ph";

pub struct Location {
    requested: Option<PathBuf>,
    settings: UserSettings,
    new_library_path: PathBuf,
}

impl Location {
    pub fn for_user(requested: Option<PathBuf>) -> Option<Self> {
        Some(Self {
            requested,
            settings: UserSettings::for_user()?,
            new_library_path: std::env::home_dir()?.join(NEW_LIBRARY),
        })
    }

    pub fn temporary(folder: &Path) -> Self {
        Self {
            requested: None,
            settings: UserSettings::at(folder.join("ajustes")),
            new_library_path: folder.join("biblioteca"),
        }
    }

    pub fn known_path(&self) -> Option<PathBuf> {
        self.requested
            .clone()
            .or_else(|| self.settings.library().map(|remembered| remembered.path))
    }

    pub fn open(&self) -> Result<Option<PathBuf>, Error> {
        self.known_path()
            .map(|folder| Ok(Library::open(folder, author())?.folder().to_owned()))
            .transpose()
    }

    pub fn create(&self) -> Result<PathBuf, Error> {
        self.remember(&Library::open_or_create(&self.new_library_path, author())?)
    }

    pub fn switch_to(&self, folder: &Path) -> Result<PathBuf, Error> {
        self.remember(&Library::open(folder, author())?)
    }

    fn remember(&self, library: &Library) -> Result<PathBuf, Error> {
        self.settings.remember(library.id(), library.folder())?;
        Ok(library.folder().to_owned())
    }
}

pub fn author() -> Author {
    Author::screen(APP)
}

#[cfg(test)]
mod tests {
    use super::Location;

    #[test]
    fn without_any_library_nothing_is_created() {
        let folder = tempfile::tempdir().expect("the temporary folder accepts writes");
        let location = Location::temporary(folder.path());
        assert!(matches!(location.open(), Ok(None)));
        assert!(!location.new_library_path.exists());
    }

    #[test]
    fn a_created_library_is_remembered() {
        let folder = tempfile::tempdir().expect("the temporary folder accepts writes");
        let created = Location::temporary(folder.path())
            .create()
            .expect("the folder is new");
        let reopened = Location::temporary(folder.path())
            .open()
            .expect("it opens")
            .expect("it was remembered");
        assert_eq!(reopened.canonicalize().ok(), created.canonicalize().ok());
    }

    #[test]
    fn a_missing_library_is_not_created_again() {
        let folder = tempfile::tempdir().expect("the temporary folder accepts writes");
        let location = Location::temporary(folder.path());
        let created = location.create().expect("the folder is new");
        std::fs::rename(&created, folder.path().join("elsewhere")).expect("the folder is renamed");
        assert!(location.open().is_err());
        assert!(!created.exists());
    }
}
