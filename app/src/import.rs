use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::vec::IntoIter;

use rookery::store::{Error, Folder, FolderId, ItemId, Library, PreparedFile, in_parallel};

const FILES_PER_STEP: usize = 8;

pub enum Reason {
    Failed(Error),
    UnreadableFolder,
    NotReached,
}

pub struct LeftOut {
    pub path: PathBuf,
    pub reason: Reason,
}

impl LeftOut {
    pub const fn not_reached(path: PathBuf) -> Self {
        Self {
            path,
            reason: Reason::NotReached,
        }
    }
}

pub struct Import {
    library: Library,
    destination: Option<FolderId>,
    existing_folders: Vec<Folder>,
    found_folders: Vec<FoundFolder>,
    pending: IntoIter<FoundFile>,
    total: usize,
    added: usize,
    without_their_folder: usize,
    failures: Vec<LeftOut>,
    not_reached: Vec<PathBuf>,
}

impl Import {
    pub fn new(
        library: Library,
        sources: &[PathBuf],
        destination: Option<FolderId>,
    ) -> Result<Self, Error> {
        let mut found_files = Scan::outside(library.folder());
        for source in sources {
            found_files.collect(source, None);
        }
        Ok(Self {
            existing_folders: library.reader()?.folders()?,
            library,
            destination,
            found_folders: found_files.folders,
            total: found_files.files.len() + found_files.failures.len(),
            pending: found_files.files.into_iter(),
            added: 0,
            without_their_folder: 0,
            failures: found_files.failures,
            not_reached: Vec::new(),
        })
    }

    pub const fn destination(&self) -> Option<FolderId> {
        self.destination
    }

    pub const fn has_folders(&self) -> bool {
        !self.found_folders.is_empty()
    }

    pub const fn total(&self) -> usize {
        self.total
    }

    pub fn done_count(&self) -> usize {
        self.total - self.pending.len()
    }

    pub const fn added(&self) -> usize {
        self.added
    }

    pub const fn without_their_folder(&self) -> usize {
        self.without_their_folder
    }

    pub fn failures(&self) -> &[LeftOut] {
        &self.failures
    }

    pub const fn left_out_count(&self) -> usize {
        self.total - self.added
    }

    pub fn into_left_out(self) -> Vec<LeftOut> {
        let pending = self.pending.map(|found_file| found_file.path);
        let not_reached = self.not_reached.into_iter().chain(pending);
        let mut left_out = self.failures;
        left_out.extend(not_reached.map(LeftOut::not_reached));
        left_out
    }

    pub fn has_more(&self) -> bool {
        !self.pending.as_slice().is_empty()
            || self
                .found_folders
                .iter()
                .any(|folder| folder.created_id.is_none())
    }

    pub fn advance(&mut self) -> Result<(), Error> {
        let step: Vec<FoundFile> = self.pending.by_ref().take(FILES_PER_STEP).collect();
        let folder = self.library.folder().to_owned();
        let prepared = in_parallel(&step, &|_, _| {}, |found_file| {
            Library::prepare(&folder, &found_file.path)
        });
        let (ready, found_files, blocker) = self.split(step, prepared);
        self.register(&ready, found_files)?;
        if let Some(error) = blocker {
            return Err(error);
        }
        if self.pending.as_slice().is_empty() {
            self.create_missing()?;
        }
        Ok(())
    }

    fn split(
        &mut self,
        step: Vec<FoundFile>,
        prepared: Vec<Result<PreparedFile, Error>>,
    ) -> (Vec<PreparedFile>, Vec<FoundFile>, Option<Error>) {
        let mut ready = Vec::new();
        let mut found_files = Vec::new();
        let mut blocker = None;
        for (found_file, result) in step.into_iter().zip(prepared) {
            match result {
                Ok(file) => {
                    ready.push(file);
                    found_files.push(found_file);
                }
                Err(error) if blocks_the_rest(&error) => {
                    self.not_reached.push(found_file.path);
                    blocker = Some(error);
                }
                Err(error) => self.failures.push(LeftOut {
                    path: found_file.path,
                    reason: Reason::Failed(error),
                }),
            }
        }
        (ready, found_files, blocker)
    }

