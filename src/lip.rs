//! Fallout lip-sync files (`.lip`, version 2): a mouth shape per stretch of a speech sound.
//!
//! Big-endian. A 44-byte header (eight `i32`, an 8-byte name, a 4-byte extension), a phoneme byte per shape, then a
//! (type, position) `i32` pair per marker. Phoneme `i` shows from marker `i` to marker `i + 1`; the last marker ends
//! the line. A position is a byte offset into the sound's decoded 16-bit data, all channels interleaved: 2 x a sample
//! index, whatever rate or channel count the sound plays at.

use std::path::{Component, Path, PathBuf};

use crate::pcm::Audio;

/// Header size; phonemes start here.
pub const HEADER_LEN: usize = 44;
/// Where the length field (a big-endian `i32`) sits.
pub const LEN_OFFSET: usize = 16;
/// The only version read and written; version 1 is an engine save-file layout no shipped file uses.
pub const VERSION: i32 = 2;
/// The second header field, unused by the engine, in every original file.
pub const FIELD_04: i32 = 0x5800;
/// The extension field of every original file; the engine replaces it with `ACM`.
pub const EXTENSION: [u8; 4] = *b"VOC\0";
/// Phoneme codes the engine knows: 0 to 41. Fallout 2 CE reads larger ones as 0; the original exe indexes its
/// tables with them unchecked.
pub const PHONEME_COUNT: u8 = 42;
/// With this many markers or fewer the engine logs "Too few markers to stop speech" and skips its wrap check.
pub const FEW_MARKERS: usize = 5;
/// The head frame the engine shows for each phoneme code.
const HEAD_FRAME: [u8; PHONEME_COUNT as usize] = [
    0, 3, 1, 1, 3, 1, 1, 1, 7, 8, 7, 3, 1, 8, 1, 7, 7, 6, 6, 2, 2, 2, 2, 4, 4, 5, 5, 2, 2, 2, 2, 2, 6, 2, 2, 5, 8, 2,
    2, 2, 2, 8,
];
/// The head frame of closed lips: m, p, b.
pub const CLOSED: u8 = 6;

/// The head frame the engine shows for phoneme `code`: the resting mouth, 0, for a code past [`PHONEME_COUNT`], as
/// Fallout 2 CE reads it.
pub fn head_frame(code: u8) -> u8 {
    HEAD_FRAME.get(usize::from(code)).copied().unwrap_or(0)
}

/// The position of interleaved sample `sample` of the decoded sound: 2 bytes a sample.
pub const fn position(sample: i64) -> i64 {
    2 * sample
}

/// The name field for a sound named `name`: its first 8 bytes, ASCII upper-cased, NUL-padded.
fn name_field(name: &str) -> [u8; 8] {
    let mut field = [0; 8];
    for (f, b) in field.iter_mut().zip(name.bytes()) {
        *f = b.to_ascii_uppercase();
    }
    field
}

/// A sound longer than a lip file's 32-bit positions reach: about 13 hours of mono speech.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("too long for a lip file")]
pub struct TooLong;

/// The position a lip file ends at for a decoded sound of `samples` interleaved samples.
///
/// # Errors
///
/// When the position does not fit a lip file's 32 bits.
pub fn end(samples: usize) -> Result<i32, TooLong> {
    i64::try_from(samples)
        .ok()
        .filter(|&s| s <= i64::from(i32::MAX))
        .and_then(|s| i32::try_from(position(s)).ok())
        .ok_or(TooLong)
}

/// A lip-sync file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lip {
    /// Header field at 0x04 (unused; [`FIELD_04`] in original files).
    pub field_04: i32,
    /// Bit 0 makes the line loop.
    pub flags: i32,
    /// Header field at 0x0C (unused; 0 in original files).
    pub field_0c: i32,
    /// The sound's length in position units, as stored; the engine ignores it.
    pub len: i32,
    /// Header field at 0x18 (unused; 0 in original files).
    pub field_18: i32,
    /// The name of the sound the engine loads for this line, NUL-padded.
    pub name: [u8; 8],
    /// The extension field ([`EXTENSION`] in original files).
    pub extension: [u8; 4],
    /// One code per shape.
    pub phonemes: Vec<u8>,
    /// One more than the phonemes: where each shape starts, then the end.
    pub markers: Vec<Marker>,
}

