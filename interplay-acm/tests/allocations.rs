//! Counts allocations only on the test's thread, after construction.
#![expect(
    unsafe_code,
    reason = "a counting GlobalAlloc must forward raw allocations to System"
)]

use interplay_acm::acm::{self, BlockReader, Overflow};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

thread_local! {
    static COUNT: Cell<Option<usize>> = const { Cell::new(None) };
}

struct Counting;

fn count() {
    COUNT.with(|n| {
        if let Some(value) = n.get() {
            n.set(Some(value + 1));
        }
    });
}

// SAFETY: every allocation and deallocation is forwarded with the original layout and pointer to System.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count();
        // SAFETY: the caller supplies the layout required by GlobalAlloc.
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count();
        // SAFETY: the caller supplies the layout required by GlobalAlloc.
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        count();
        // SAFETY: pointer, layout and size retain the caller's GlobalAlloc contract.
        unsafe { System.realloc(ptr, layout, size) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: pointer and layout retain the caller's GlobalAlloc contract.
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

#[test]
fn read_rewind_and_errors_allocate_nothing() {
    COUNT.with(|n| n.set(Some(0)));
    let control = std::hint::black_box(vec![1u8; 100]);
    let control_count = COUNT.with(|n| n.replace(None).unwrap());
    assert!(control_count > 0);
    drop(control);
    let samples: Vec<i16> = (0..4096).map(|n| (n * 57) as i16).collect();
    let bytes = acm::encode(&samples, 2, 22050).unwrap();
    let mut reader = BlockReader::new(&bytes, Overflow::Clamp).unwrap();
    let mut transformed = acm::Header {
        samples: 8192,
        channels: 2,
        rate: 22050,
        levels: 7,
        rows: 16,
    }
    .to_bytes()
    .to_vec();
    // Four blocks of zero columns, 20 + 5 * 128 bits each.
    transformed.resize(acm::Header::LEN + 330, 0);
    let mut transformed = BlockReader::new(transformed, Overflow::Wrap).unwrap();
    let mut broken = bytes.clone();
    // The first block's filler starts at bit 20 of the body: replace it by undefined filler 1.
    broken[16] = (broken[16] & 0x0f) | 0x10;
    broken[17] &= 0xfe;
    let mut damaged = BlockReader::new(&broken, Overflow::Wrap).unwrap();
    let mut out = [0i16; 17];
    COUNT.with(|n| n.set(Some(0)));
    for _ in 0..2 {
        while reader.read(&mut out).unwrap() != 0 {}
        while transformed.read(&mut out).unwrap() != 0 {}
        reader.rewind();
        transformed.rewind();
        assert!(damaged.read(&mut out).is_err());
        assert!(damaged.read(&mut out).is_err());
        damaged.rewind();
    }
    let allocations = COUNT.with(|n| n.replace(None).unwrap());
    assert_eq!(allocations, 0);
}
