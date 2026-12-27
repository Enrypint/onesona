//! The avatars folder, as games see it.

use std::path::Path;
use std::sync::Arc;
use std::thread::sleep;
use std::time::{Duration, Instant};

use sona::Package;
use sona_native::library::{Library, Loaded, Lookup};

const PIP: &str = "dev.sona.pip";

fn until<T>(library: &mut Library, mut found: impl FnMut(&mut Library) -> Option<T>) -> T {
    let begin = Instant::now();
    loop {
        library.poll();
        if let Some(result) = found(library) {
            return result;
        }
        assert!(begin.elapsed() < Duration::from_secs(60), "nothing happens");
        sleep(Duration::from_millis(5));
    }
}

fn load(library: &mut Library) -> Arc<Loaded> {
    until(library, |library| match library.get(PIP) {
        Lookup::Ready(loaded) => Some(loaded.clone()),
        Lookup::Loading => None,
        Lookup::Failed(reason) => panic!("{reason}"),
        Lookup::Missing => panic!("it is missing"),
    })
}

#[test]
fn hashes_are_known_before_avatars_are_loaded() {
    let home = tempfile::tempdir().unwrap();
    let avatars = home.path().join("avatars");
    std::fs::create_dir(&avatars).unwrap();
    std::fs::write(avatars.join("broken.sona"), "nothing").unwrap();
    let pip = Package::read_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../avatars/pip")).unwrap();
    std::fs::write(avatars.join("pip.sona"), pip.zip().unwrap()).unwrap();

    let mut library = Library::open(home.path(), "garrysmod", 64);
    let entries = until(&mut library, |library| Some(library.entries.clone()).filter(|entries| !entries.is_empty()));
    assert!(entries[0].hash.is_none() && entries[0].error.is_some());
    let loaded = load(&mut library);
    assert_eq!((entries[1].id.as_str(), entries[1].hash.as_ref()), (PIP, Some(&loaded.hash)));

    // Only the caller still holds a forgotten avatar, and it can be had again.
    library.forget(PIP);
    assert_eq!(Arc::strong_count(&loaded), 1);
    assert_ne!(load(&mut library).number, loaded.number);
}