/// Where a shape starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Marker {
    /// 1 or 0 (unused by the engine; original files mark placed boundaries 1 and interpolated ones 0).
    pub kind: i32,
    /// Byte offset into the decoded sound.
    pub position: i32,
}

/// Why bytes are not a readable lip file.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LipError {
    /// Not a version 2 lip file.
    #[error("not a lip file")]
    NotLip,
    /// The engine's save-file layout.
    #[error("version 1 lip file, not supported")]
    Version1,
    /// A phoneme or marker count below 1.
    #[error("phoneme count {phonemes} or marker count {markers} below 1")]
    EmptyCounts {
        /// As stored.
        phonemes: i32,
        /// As stored.
        markers: i32,
    },
    /// The counts need more bytes than the file has.
    #[error("truncated: its counts need {needed} bytes, the file has {have}")]
    Truncated {
        /// Bytes the counts call for.
        needed: u64,
        /// Bytes present.
        have: usize,
    },
}

/// How much a problem matters to the engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    /// Harmless to the engine, or only logged by it.
    Warning,
    /// Misplays, or misreads in the original exe.
    Error,
}

/// A problem in a readable lip file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// Phoneme codes of [`PHONEME_COUNT`] or more.
    BadCodes {
        /// How many.
        count: usize,
        /// The first one's index.
        first: usize,
    },
    /// A marker before the one preceding it.
    Backwards {
        /// Its index.
        index: usize,
    },
    /// The first marker is not (1, 0).
    BadFirstMarker(Marker),
    /// Marker count other than phoneme count + 1.
    CountMismatch {
        /// Phonemes.
        phonemes: usize,
        /// Markers.
        markers: usize,
    },
    /// [`FEW_MARKERS`] markers or fewer.
    FewMarkers(usize),
    /// Flags other than 0.
    Flags(i32),
    /// `len` other than the last marker's position.
    Len {
        /// As stored.
        stored: i32,
        /// The last marker's position.
        last: i32,
    },
    /// A name field other than the file's own base name.
    Name {
        /// The name field.
        stored: String,
        /// The file's base name.
        expected: String,
    },
}

impl Problem {
    /// How much it matters.
    pub fn severity(&self) -> Severity {
        match self {
            // The engine loads the sound the name field names, so another name plays another sound for the line.
            Problem::BadCodes { .. }
            | Problem::Backwards { .. }
            | Problem::CountMismatch { .. }
            | Problem::Name { .. } => Severity::Error,
            Problem::BadFirstMarker(_) | Problem::FewMarkers(_) | Problem::Flags(_) | Problem::Len { .. } => {
                Severity::Warning
            }
        }
    }
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Problem::BadCodes { count, first } => {
                write!(
                    f,
                    "{count} phoneme codes of {PHONEME_COUNT} or more, the first at {first}"
                )
            }
            Problem::Backwards { index } => write!(f, "marker {index} is before the one preceding it"),
            Problem::BadFirstMarker(m) => write!(f, "the first marker is ({}, {}), not (1, 0)", m.kind, m.position),
            Problem::CountMismatch { phonemes, markers } => {
                write!(
                    f,
                    "{markers} markers for {phonemes} phonemes (should be {})",
                    phonemes + 1
                )
            }
            Problem::FewMarkers(n) => write!(f, "{n} markers: the engine wants {} or more", FEW_MARKERS + 1),
            Problem::Flags(v) => write!(f, "flags {v} (bit 0 loops the line)"),
            Problem::Len { stored, last } => write!(f, "length field {stored}, the last marker is {last}"),
            Problem::Name { stored, expected } => write!(f, "names sound {stored}, the file is {expected}"),
        }
    }
}

