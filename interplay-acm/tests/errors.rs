//! Error messages remain stable for callers that present diagnostics.

use interplay_acm::acm::{DecodeError, EncodeError, HeaderError};
use interplay_acm::wavc::WavcError;

#[test]
fn error_texts_and_sources() {
    let headers = [
        (
            HeaderError::TooShort { len: 3 },
            "3 bytes, shorter than the 14-byte ACM header",
        ),
        (
            HeaderError::BadMagic { found: [0, 1, 10, 255] },
            "magic [00, 01, 0a, ff], not an ACM stream",
        ),
        (HeaderError::ZeroRows, "zero rows per block"),
    ];
    for (error, text) in headers {
        assert_eq!(error.to_string(), text);
        let outer = DecodeError::from(error);
        assert_eq!(outer.to_string(), "bad header");
        assert_eq!(std::error::Error::source(&outer).unwrap().to_string(), text);
        assert!(std::error::Error::source(&error).is_none());
    }
    let errors = [
        (
            DecodeError::InvalidFiller {
                block: 2,
                bit: 150,
                index: 25,
            },
            "block 2, bit 150: invalid filler index 25",
        ),
        (
            DecodeError::OutsideTable {
                block: 2,
                bit: 150,
                filler: 18,
                index: -3,
                pwr: 1,
            },
            "block 2, bit 150: filler 18 reads table entry -3, outside pwr 1",
        ),
        (
            DecodeError::InvalidCode {
                block: 2,
                bit: 150,
                filler: 19,
                code: 31,
            },
            "block 2, bit 150: filler 19 has undefined code 31",
        ),
        (
            DecodeError::BlockTooLarge { len: 70000 },
            "blocks of 70000 samples; at most 65536 are read",
        ),
        (
            DecodeError::TooManyBlocks { blocks: 3, fit: 2 },
            "the header needs 3 blocks; the input holds at most 2",
        ),
        (
            DecodeError::TooManySamples {
                samples: 1000,
                bits: 10,
            },
            "the header claims 1000 samples; 10 bits of input hold at most 160",
        ),
        (
            DecodeError::Truncated { block: 2, blocks: 3 },
            "stream ends before block 2 of 3",
        ),
    ];
    for (error, text) in errors {
        assert_eq!(error.to_string(), text);
        assert!(std::error::Error::source(&error).is_none());
    }
    let error = EncodeError::TooLong { samples: 123 };
    assert_eq!(error.to_string(), "123 samples, more than an ACM header can count");
    assert!(std::error::Error::source(&error).is_none());
    for (error, text) in [
        (
            WavcError::TooShort { len: 3 },
            "3 bytes, shorter than the 28-byte WAVC header",
        ),
        (
            WavcError::BadMagic { found: [0; 8] },
            "magic [0, 0, 0, 0, 0, 0, 0, 0], not WAVC V1.0",
        ),
        (
            WavcError::AcmOutside { offset: 30, len: 28 },
            "ACM offset 30 is outside the 28-byte file",
        ),
    ] {
        assert_eq!(error.to_string(), text);
        assert!(std::error::Error::source(&error).is_none());
    }
    fn send_sync<T: Send + Sync + std::error::Error + 'static>() {}
    send_sync::<HeaderError>();
    send_sync::<DecodeError>();
    send_sync::<EncodeError>();
    send_sync::<WavcError>();
}