    fn register(
        &mut self,
        ready: &[PreparedFile],
        found_files: Vec<FoundFile>,
    ) -> Result<(), Error> {
        let added = match self.library.add_prepared(ready) {
            Ok(added) => added,
            Err(error) => {
                let paths = found_files.into_iter().map(|found_file| found_file.path);
                self.not_reached.extend(paths);
                return Err(error);
            }
        };
        self.added += added.len();
        self.without_their_folder = added.len();
        let mut by_folder: BTreeMap<Option<usize>, Vec<ItemId>> = BTreeMap::new();
        for (entry, found_file) in added.into_iter().zip(found_files) {
            let items = by_folder.entry(found_file.folder_index).or_default();
            items.push(entry.item());
        }
        for (place, items) in by_folder {
            if let Some(folder) = self.folder_for(place)? {
                self.library.add_to_folder(&items, folder)?;
            }
            self.without_their_folder -= items.len();
        }
        Ok(())
    }

    fn folder_for(&mut self, place: Option<usize>) -> Result<Option<FolderId>, Error> {
        let Some(position) = place else {
            return Ok(self.destination);
        };
        if let Some(created) = self.found_folders[position].created_id {
            return Ok(Some(created));
        }
        let parent = self.folder_for(self.found_folders[position].parent)?;
        let name = &self.found_folders[position].name;
        let existing = self
            .existing_folders
            .iter()
            .find(|folder| folder.parent == parent && folder.name == *name);
        let folder = match existing {
            Some(existing) => existing.id,
            None => self.library.create_folder(name, parent)?,
        };
        self.found_folders[position].created_id = Some(folder);
        Ok(Some(folder))
    }

    fn create_missing(&mut self) -> Result<(), Error> {
        for position in 0..self.found_folders.len() {
            self.folder_for(Some(position))?;
        }
        Ok(())
    }
}

const fn blocks_the_rest(error: &Error) -> bool {
    matches!(
        error,
        Error::DiskFull { .. }
            | Error::LibraryInUse
            | Error::LibraryNotFound { .. }
            | Error::LostDatabase { .. }
            | Error::LostJournal { .. }
            | Error::ReplacedDatabase { .. }
    )
}

struct FoundFile {
    path: PathBuf,
    folder_index: Option<usize>,
}

struct FoundFolder {
    name: String,
    parent: Option<usize>,
    created_id: Option<FolderId>,
}

struct Scan {
    library: PathBuf,
    folders: Vec<FoundFolder>,
    files: Vec<FoundFile>,
    failures: Vec<LeftOut>,
}

impl Scan {
    fn outside(library: &Path) -> Self {
        Self {
            library: canonical(library),
            folders: Vec::new(),
            files: Vec::new(),
            failures: Vec::new(),
        }
    }

    fn collect(&mut self, path: &Path, parent: Option<usize>) {
        if canonical(path).starts_with(&self.library) {
            return;
        }
        match path.metadata() {
            Ok(metadata) if metadata.is_dir() => self.collect_folder(path, parent),
            Ok(metadata) if metadata.is_file() => self.files.push(FoundFile {
                path: path.to_owned(),
                folder_index: parent,
            }),
            Ok(_) => {}
            Err(cause) => {
                let path = path.to_owned();
                let error = Error::File {
                    path: path.clone(),
                    cause,
                };
                self.failures.push(LeftOut {
                    path,
                    reason: Reason::Failed(error),
                });
            }
        }
    }

    fn collect_folder(&mut self, path: &Path, parent: Option<usize>) {
        let Some(name) = path.file_name() else {
            return;
        };
        let Ok(mut inside) = content(path) else {
            self.failures.push(LeftOut {
                path: path.to_owned(),
                reason: Reason::UnreadableFolder,
            });
            return;
        };
        inside.sort();
        let current = self.folders.len();
        self.folders.push(FoundFolder {
            name: name.to_string_lossy().into_owned(),
            parent,
            created_id: None,
        });
        for child in inside {
            if !is_hidden(&child) && !is_folder_symlink(&child) {
                self.collect(&child, Some(current));
            }
        }
    }
}

fn content(folder: &Path) -> std::io::Result<Vec<PathBuf>> {
    std::fs::read_dir(folder)?
        .map(|entry| Ok(entry?.path()))
        .collect()
}

fn is_hidden(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|name| name.as_encoded_bytes().starts_with(b"."))
}

fn is_folder_symlink(path: &Path) -> bool {
    path.is_symlink() && path.is_dir()
}