/// How a lip file's length (its last marker) fits a sound.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fit {
    /// Made for this sound.
    Matches,
    /// Off by exactly this factor (2, 4, 1/2, 1/4): made for the sound at another rate or channel count.
    Scaled(f64),
    /// Ends this many milliseconds after the sound (before it, when negative).
    Off {
        /// Milliseconds.
        ms: f64,
    },
}

/// Below this a lip file's timing error goes unseen on the talking heads: a mouth shape holds 110 ms (the median in
/// Interplay's files), and viewers first notice sound ahead of the picture at about 45 ms (ITU-R BT.1359).
const UNSEEN_MS: f64 = 50.0;
/// Past this it is seen: more than a mouth shape, and past the 125 ms at which viewers notice sound lagging.
const SEEN_MS: f64 = 150.0;

impl Fit {
    /// How much it matters, if at all.
    pub fn severity(&self) -> Option<Severity> {
        match self {
            Fit::Matches => None,
            Fit::Scaled(_) => Some(Severity::Error),
            Fit::Off { ms } if ms.abs() < UNSEEN_MS => None,
            Fit::Off { ms } if ms.abs() <= SEEN_MS => Some(Severity::Warning),
            Fit::Off { .. } => Some(Severity::Error),
        }
    }

    /// Whether the lip file places its shapes by this sound, so that judging them against it means something: not
    /// when it was made for another length.
    pub fn for_this_sound(&self) -> bool {
        self.severity() != Some(Severity::Error)
    }
}

/// How `last` (a lip file's last marker) fits `sound`: within 0.01% or 2 bytes, whichever is more (resampling
/// rounds the sample count).
pub fn fit(last: i32, sound: &Audio) -> Fit {
    let want = position(sound.len() as i64) as f64;
    let last = f64::from(last);
    let near = |a: f64, b: f64| (a - b).abs() <= (b * 1e-4).max(2.0);
    if near(last, want) {
        return Fit::Matches;
    }
    for factor in [2.0, 4.0, 0.5, 0.25] {
        if near(last, want * factor) {
            return Fit::Scaled(factor);
        }
    }
    // Two bytes a sample, all channels counted.
    let frames = (last - want) / 2.0 / f64::from(sound.channels);
    Fit::Off {
        ms: frames * 1000.0 / f64::from(sound.rate),
    }
}

/// `p`, an existing file, as its directory spells it: on a case-insensitive file system (Windows, macOS) `X.acm`
/// finds `x.acm`, and the name reported should be the file's own. Unlisted (an unreadable directory), `p` as given.
fn as_listed(p: PathBuf) -> PathBuf {
    let (Some(dir), Some(name)) = (p.parent(), p.file_name()) else {
        return p;
    };
    let Ok(entries) = std::fs::read_dir(dir) else {
        return p;
    };
    let names: Vec<std::ffi::OsString> = entries.filter_map(|e| e.ok().map(|e| e.file_name())).collect();
    if names.iter().any(|n| n == name) {
        return p;
    }
    let listed = names
        .into_iter()
        .find(|n| n.eq_ignore_ascii_case(name))
        .map(|n| dir.join(n));
    listed.unwrap_or(p)
}

fn read_i32(bytes: &[u8], at: usize) -> i32 {
    let mut b = [0; 4];
    b.copy_from_slice(&bytes[at..at + 4]);
    i32::from_be_bytes(b)
}

/// Whether `bytes` start as a version 2 lip file: the version and the extension field, whatever the counts (a
/// truncated file is still recognised, so that it can be reported).
pub fn looks_like(bytes: &[u8]) -> bool {
    bytes.len() >= HEADER_LEN && read_i32(bytes, 0) == VERSION && bytes[40..44] == EXTENSION
}

