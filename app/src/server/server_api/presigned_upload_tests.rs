use std::collections::HashMap;
use std::fs;

use futures::executor::block_on;
use mockito::{Matcher, Server};
use tempfile::tempdir;

use super::*;
use crate::server::server_api::ai::{FileArtifactUploadHeaderInfo, FileArtifactUploadTargetInfo};
use crate::server::server_api::harness_support::{UploadField, UploadFieldValue};

/// Drive a future to completion on a fresh Tokio runtime. Required for tests
/// that exercise `FileUploadBody`, which hashes the file via `spawn_blocking`
/// and therefore needs an actual Tokio reactor - `futures::executor::block_on`
/// works for the other tests because they never touch Tokio's blocking pool.
fn block_on_tokio<F: std::future::Future>(fut: F) -> F::Output {
    tokio::runtime::Runtime::new().unwrap().block_on(fut)
}

#[test]
fn encode_crc32c_base64_matches_spec_example() {
    assert_eq!(encode_crc32c_base64(0x1234_5678), "EjRWeA==");
}

#[test]
fn vec_upload_body_hashes_its_buffer() {
    block_on(async {
        let body: Vec<u8> = b"artifact payload".to_vec();
        let checksum = body.compute_crc32c_base64().await.unwrap();
        assert_eq!(
            checksum,
            encode_crc32c_base64(CRC32C.checksum(b"artifact payload"))
        );
    });
}

/// Mockito matcher that captures the raw request body so individual fields of
/// a multipart payload can be asserted without depending on reqwest's boundary.
fn matches_multipart_field(name: &'static str, expected: &'static str) -> Matcher {
    // mockito matches on the body as a raw byte slice; we look for the form-data
    // disposition header and the expected value within the same part.
    Matcher::Regex(format!(
        "name=\"{name}\"\r\n\r\n{expected}\r\n",
        name = regex::escape(name),
        expected = regex::escape(expected)
    ))
}

#[test]
fn multipart_post_requires_content_data_field() {
    block_on(async {
        let target = UploadTarget {
            url: "https://example.com/upload".to_string(),
            method: "POST".to_string(),
            headers: HashMap::new(),
            fields: vec![UploadField {
                name: "key".to_string(),
                value: UploadFieldValue::Static {
                    value: "presigned/object/key".to_string(),
                },
            }],
        };
        let normalized = NormalizedUploadTarget::from(&target);

        let err = build_multipart_form(&normalized, b"missing content data".to_vec(), None)
            .await
            .unwrap_err();

        assert!(
            err.to_string()
                .contains("Multipart upload must contain exactly one ContentData field")
        );
    });
}