fn canonical(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_owned())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};

    use rookery::store::{Error, Library, Query, Reader, Rule};
    use tempfile::TempDir;

    use super::{FILES_PER_STEP, Import, LeftOut, Reason};
    use crate::location::author;

    struct Workbench {
        temp_dir: TempDir,
    }

    impl Workbench {
        fn new() -> Self {
            let place = tempfile::tempdir().expect("the temporary folder accepts writes");
            Library::open_or_create(place.path().join("library"), author())
                .expect("the folder is new");
            Self { temp_dir: place }
        }

        fn write_file(&self, name: &str) -> PathBuf {
            let path = self.temp_dir.path().join(name);
            let folder = path.parent().expect("the file is in a folder");
            fs::create_dir_all(folder).expect("the temporary folder accepts writes");
            fs::write(&path, name).expect("the temporary folder accepts writes");
            path
        }

        fn library(&self) -> Library {
            Library::open(self.temp_dir.path().join("library"), author())
                .expect("the library opens")
        }

        fn new_import(&self, sources: &[PathBuf]) -> Import {
            Import::new(self.library(), sources, None).expect("the library answers")
        }

        fn import(&self, sources: &[PathBuf]) -> Import {
            let mut import = self.new_import(sources);
            while import.has_more() {
                import.advance().expect("the files go in");
            }
            import
        }

        fn reader(&self) -> Reader {
            self.library().reader().expect("the library opens")
        }

        fn count_in(&self) -> usize {
            self.reader()
                .count(&Query::default())
                .expect("the library answers")
        }

        fn names_by_folder(&self) -> BTreeMap<String, Vec<String>> {
            let reader = self.reader();
            let folders = reader.folders().expect("the library answers");
            let path = |mut current| {
                let mut parts = Vec::new();
                while let Some(folder) = folders.iter().find(|folder| Some(folder.id) == current) {
                    parts.insert(0, folder.name.clone());
                    current = folder.parent;
                }
                parts.join("/")
            };
            let mut found_files: BTreeMap<String, Vec<String>> = folders
                .iter()
                .map(|folder| (path(Some(folder.id)), Vec::new()))
                .collect();
            let items = reader
                .item_ids(&Query::default())
                .expect("the library answers");
            for item in items {
                let details = reader.details(item).expect("the item exists");
                let position = path(details.folders.first().copied());
                found_files.entry(position).or_default().push(details.name);
            }
            found_files.values_mut().for_each(|names| names.sort());
            found_files
        }
    }

    fn texts(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn a_folder_with_subfolders_keeps_its_structure() {
        let bench = Workbench::new();
        bench.write_file("Birds/magpie.txt");
        bench.write_file("Birds/Black/crow.txt");
        bench.write_file("Birds/Black/Northern/jay.txt");
        bench.write_file("Birds/.DS_Store");
        fs::create_dir(bench.temp_dir.path().join("Birds/Empty"))
            .expect("the temporary folder accepts writes");
        let loose_file = bench.write_file("loose.txt");
        bench.import(&[bench.temp_dir.path().join("Birds"), loose_file]);
        assert_eq!(
            bench.names_by_folder(),
            BTreeMap::from([
                (String::new(), texts(&["loose.txt"])),
                ("Birds".to_owned(), texts(&["magpie.txt"])),
                ("Birds/Black".to_owned(), texts(&["crow.txt"])),
                ("Birds/Black/Northern".to_owned(), texts(&["jay.txt"])),
                ("Birds/Empty".to_owned(), Vec::new()),
            ])
        );
    }

    #[test]
    fn an_existing_folder_in_the_same_place_receives_the_new_files() {
        let bench = Workbench::new();
        bench.write_file("Birds/magpie.txt");
        bench.import(&[bench.temp_dir.path().join("Birds")]);
        fs::remove_file(bench.temp_dir.path().join("Birds/magpie.txt")).expect("the file exists");
        bench.write_file("Birds/crow.txt");
        bench.import(&[bench.temp_dir.path().join("Birds")]);
        assert_eq!(
            bench.names_by_folder(),
            BTreeMap::from([("Birds".to_owned(), texts(&["crow.txt", "magpie.txt"]))])
        );
    }

    #[test]
    fn with_a_destination_everything_goes_inside_it() {
        let bench = Workbench::new();
        let loose_file = bench.write_file("loose.txt");
        bench.write_file("Birds/magpie.txt");
        let destination = bench
            .library()
            .create_folder("Trip", None)
            .expect("the folder is created");
        let sources = [loose_file, bench.temp_dir.path().join("Birds")];
        let mut import =
            Import::new(bench.library(), &sources, Some(destination)).expect("the library answers");
        import.advance().expect("the files go in");
        assert_eq!(
            bench.names_by_folder(),
            BTreeMap::from([
                ("Trip".to_owned(), texts(&["loose.txt"])),
                ("Trip/Birds".to_owned(), texts(&["magpie.txt"])),
            ])
        );
    }

    #[test]
    fn stopping_midway_keeps_what_was_already_added() {
        let bench = Workbench::new();
        let count = FILES_PER_STEP * 3;
        let sources: Vec<PathBuf> = (0..count)
            .map(|number| bench.write_file(&format!("{number}.txt")))
            .collect();
        let mut import = bench.new_import(&sources);
        import.advance().expect("the files go in");
        assert_eq!(import.done_count(), FILES_PER_STEP);
        assert!(import.has_more());
        drop(import);
        assert_eq!(bench.count_in(), FILES_PER_STEP);
    }

    #[test]
    fn deleting_the_source_afterwards_does_not_affect_the_item() {
        let bench = Workbench::new();
        let source = bench.write_file("magpie.txt");
        bench.import(std::slice::from_ref(&source));
        fs::remove_file(&source).expect("the original stays where it was");
        let reader = bench.reader();
        let items = reader
            .item_ids(&Query::default())
            .expect("the library answers");
        let added = reader
            .original_path(items[0])
            .expect("the item has an original");
        assert_eq!(
            fs::read(added).expect("the copy stays in the library"),
            b"magpie.txt"
        );
    }

    #[test]
    fn what_does_not_open_becomes_a_failure_and_the_rest_is_added() {
        let bench = Workbench::new();
        let missing = bench.temp_dir.path().join("gone.txt");
        let sources = [missing.clone(), bench.write_file("magpie.txt")];
        let import = bench.import(&sources);
        assert_eq!(import.total(), 2);
        assert_eq!(import.added(), 1);
        let failed: Vec<&Path> = import
            .failures()
            .iter()
            .map(|failure| failure.path.as_path())
            .collect();
        assert_eq!(failed, [missing.as_path()]);
    }

    #[test]
    fn a_folder_without_permission_is_reported_as_a_folder() {
        let bench = Workbench::new();
        bench.write_file("Birds/magpie.txt");
        bench.write_file("Birds/Closed/crow.txt");
        let closed_folder = bench.temp_dir.path().join("Birds/Closed");
        let set_mode = |mode| {
            fs::set_permissions(&closed_folder, fs::Permissions::from_mode(mode))
                .expect("the folder belongs to this user");
        };
        set_mode(0o000);
        let import = bench.import(&[bench.temp_dir.path().join("Birds")]);
        set_mode(0o755);
        assert_eq!(import.added(), 1);
        let left_out = import.into_left_out();
        assert_eq!(left_out.len(), 1);
        assert_eq!(left_out[0].path, closed_folder);
        assert!(matches!(left_out[0].reason, Reason::UnreadableFolder));
    }

    #[test]
    fn deleting_the_destination_midway_lists_what_was_not_added() {
        let bench = Workbench::new();
        let destination = bench
            .library()
            .create_folder("Trip", None)
            .expect("the folder is created");
        let mut sources = vec![bench.temp_dir.path().join("gone.txt")];
        sources.extend(
            (0..FILES_PER_STEP * 3).map(|number| bench.write_file(&format!("{number}.txt"))),
        );
        let mut import =
            Import::new(bench.library(), &sources, Some(destination)).expect("the library answers");
        import.advance().expect("the files go in");
        bench
            .library()
            .delete_folder(destination)
            .expect("the folder exists");
        assert_eq!(import.without_their_folder(), 0);
        assert!(import.advance().is_err());
        assert_eq!(import.without_their_folder(), FILES_PER_STEP);
        assert_eq!(import.added(), bench.count_in());
        assert_eq!(import.added() + import.left_out_count(), import.total());
        let mut expected = sources.split_off(FILES_PER_STEP * 2 + 1);
        expected.insert(0, bench.temp_dir.path().join("gone.txt"));
        assert_eq!(paths(import.into_left_out()), expected);
    }

    #[test]
    fn the_file_that_filled_the_disk_is_listed_too() {
        let bench = Workbench::new();
        let sources = [bench.write_file("magpie.txt"), bench.write_file("crow.txt")];
        let mut import = bench.new_import(&sources);
        let step = import.pending.by_ref().collect();
        let full = || Err(Error::DiskFull { missing: 1 });
        let (ready, _, blocker) = import.split(step, vec![full(), full()]);
        assert!(ready.is_empty());
        assert!(matches!(blocker, Some(Error::DiskFull { .. })));
        assert_eq!(import.left_out_count(), 2);
        assert_eq!(paths(import.into_left_out()), sources);
    }

    #[test]
    fn a_library_in_use_stops_the_rest_without_a_failure_for_each_file() {
        let bench = Workbench::new();
        let sources: Vec<PathBuf> = (0..=FILES_PER_STEP)
            .map(|number| bench.write_file(&format!("{number}.txt")))
            .collect();
        let mut import = bench.new_import(&sources);
        let step: Vec<_> = import.pending.by_ref().take(FILES_PER_STEP).collect();
        let prepared = step.iter().map(|_| Err(Error::LibraryInUse)).collect();
        let (_, _, blocker) = import.split(step, prepared);
        assert!(matches!(blocker, Some(Error::LibraryInUse)));
        assert!(import.failures().is_empty());
        assert_eq!(paths(import.into_left_out()), sources);
    }

    fn stop_midway(change_the_library: impl FnOnce(&Path)) -> Error {
        let bench = Workbench::new();
        let sources: Vec<PathBuf> = (10..10 + FILES_PER_STEP * 3)
            .map(|number| bench.write_file(&format!("{number}.txt")))
            .collect();
        let mut import = bench.new_import(&sources);
        import.advance().expect("the files go in");
        change_the_library(&bench.temp_dir.path().join("library"));
        let error = import.advance().expect_err("the library changed");
        assert_eq!(import.added(), FILES_PER_STEP);
        assert!(import.failures().is_empty(), "{error}");
        let mut not_added = paths(import.into_left_out());
        not_added.sort();
        assert_eq!(not_added, sources[FILES_PER_STEP..]);
        error
    }

    fn delete_files(folder: &Path, names: &[&str]) {
        for name in names {
            fs::remove_file(folder.join(name)).expect("the open library has this file");
        }
    }

    #[test]
    fn a_deleted_database_stops_the_import_at_once() {
        let error = stop_midway(|library| {
            delete_files(library, &["rookery.db", "rookery.db-shm", "rookery.db-wal"]);
        });
        assert!(matches!(error, Error::LostDatabase { .. }), "{error}");
    }

    #[test]
    fn a_deleted_journal_stops_the_import_at_once() {
        let error = stop_midway(|library| delete_files(library, &["rookery.db-wal"]));
        assert!(matches!(error, Error::LostJournal { .. }), "{error}");
    }

    #[test]
    fn a_replaced_database_stops_the_import_at_once() {
        let other = Workbench::new();
        let error = stop_midway(|library| {
            let database = other.temp_dir.path().join("library/rookery.db");
            fs::rename(database, library.join("rookery.db")).expect("both are on the same disk");
        });
        assert!(matches!(error, Error::ReplacedDatabase { .. }), "{error}");
    }

    fn paths(left_out: Vec<LeftOut>) -> Vec<PathBuf> {
        left_out.into_iter().map(|left_out| left_out.path).collect()
    }

    #[test]
    fn the_library_is_not_added_to_itself() {
        let bench = Workbench::new();
        bench.import(&[bench.write_file("magpie.txt")]);
        bench.import(&[bench.temp_dir.path().to_owned()]);
        assert_eq!(bench.count_in(), 2);
    }

    #[test]
    fn a_hidden_file_is_added_only_when_chosen() {
        let bench = Workbench::new();
        let hidden_file = bench.write_file("Birds/.noted.txt");
        let birds = bench.temp_dir.path().join("Birds");
        assert_eq!(bench.import(&[birds]).total(), 0);
        assert_eq!(bench.import(&[hidden_file]).total(), 1);
    }

    #[test]
    fn a_folder_symlink_does_not_make_the_scan_loop() {
        let bench = Workbench::new();
        bench.write_file("Birds/magpie.txt");
        let birds = bench.temp_dir.path().join("Birds");
        std::os::unix::fs::symlink(&birds, birds.join("again")).expect("the link is created");
        assert_eq!(bench.import(&[birds]).total(), 1);
    }

    #[test]
    fn without_a_folder_the_new_item_goes_to_the_inbox() {
        let bench = Workbench::new();
        bench.import(&[bench.write_file("magpie.txt")]);
        let unfiled = Query::default().with(Rule::Unfiled);
        assert_eq!(bench.reader().count(&unfiled).ok(), Some(1));
    }
}