impl Lip {
    /// A new file for the sound named `name` (its base name, upper-cased and cut to 8 bytes).
    pub fn new(name: &str, phonemes: Vec<u8>, markers: Vec<Marker>) -> Lip {
        let field = name_field(name);
        let len = markers.last().map_or(0, |m| m.position);
        Lip {
            field_04: FIELD_04,
            flags: 0,
            field_0c: 0,
            len,
            field_18: 0,
            name: field,
            extension: EXTENSION,
            phonemes,
            markers,
        }
    }

    /// Reads a version 2 file; any extension field is accepted, as the engine accepts it.
    ///
    /// # Errors
    ///
    /// When `bytes` are not a version 2 lip file, or its counts do not fit them.
    pub fn parse(bytes: &[u8]) -> Result<Lip, LipError> {
        if bytes.len() < HEADER_LEN {
            return Err(LipError::NotLip);
        }
        match read_i32(bytes, 0) {
            VERSION => {}
            1 => return Err(LipError::Version1),
            _ => return Err(LipError::NotLip),
        }
        let (phonemes, markers) = (read_i32(bytes, 20), read_i32(bytes, 28));
        if phonemes < 1 || markers < 1 {
            return Err(LipError::EmptyCounts { phonemes, markers });
        }
        let (n, m) = (phonemes as usize, markers as usize);
        // In 64 bits: two counts of up to 2^31 overflow a 32-bit size.
        let needed = (HEADER_LEN + n) as u64 + 8 * m as u64;
        if (bytes.len() as u64) < needed {
            return Err(LipError::Truncated {
                needed,
                have: bytes.len(),
            });
        }
        let mut name = [0; 8];
        name.copy_from_slice(&bytes[32..40]);
        let mut extension = [0; 4];
        extension.copy_from_slice(&bytes[40..44]);
        let at = HEADER_LEN + n;
        Ok(Lip {
            field_04: read_i32(bytes, 4),
            flags: read_i32(bytes, 8),
            field_0c: read_i32(bytes, 12),
            len: read_i32(bytes, LEN_OFFSET),
            field_18: read_i32(bytes, 24),
            name,
            extension,
            phonemes: bytes[HEADER_LEN..at].to_vec(),
            markers: (0..m)
                .map(|i| Marker {
                    kind: read_i32(bytes, at + 8 * i),
                    position: read_i32(bytes, at + 8 * i + 4),
                })
                .collect(),
        })
    }

