# ACM library

`interplay-acm` provides the ACM codec and WAVC container with no dependencies. A program that only needs the codec does
not build the command-line tool's dependencies. It uses safe Rust, accepts bytes, and builds for
`wasm32-unknown-unknown`.

From a checkout, add a path dependency:

```toml
[dependencies]
interplay-acm = { path = "../ipsdoc/interplay-acm" }
```

Or use `git = "https://github.com/BGforgeNet/ipsdoc"` in place of `path`; Cargo selects the package from the workspace.

`acm::decode` and `acm::decode_with` return a whole stream. For playback, `acm::BlockReader` accepts borrowed slices,
owned vectors or shared byte buffers that implement `AsRef<[u8]>`:

```rust
use interplay_acm::acm::{BlockReader, Overflow};

fn play(bytes: &[u8], mut submit: impl FnMut(&[i16])) -> Result<(), interplay_acm::acm::DecodeError> {
    let mut reader = BlockReader::new(bytes, Overflow::Wrap)?;
    let mut out = [0i16; 1024];
    loop {
        let n = reader.read(&mut out)?;
        if n == 0 {
            break;
        }
        submit(&out[..n]);
    }
    reader.rewind();
    Ok(())
}
```

Construction checks the header, block size, block count and sample bound, then allocates bounded scratch buffers.
Reading and rewinding allocate nothing. `header()` reports the stored header; `samples_left()` counts interleaved
samples not yet returned. `stats()` reports fillers and overrun bits of blocks read, and overflows among samples
returned. At the end these are the same statistics as whole decoding.

A read fills the supplied slice, leaving its unused tail unchanged. Damage returns the samples before the bad block
first, then the error on the next nonempty read. The error repeats until `rewind()`, which clears statistics and
transform history. An empty output slice returns zero without advancing.

For WAVC, pass `wavc::acm_of(bytes)?` to the reader: it borrows the payload at the stored offset without a copy. For
owned shared WAVC storage, a caller can implement `AsRef<[u8]>` on a view that holds the storage and returns the slice
from that offset. Header channel and rate fields are returned as stored; playback policy belongs to the caller.

The tool also keeps its existing `ipsdoc::acm` and `ipsdoc::wavc` paths as re-exports of this package.
