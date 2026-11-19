#![warn(
    missing_docs,
    unreachable_pub,
    clippy::missing_errors_doc,
    clippy::missing_panics_doc
)]
//! Interplay ACM encoding, whole-stream and block decoding, and WAVC headers.
//!
//! No file access is needed: callers supply bytes and receive interleaved 16-bit samples.

pub mod acm;
pub mod wavc;
