//! Protobuf definitions fetched from a server or a link, kept between launches.

use std::io::{Read, Write};

use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use openssl::sha::sha256;
use rusqlite::{OptionalExtension, params};

use crate::{Db, DbError, now};

/// Definitions nobody opens for this many milliseconds are dropped.
const UNUSED: i64 = 90 * 24 * 60 * 60 * 1000;

pub struct KeptSchema {
    /// Decompressed `FileDescriptorSet`.
    pub descriptor: Vec<u8>,
    pub fetched_at: i64,
}

/// `origin` is the server address (scheme, host, port) or a link.
fn key(origin: &str) -> String {
    sha256(origin.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

impl Db {
    pub fn grpc_schema(
        &self,
        workspace: &str,
        origin: &str,
    ) -> Result<Option<KeptSchema>, DbError> {
        let key = key(origin);
        let connection = self.lock();
        let found: Option<(Vec<u8>, i64)> = connection
            .prepare_cached(
                "UPDATE grpc_schema SET opened_at = ?3 WHERE workspace = ?1 AND key = ?2
                 RETURNING descriptor, fetched_at",
            )?
            .query_row(params![workspace, key, now()], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .optional()?;
        drop(connection);
        // A damaged entry counts as missing; it is simply fetched again.
        Ok(found.and_then(|(packed, fetched_at)| {
            let mut descriptor = vec![];
            GzDecoder::new(packed.as_slice())
                .read_to_end(&mut descriptor)
                .ok()?;
            Some(KeptSchema {
                descriptor,
                fetched_at,
            })
        }))
    }

    pub fn keep_grpc_schema(
        &self,
        workspace: &str,
        origin: &str,
        descriptor: &[u8],
    ) -> Result<(), DbError> {
        let mut packed = GzEncoder::new(vec![], Compression::default());
        // Writing to memory cannot fail.
        let _ = packed.write_all(descriptor);
        let packed = packed.finish().unwrap_or_default();
        let at = now();
        let connection = self.lock();
        connection.execute(
            "DELETE FROM grpc_schema WHERE opened_at < ?1",
            [at - UNUSED],
        )?;
        connection.execute(
            "INSERT INTO grpc_schema (workspace, key, descriptor, fetched_at, opened_at)
             VALUES (?1, ?2, ?3, ?4, ?4)
             ON CONFLICT (workspace, key)
             DO UPDATE SET descriptor = ?3, fetched_at = ?4, opened_at = ?4",
            params![workspace, key(origin), packed, at],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descriptor_comes_back_and_the_address_is_not_stored() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open(&dir.path().join("s1post.db")).unwrap();
        let origin = "https://shop.test:8443";
        db.keep_grpc_schema("w", origin, b"descriptor").unwrap();
        let kept = db.grpc_schema("w", origin).unwrap().unwrap();
        assert_eq!(kept.descriptor, b"descriptor");
        assert!(db.grpc_schema("other", origin).unwrap().is_none());
        let stored: String = db
            .lock()
            .query_row("SELECT key FROM grpc_schema", [], |row| row.get(0))
            .unwrap();
        assert!(!stored.contains("shop"), "{stored}");
    }
}
