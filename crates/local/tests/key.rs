//! The app, a terminal command and a background process may all be the first to need a machine's key.

use std::{sync::Barrier, thread};

use s1post_local::{FileKey, KeySource};

#[test]
fn everyone_who_is_first_to_need_the_key_gets_the_same_one() {
    let dir = tempfile::tempdir().unwrap();
    for round in 0..50 {
        let path = dir.path().join(format!("key-{round}"));
        let together = Barrier::new(8);

        let keys: Vec<Result<Vec<u8>, String>> = thread::scope(|scope| {
            let asking: Vec<_> = (0..8)
                .map(|_| {
                    scope.spawn(|| {
                        together.wait();
                        let key = FileKey(path.clone()).key();
                        key.map(|key| key.bytes().to_vec())
                            .map_err(|error| error.to_string())
                    })
                })
                .collect();
            asking.into_iter().map(|one| one.join().unwrap()).collect()
        });

        let first = keys[0].clone();
        assert!(first.is_ok(), "{keys:?}");
        assert!(keys.iter().all(|key| *key == first), "{keys:?}");
    }
}
