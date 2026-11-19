//! The ACM decoder, on any bytes.
#![no_main]

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    use ipsdoc::acm::{BlockReader, Overflow, decode_with};
    for overflow in [Overflow::Clamp, Overflow::Wrap] {
        let whole = decode_with(data, overflow);
        let mut reader = match BlockReader::new(data, overflow) {
            Ok(reader) => reader,
            Err(error) => {
                assert_eq!(whole.unwrap_err(), error);
                continue;
            }
        };
        let mut out = [0i16; 1024];
        let mut samples = Vec::new();
        let mut reads = 0;
        let error = loop {
            let size = 1 + usize::from(data.get(reads % data.len().max(1)).copied().unwrap_or(0)) * 4;
            reads += 1;
            match reader.read(&mut out[..size.min(1024)]) {
                Ok(0) => break None,
                Ok(n) => samples.extend_from_slice(&out[..n]),
                Err(error) => break Some(error),
            }
        };
        match whole {
            Ok(decoded) => {
                assert_eq!(error, None);
                assert_eq!(samples, decoded.samples);
                assert_eq!(reader.stats(), &decoded.stats);
            }
            Err(expected) => assert_eq!(error, Some(expected)),
        }
    }
});