    /// The file's bytes.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(HEADER_LEN + self.phonemes.len() + 8 * self.markers.len());
        for v in [
            VERSION,
            self.field_04,
            self.flags,
            self.field_0c,
            self.len,
            self.phonemes.len() as i32,
            self.field_18,
            self.markers.len() as i32,
        ] {
            out.extend_from_slice(&v.to_be_bytes());
        }
        out.extend_from_slice(&self.name);
        out.extend_from_slice(&self.extension);
        out.extend_from_slice(&self.phonemes);
        for m in &self.markers {
            out.extend_from_slice(&m.kind.to_be_bytes());
            out.extend_from_slice(&m.position.to_be_bytes());
        }
        out
    }

    /// The name field as text, up to its first NUL (bytes read as Latin-1).
    pub fn name(&self) -> String {
        self.name
            .iter()
            .take_while(|&&b| b != 0)
            .map(|&b| char::from(b))
            .collect()
    }

    /// The sound the game plays with this lip file, read from `path`: the ACM its name field names, beside it (the
    /// name as stored or in lower case, `.acm` or `.ACM`), spelled as its directory lists it. `None` when the name is
    /// empty or a path (`../x`, `/x`), or no such file exists.
    pub fn sound_beside(&self, path: &Path) -> Option<PathBuf> {
        let name = self.name();
        if !matches!(
            Path::new(&name).components().collect::<Vec<_>>().as_slice(),
            [Component::Normal(_)]
        ) {
            return None;
        }
        let dir = path.parent().unwrap_or(Path::new("."));
        [name.clone(), name.to_lowercase()]
            .iter()
            .flat_map(|n| ["acm", "ACM"].map(|ext| dir.join(format!("{n}.{ext}"))))
            .find(|p| p.is_file())
            .map(as_listed)
    }

    /// The last marker's position: the sound's length in position units, by the markers.
    pub fn last(&self) -> i32 {
        self.markers.last().map_or(0, |m| m.position)
    }

    /// Its problems; `base_name` (the file's name without extension), when given, is compared with the name field
    /// (case-insensitively, over the 8 bytes the field holds).
    pub fn validate(&self, base_name: Option<&str>) -> Vec<Problem> {
        let mut out = Vec::new();
        let bad: Vec<usize> = (0..self.phonemes.len())
            .filter(|&i| self.phonemes[i] >= PHONEME_COUNT)
            .collect();
        if let Some(&first) = bad.first() {
            out.push(Problem::BadCodes {
                count: bad.len(),
                first,
            });
        }
        for (i, w) in self.markers.windows(2).enumerate() {
            if w[1].position < w[0].position {
                out.push(Problem::Backwards { index: i + 1 });
            }
        }
        if let Some(&first) = self.markers.first()
            && first != (Marker { kind: 1, position: 0 })
        {
            out.push(Problem::BadFirstMarker(first));
        }
        if self.markers.len() != self.phonemes.len() + 1 {
            out.push(Problem::CountMismatch {
                phonemes: self.phonemes.len(),
                markers: self.markers.len(),
            });
        }
        if self.markers.len() <= FEW_MARKERS {
            out.push(Problem::FewMarkers(self.markers.len()));
        }
        if self.flags != 0 {
            out.push(Problem::Flags(self.flags));
        }
        if self.len != self.last() {
            out.push(Problem::Len {
                stored: self.len,
                last: self.last(),
            });
        }
        if let Some(base) = base_name {
            let until_nul = |f: &[u8; 8]| f.iter().take_while(|&&b| b != 0).copied().collect::<Vec<u8>>();
            if !until_nul(&self.name).eq_ignore_ascii_case(&until_nul(&name_field(base))) {
                out.push(Problem::Name {
                    stored: self.name(),
                    expected: base.to_owned(),
                });
            }
        }
        out
    }

    /// Scales every position so that the last becomes `new_last` (rounded to the nearest byte, so the order holds),
    /// and sets `len` to it.
    pub fn rescale(&mut self, new_last: i32) {
        let old = i64::from(self.last());
        for m in &mut self.markers {
            m.position = if old > 0 {
                let scaled = (2 * i64::from(m.position) * i64::from(new_last) + old) / (2 * old);
                scaled.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
            } else {
                m.position
            };
        }
        if let Some(last) = self.markers.last_mut() {
            last.position = new_last;
        }
        self.len = new_last;
    }
}

