#![warn(
    missing_docs,
    unreachable_pub,
    clippy::missing_errors_doc,
    clippy::missing_panics_doc
)]
//! Interplay ACM, WAVC and game sound file handling.
//!
//! Sounds: [`detect`] names a file's container by its first bytes; [`input`] reads it into [`pcm::Audio`], ACM and
//! WAVC through [`acm`] and [`wavc`] with [`analysis`] weighing their headers against the content; [`output`]
//! writes audio as ACM, WAVC, RIFF WAV or Ogg Vorbis; [`repair`] corrects headers in place from what reading
//! established, and lip files' length fields from their last marker.
//!
//! Lip sync: [`msg`] finds a voiced line's text in its [`language`], [`g2p`] turns it into phonemes (other languages
//! than English by eSpeak, its data downloaded by [`fetch`]), [`speech`] analyses the sound,
//! [`lipalign`] places the phonemes on it (or picks the likeliest from the sound alone), and [`lipgen`] shapes them
//! into a [`lip::Lip`], the file format [`lip`] reads, writes and checks; [`lipqual`] judges how well one follows its
//! sound.
//!
//! The binaries print through [`print`](mod@print), which survives a closed pipe.

pub use interplay_acm::{acm, wavc};
pub mod analysis;
pub mod detect;
pub mod fetch;
pub mod g2p;
pub mod input;
pub mod language;
pub mod lip;
pub mod lipalign;
pub mod lipgen;
pub mod lipqual;
pub mod msg;
pub mod output;
pub mod pcm;
pub mod print;
pub mod repair;
pub mod speech;
#[cfg(test)]
mod testaudio;