/// docs/lip-sync.md with its line breaks and runs of spaces as single spaces, so a quoted phrase matches across a wrap.
#[cfg(test)]
pub(crate) fn lip_sync_doc() -> String {
    include_str!("../docs/lip-sync.md")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marker(kind: i32, position: i32) -> Marker {
        Marker { kind, position }
    }

    #[test]
    fn a_found_sound_is_named_as_its_directory_lists_it() {
        let dir = std::env::temp_dir().join(format!("ipsdoc-lip-listed-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("x.acm"), b"").unwrap();
        // What a case-insensitive file system finds for the name field `X`: the file is `x.acm`.
        let got = (as_listed(dir.join("X.acm")), as_listed(dir.join("x.acm")));
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(got, (dir.join("x.acm"), dir.join("x.acm")));
    }

    #[test]
    fn a_code_the_engine_does_not_know_shows_the_resting_mouth() {
        assert_eq!(head_frame(32), CLOSED);
        assert_eq!(head_frame(PHONEME_COUNT - 1), 8);
        assert_eq!(head_frame(PHONEME_COUNT), 0);
        assert_eq!(head_frame(u8::MAX), 0);
    }

    /// Six markers, five shapes, for a sound of 1000 samples.
    fn six() -> Lip {
        Lip::new(
            "cas0103",
            vec![0, 17, 1, 32, 0],
            vec![
                marker(1, 0),
                marker(1, 200),
                marker(1, 600),
                marker(1, 1000),
                marker(1, 1600),
                marker(1, 2000),
            ],
        )
    }

    fn be(v: i32) -> [u8; 4] {
        v.to_be_bytes()
    }

    #[test]
    fn writes_the_original_layout() {
        let mut want = Vec::new();
        for v in [2, 0x5800, 0, 0, 2000, 5, 0, 6] {
            want.extend_from_slice(&be(v));
        }
        want.extend_from_slice(b"CAS0103\0VOC\0");
        want.extend_from_slice(&[0, 17, 1, 32, 0]);
        for p in [0, 200, 600, 1000, 1600, 2000] {
            want.extend_from_slice(&be(1));
            want.extend_from_slice(&be(p));
        }
        assert_eq!(six().to_bytes(), want);
    }

    #[test]
    fn reads_back_what_it_writes() {
        let lip = six();
        assert_eq!(Lip::parse(&lip.to_bytes()), Ok(lip));
    }

    #[test]
    fn a_name_past_ascii_matches_the_field_written_for_it() {
        let lip = Lip::new("звук_01", vec![0], vec![marker(1, 0), marker(1, 2)]);
        assert!(
            !lip.validate(Some("звук_01"))
                .iter()
                .any(|p| matches!(p, Problem::Name { .. })),
            "{:?}",
            lip.validate(Some("звук_01"))
        );
        assert!(
            lip.validate(Some("звон_01"))
                .iter()
                .any(|p| matches!(p, Problem::Name { .. }))
        );
    }

    #[test]
    fn an_eight_byte_name_has_no_terminator() {
        let lip = Lip::new("abcdefghij", vec![0], vec![marker(1, 0), marker(1, 2)]);
        assert_eq!(&lip.name, b"ABCDEFGH");
        assert_eq!(lip.name(), "ABCDEFGH");
    }

    #[test]
    fn recognises_by_version_and_extension() {
        let bytes = six().to_bytes();
        assert!(looks_like(&bytes));
        assert!(looks_like(&bytes[..HEADER_LEN]), "a truncated file is still recognised");
        assert!(!looks_like(&bytes[..HEADER_LEN - 1]));
        let acm = [0x97, 0x28, 0x03, 0x01, 0, 0, 0, 0, 1, 0, 0x22, 0x56, 0x07, 0];
        assert!(!looks_like(&acm));
        assert!(!looks_like(b"RIFF\0\0\0\0WAVEfmt "));
        let mut little = bytes.clone();
        little[..4].copy_from_slice(&2i32.to_le_bytes());
        assert!(!looks_like(&little), "little-endian files are rejected by the engine");
    }

    #[test]
    fn a_file_shorter_than_its_counts_is_truncated() {
        let bytes = six().to_bytes();
        let have = bytes.len() - 3;
        assert_eq!(
            Lip::parse(&bytes[..have]),
            Err(LipError::Truncated {
                needed: bytes.len() as u64,
                have
            })
        );
    }

    /// docs/lip-sync.md quotes these limits; this keeps its copies equal to them.
    #[test]
    fn the_lip_sync_doc_quotes_these_limits() {
        let doc = lip_sync_doc();
        for quoted in [
            format!("({PHONEME_COUNT} and up)"),
            format!("| under {UNSEEN_MS} ms "),
            format!("| up to {SEEN_MS} ms "),
        ] {
            assert!(doc.contains(&quoted), "docs/lip-sync.md does not say {quoted:?}");
        }
        // In words: "Five markers or fewer".
        assert_eq!(FEW_MARKERS, 5);
    }

    #[test]
    fn a_sound_ends_where_32_bit_positions_still_reach() {
        let longest = (i32::MAX / 2) as usize;
        assert_eq!(end(longest), Ok(i32::MAX - 1));
        assert_eq!(end(longest + 1), Err(TooLong));
        assert_eq!(end(usize::MAX), Err(TooLong));
    }

    #[test]
    fn counts_past_4_gib_are_truncated_on_every_target() {
        // 2^29 markers need 2^32 bytes: a 32-bit size wraps that to 0.
        let mut bytes = six().to_bytes();
        bytes[28..32].copy_from_slice(&be(1 << 29));
        assert_eq!(
            Lip::parse(&bytes),
            Err(LipError::Truncated {
                needed: HEADER_LEN as u64 + 5 + (8 << 29),
                have: bytes.len()
            })
        );
    }

    #[test]
    fn version_1_and_empty_counts_are_errors() {
        let mut v1 = six().to_bytes();
        v1[..4].copy_from_slice(&be(1));
        assert_eq!(Lip::parse(&v1), Err(LipError::Version1));
        let mut empty = six().to_bytes();
        empty[20..24].copy_from_slice(&be(0));
        assert_eq!(
            Lip::parse(&empty),
            Err(LipError::EmptyCounts {
                phonemes: 0,
                markers: 6
            })
        );
        assert_eq!(Lip::parse(b"RIFF"), Err(LipError::NotLip));
    }

    #[test]
    fn a_good_file_has_no_problems() {
        assert_eq!(six().validate(Some("cas0103")), vec![]);
        assert_eq!(six().validate(Some("CAS0103")), vec![]);
    }

    #[test]
    fn finds_each_problem() {
        let mut lip = six();
        lip.phonemes[1] = 42;
        lip.phonemes[3] = 204;
        lip.markers[3].position = 500;
        lip.markers[0] = marker(0, 0);
        lip.flags = 1;
        lip.len = 1999;
        let problems = lip.validate(Some("cas0104"));
        assert_eq!(
            problems,
            vec![
                Problem::BadCodes { count: 2, first: 1 },
                Problem::Backwards { index: 3 },
                Problem::BadFirstMarker(marker(0, 0)),
                Problem::Flags(1),
                Problem::Len {
                    stored: 1999,
                    last: 2000
                },
                Problem::Name {
                    stored: "CAS0103".to_owned(),
                    expected: "cas0104".to_owned()
                },
            ]
        );
        let severities: Vec<Severity> = problems.iter().map(Problem::severity).collect();
        use Severity::{Error, Warning};
        // A name other than the file's makes the game play another sound for the line.
        assert_eq!(severities, vec![Error, Error, Warning, Warning, Warning, Error]);
    }

    #[test]
    fn code_41_is_valid() {
        let mut lip = six();
        lip.phonemes[1] = 41;
        assert_eq!(lip.validate(None), vec![]);
    }

    #[test]
    fn few_markers_and_count_mismatch() {
        let five = Lip::new("x", vec![0, 1, 0, 1], (0..5).map(|i| marker(1, i * 2)).collect());
        assert_eq!(five.validate(None), vec![Problem::FewMarkers(5)]);
        assert_eq!(Problem::FewMarkers(5).severity(), Severity::Warning);
        let mut lip = six();
        lip.phonemes.pop();
        assert_eq!(
            lip.validate(None),
            vec![Problem::CountMismatch {
                phonemes: 4,
                markers: 6
            }]
        );
        assert_eq!(
            Problem::CountMismatch {
                phonemes: 4,
                markers: 6
            }
            .severity(),
            Severity::Error
        );
    }

    #[test]
    fn rescales_proportionally() {
        let mut lip = six();
        lip.rescale(4000);
        let positions: Vec<i32> = lip.markers.iter().map(|m| m.position).collect();
        assert_eq!(positions, vec![0, 400, 1200, 2000, 3200, 4000]);
        assert_eq!(lip.len, 4000);
        lip.rescale(2000);
        assert_eq!(lip, six());
    }

    #[test]
    fn rescaling_rounds_within_two_bytes_and_stays_in_order() {
        let mut lip = six();
        lip.markers[1].position = 201;
        lip.markers[2].position = 202;
        let before = lip.clone();
        lip.rescale(2 * 2000 + 2);
        lip.rescale(2000);
        for (a, b) in lip.markers.iter().zip(&before.markers) {
            assert!((a.position - b.position).abs() <= 2, "{a:?} vs {b:?}");
        }
        assert!(lip.markers.windows(2).all(|w| w[0].position <= w[1].position));
        assert_eq!(lip.last(), 2000);
    }

    /// `samples` mono samples at 1000 Hz: a byte of a lip file is half a millisecond.
    fn sound(samples: usize) -> Audio {
        Audio::from_i16(1000, 1, vec![0; samples])
    }

    #[test]
    fn fits_by_the_last_marker() {
        assert_eq!(fit(2000, &sound(1000)), Fit::Matches);
        // Within 2 bytes on a short sound, within 0.01% on a long one.
        assert_eq!(fit(2002, &sound(1000)), Fit::Matches);
        assert_eq!(fit(2_000_150, &sound(1_000_000)), Fit::Matches);
        assert_eq!(fit(4000, &sound(1000)), Fit::Scaled(2.0));
        assert_eq!(fit(8002, &sound(1000)), Fit::Scaled(4.0));
        assert_eq!(fit(1000, &sound(1000)), Fit::Scaled(0.5));
        assert_eq!(fit(500, &sound(1000)), Fit::Scaled(0.25));
        // Ends 20 ms early; a stereo sound's samples count both channels.
        assert_eq!(fit(1960, &sound(1000)), Fit::Off { ms: -20.0 });
        assert_eq!(
            fit(4080, &Audio::from_i16(1000, 2, vec![0; 2000])),
            Fit::Off { ms: 20.0 }
        );
    }

    #[test]
    fn a_timing_error_matters_once_players_can_see_it() {
        assert_eq!(Fit::Matches.severity(), None);
        assert_eq!(Fit::Scaled(2.0).severity(), Some(Severity::Error));
        assert_eq!(Fit::Off { ms: -49.0 }.severity(), None);
        assert_eq!(Fit::Off { ms: 51.0 }.severity(), Some(Severity::Warning));
        assert_eq!(Fit::Off { ms: -150.0 }.severity(), Some(Severity::Warning));
        assert_eq!(Fit::Off { ms: 151.0 }.severity(), Some(Severity::Error));
    }

    #[test]
    fn problems_read_as_sentences() {
        let cases = [
            (
                Problem::BadCodes { count: 2, first: 1 },
                "2 phoneme codes of 42 or more, the first at 1",
            ),
            (
                Problem::Backwards { index: 3 },
                "marker 3 is before the one preceding it",
            ),
            (
                Problem::BadFirstMarker(marker(0, 0)),
                "the first marker is (0, 0), not (1, 0)",
            ),
            (
                Problem::CountMismatch {
                    phonemes: 4,
                    markers: 6,
                },
                "6 markers for 4 phonemes (should be 5)",
            ),
            (Problem::FewMarkers(5), "5 markers: the engine wants 6 or more"),
            (Problem::Flags(1), "flags 1 (bit 0 loops the line)"),
            (
                Problem::Len {
                    stored: 1999,
                    last: 2000,
                },
                "length field 1999, the last marker is 2000",
            ),
            (
                Problem::Name {
                    stored: "MCS6A".to_owned(),
                    expected: "mcs43alt".to_owned(),
                },
                "names sound MCS6A, the file is mcs43alt",
            ),
        ];
        for (p, want) in cases {
            assert_eq!(p.to_string(), want);
        }
    }
}
