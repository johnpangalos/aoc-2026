#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_04_part_2"
edition = "2024"
---
#![cfg_attr(target_os = "wasi", no_std, no_main)]

// Natively this uses aoc.rs's std I/O; on wasm it has its own, below, so the
// input is read straight into the buffer the solve works on.
#[cfg(not(target_os = "wasi"))]
#[path = "../aoc.rs"]
mod aoc;

// The shortest period of the barcode, '?' matching any colour: the smallest
// w such that, in every column i mod w, all the known bytes are the same.
// The reference compares bytes, so any byte other than '?' is a "colour".
//
// w is tested row by row (rows of w bytes): `ring` holds, per column, the
// last colour seen in it so far ('?' if none), and each row must agree with
// it wherever both have a colour. Row 1 is compared with row 0 in place, so
// a wrong w usually fails in its first block. On wasm a cheaper filter
// (in `period`) rules out almost every wrong w before that.

const Q: u8 = b'?';

// Bytes per block: one v128 on wasm, one u64 natively.
#[cfg(target_arch = "wasm32")]
const B: usize = 16;
#[cfg(not(target_arch = "wasm32"))]
const B: usize = 8;

// Compares the B bytes at `cur` (a row) with those at `prev` (what the ring
// holds for those columns), writes the merged colours to `out` and returns
// whether any column holds two different colours. out may equal prev.
//
// SAFETY: B bytes must be readable at prev and cur and writable at out.
#[cfg(target_arch = "wasm32")]
#[target_feature(enable = "simd128")]
#[inline]
unsafe fn block(prev: *const u8, cur: *const u8, out: *mut u8) -> bool {
    use core::arch::wasm32::*;
    let (a, b) = unsafe { (v128_load(prev.cast()), v128_load(cur.cast())) };
    let q = u8x16_splat(Q);
    let known = u8x16_ne(b, q);
    let clash = v128_and(v128_and(u8x16_ne(a, q), known), u8x16_ne(a, b));
    unsafe { v128_store(out.cast(), v128_bitselect(b, a, known)) };
    v128_any_true(clash)
}

#[cfg(not(target_arch = "wasm32"))]
unsafe fn block(prev: *const u8, cur: *const u8, out: *mut u8) -> bool {
    const LO: u64 = 0x7f7f_7f7f_7f7f_7f7f;
    const HI: u64 = !LO;
    const QS: u64 = Q as u64 * 0x0101_0101_0101_0101;
    // High bit of each byte of v that is not zero.
    let nz = |v: u64| ((v & LO).wrapping_add(LO) | v) & HI;
    let (a, b) = unsafe { (prev.cast::<u64>().read_unaligned(), cur.cast::<u64>().read_unaligned()) };
    let known = nz(b ^ QS);
    let clash = nz(a ^ QS) & known & nz(a ^ b);
    let sel = (known >> 7) * 0xff;
    unsafe { out.cast::<u64>().write_unaligned(a ^ (a ^ b) & sel) };
    clash != 0
}

// Whether s[..n] has period w (0 < w < n). ring is scratch for w columns.
//
// SAFETY: s[..n] readable, ring[..w.max(B)] writable, the two disjoint.
#[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
#[inline]
unsafe fn fits(s: *const u8, n: usize, w: usize, ring: *mut u8) -> bool {
    // Row 0 is its own ring; after row 1, ring[..w] holds every column.
    let mut prev = s;
    let mut row = w;
    while row < n {
        let m = (n - row).min(w);
        // SAFETY: row + m <= n, and m <= w columns of prev/ring.
        unsafe {
            let cur = s.add(row);
            if m >= B {
                // Whole blocks, then one more ending at m (overlapping the
                // previous one: merging a column twice changes nothing).
                let mut j = 0;
                // Four at a time, one branch for the four.
                while j + 4 * B < m {
                    let bad = block(prev.add(j), cur.add(j), ring.add(j))
                        | block(prev.add(j + B), cur.add(j + B), ring.add(j + B))
                        | block(prev.add(j + 2 * B), cur.add(j + 2 * B), ring.add(j + 2 * B))
                        | block(prev.add(j + 3 * B), cur.add(j + 3 * B), ring.add(j + 3 * B));
                    if bad {
                        return false;
                    }
                    j += 4 * B;
                }
                while j + B < m {
                    if block(prev.add(j), cur.add(j), ring.add(j)) {
                        return false;
                    }
                    j += B;
                }
                if block(prev.add(m - B), cur.add(m - B), ring.add(m - B)) {
                    return false;
                }
            } else {
                for j in 0..m {
                    let (a, b) = (*prev.add(j), *cur.add(j));
                    if a != b && a != Q && b != Q {
                        return false;
                    }
                    *ring.add(j) = if b != Q { b } else { a };
                }
            }
        }
        prev = ring;
        row += w;
    }
    true
}

// The reference's answer for s[..n]: its shortest period, or usize::MAX
// (as a u64: the reference is built for 64 bits) for an empty barcode.
//
// SAFETY: as for `fits`, with ring[..n.max(B)] writable.
#[cfg(not(target_arch = "wasm32"))]
unsafe fn period(s: *const u8, n: usize, ring: *mut u8) -> u64 {
    if n == 0 {
        return u64::MAX;
    }
    for w in 1..n {
        // SAFETY: the caller's promise; w < n.
        if unsafe { fits(s, n, w, ring) } {
            return w as u64;
        }
    }
    n as u64
}

// Scratch for `period` on wasm: the first 16 colours of the barcode, each
// in all 16 lanes, and where they are.
#[cfg(target_arch = "wasm32")]
#[repr(C, align(16))]
struct Keys {
    colour: [[u8; 16]; 16],
    at: [usize; 16],
}

// As above, on wasm. Almost every w fails, so w are first filtered sixteen
// at a time: w fails if, for one of the first 16 colours (at p), the byte
// at p + w is another colour. For each colour that is one compare against
// the 16 bytes at p + w.., one lane per w. A wrong w passes with odds of
// about 0.72^16 (in a barcode like the real one), and those that pass get
// the full test.
//
// SAFETY: as for `fits`, with ring[..n.max(B)] writable; keys not aliased.
#[cfg(target_arch = "wasm32")]
#[target_feature(enable = "simd128")]
unsafe fn period(s: *const u8, n: usize, ring: *mut u8, keys: *mut Keys) -> u64 {
    use core::arch::wasm32::*;
    if n == 0 {
        return u64::MAX;
    }
    // SAFETY: keys is the caller's; s[..n] readable.
    let keys = unsafe { &mut *keys };
    let mut k = 0;
    let mut i = 0;
    while k < 16 && i < n {
        let b = unsafe { *s.add(i) };
        if b != Q {
            keys.colour[k] = [b; 16];
            keys.at[k] = i;
            k += 1;
        }
        i += 1;
    }
    if k == 0 {
        // No colour at all: anything fits.
        return 1;
    }
    // Fewer than 16 colours: repeat the last (the filter only gets weaker).
    for j in k..16 {
        keys.colour[j] = keys.colour[k - 1];
        keys.at[j] = keys.at[k - 1];
    }
    let last = keys.at[15];
    let q = u8x16_splat(Q);
    let mut w = 1;
    // Every lane in range: p + w + 15 < n for every p <= last.
    while w + 16 + last <= n {
        let mut clash = u8x16_splat(0);
        for j in 0..16 {
            // SAFETY: at[j] + w + 16 <= n; colour[j] is 16 bytes.
            let (v, c) = unsafe {
                (v128_load(s.add(keys.at[j] + w).cast()), v128_load(keys.colour[j].as_ptr().cast()))
            };
            clash = v128_or(clash, v128_and(u8x16_ne(v, c), u8x16_ne(v, q)));
        }
        let mut pass = u8x16_bitmask(u8x16_eq(clash, u8x16_splat(0)));
        while pass != 0 {
            let t = w + pass.trailing_zeros() as usize;
            pass &= pass - 1;
            // SAFETY: t < w + 16 <= n.
            if unsafe { fits(s, n, t, ring) } {
                return t as u64;
            }
        }
        w += 16;
    }
    while w < n {
        // SAFETY: the caller's promise; w < n.
        if unsafe { fits(s, n, w, ring) } {
            return w as u64;
        }
        w += 1;
    }
    n as u64
}

// Bits for the 64 bytes at p equal to c.
//
// SAFETY: 64 bytes readable at p.
#[cfg(target_arch = "wasm32")]
#[target_feature(enable = "simd128")]
#[inline]
unsafe fn eqb(p: *const u8, c: u8) -> u64 {
    use core::arch::wasm32::*;
    let m = |k: usize| {
        let v = unsafe { v128_load(p.add(16 * k).cast()) };
        u8x16_bitmask(u8x16_eq(v, u8x16_splat(c))) as u64
    };
    m(0) | m(1) << 16 | m(2) << 32 | m(3) << 48
}

#[cfg(not(target_arch = "wasm32"))]
unsafe fn eqb(p: *const u8, c: u8) -> u64 {
    (0..64).fold(0, |m, i| m | ((unsafe { *p.add(i) } == c) as u64) << i)
}

// For each 8-bit mask k, the positions of k's set bits in order, one per
// byte (the bytes past them are 0): the shuffle that packs the bytes k
// keeps. Built at run time (a data segment would cost more to map).
type Table = [u64; 256];

fn fill(t: &mut Table) {
    t[0] = 0;
    for b in 0..8 {
        // The masks with top bit b: those below, with b appended.
        for m in 0..1 << b {
            t[m | 1 << b] = t[m] | (b as u64) << (8 * (m as u64).count_ones());
        }
    }
}

// Writes the bytes p[i], i < 16, with bit i of k set, in order, to d (16
// bytes written, those past the packed ones junk).
//
// SAFETY: p[..16] readable, d[..16] writable.
#[cfg(target_arch = "wasm32")]
#[target_feature(enable = "simd128")]
#[inline]
unsafe fn pack16(p: *const u8, k: u64, t: &Table, d: *mut u8) {
    use core::arch::wasm32::*;
    let lo = k & 0xff;
    // The high 8 bytes' positions, 8 on.
    let idx = u64x2(t[lo as usize], t[(k >> 8) as usize] + 0x0808_0808_0808_0808);
    let o = i8x16_swizzle(unsafe { v128_load(p.cast()) }, idx);
    unsafe {
        v128_store64_lane::<0>(o, d.cast());
        v128_store64_lane::<1>(o, d.add(lo.count_ones() as usize).cast());
    }
}

#[cfg(not(target_arch = "wasm32"))]
unsafe fn pack16(p: *const u8, k: u64, t: &Table, d: *mut u8) {
    let mut d = d;
    for (h, k) in [k & 0xff, k >> 8].into_iter().enumerate() {
        let x = unsafe { p.add(8 * h).cast::<u64>().read_unaligned() }.to_le_bytes();
        let idx = t[k as usize].to_le_bytes();
        unsafe {
            d.cast::<u64>().write_unaligned(u64::from_le_bytes(idx.map(|i| x[i as usize])));
            d = d.add(k.count_ones() as usize);
        }
    }
}

// How far the barcode trails the input it is stripped from: each store is
// 8 bytes, and must not reach input not yet read.
const LAG: usize = 8;

// Joins the lines as str::lines does, in place: the input at
// buf[LAG..LAG + n] becomes the barcode at buf[..len], len returned (every
// '\n' dropped, and a '\r' right before one). No per-line work: each 16
// input bytes are packed with one shuffle built from t, branch-free.
//
// SAFETY: buf[..LAG + n + 65] readable and writable, and buf[LAG + n] not
// '\n'.
#[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
#[inline]
unsafe fn strip(buf: *mut u8, n: usize, t: &Table) -> usize {
    let src = unsafe { buf.add(LAG) };
    let mut d = 0;
    let mut pos = 0;
    while pos < n {
        // SAFETY: pos < n, so src[pos..pos + 65] is readable.
        let p = unsafe { src.add(pos) };
        let (lf, cr) = unsafe { (eqb(p, b'\n'), eqb(p, b'\r')) };
        let next = (unsafe { *p.add(64) } == b'\n') as u64;
        let mut keep = !(lf | cr & (lf >> 1 | next << 63));
        if n - pos < 64 {
            keep &= (1 << (n - pos)) - 1;
        }
        for u in 0..4 {
            let k = keep >> (16 * u) & 0xffff;
            // SAFETY: d <= pos + 16u (bytes kept so far), so the stores end
            // at or before src[pos + 16u + 8], within these 16 bytes.
            unsafe { pack16(p.add(16 * u), k, t, buf.add(d)) };
            d += k.count_ones() as usize;
        }
        pos += 64;
    }
    d
}

#[cfg(not(target_os = "wasi"))]
fn main() {
    let input = aoc::input();
    let mut t = [0; 256];
    fill(&mut t);
    let mut buf = vec![0u8; LAG + 2 * input.len() + 65 + B];
    buf[LAG..LAG + input.len()].copy_from_slice(input);
    let n = unsafe { strip(buf.as_mut_ptr(), input.len(), &t) };
    let (s, ring) = buf.split_at_mut(n);
    aoc::answer(unsafe { period(s.as_ptr(), n, ring.as_mut_ptr()) });
}

#[cfg(target_os = "wasi")]
mod wasi {
    use super::{B, Keys, LAG, Table, fill, period, strip};
    use core::arch::wasm32::*;

    #[repr(C)]
    struct Iovec {
        buf: *const u8,
        len: usize,
    }

    #[link(wasm_import_module = "wasi_snapshot_preview1")]
    unsafe extern "C" {
        fn fd_read(fd: u32, iovs: *const Iovec, iovs_len: usize, nread: *mut usize) -> u16;
        fn fd_write(fd: u32, iovs: *const Iovec, iovs_len: usize, nwritten: *mut usize) -> u16;
    }

    unsafe extern "C" {
        // Set by wasm-ld: the end of the statics (and the stack below them).
        static __heap_base: u8;
    }

    // The board caps input at 1 MiB; anything longer traps.
    const CAP: usize = 1 << 20;
    const PAGE: usize = 65536;

    // All mutable state in one static, page-aligned; the input goes right
    // after it, past the statics, in memory grown as it fills. Fresh memory
    // is zero: no data segment.
    #[repr(C, align(4096))]
    struct State {
        iov: Iovec,
        nio: usize,
        // The answer's digits: u64::MAX has 20, plus the newline.
        out: [u8; 24],
        keys: Keys,
        table: Table,
    }
    static mut ST: State = State {
        iov: Iovec { buf: core::ptr::null(), len: 0 },
        nio: 0,
        out: [0; 24],
        keys: Keys { colour: [[0; 16]; 16], at: [0; 16] },
        table: [0; 256],
    };

    // One fd_read/fd_write of `len` bytes at `buf` on `fd`; returns how many
    // bytes it moved. Any error traps.
    #[inline(always)]
    fn syscall(
        f: unsafe extern "C" fn(u32, *const Iovec, usize, *mut usize) -> u16,
        fd: u32,
        buf: *const u8,
        len: usize,
    ) -> usize {
        // SAFETY: iov and nio are only used here, single-threaded, through
        // raw pointers; WASI writes nio on success, and an error traps.
        unsafe {
            let iov = &raw mut ST.iov;
            let nio = &raw mut ST.nio;
            iov.write(Iovec { buf, len });
            if f(fd, iov, 1, nio) != 0 {
                unreachable();
            }
            *nio
        }
    }

    // Grows memory until its first `end` bytes exist.
    #[inline]
    fn reach(end: usize) {
        let have = memory_size(0) * PAGE;
        if end > have && memory_grow(0, (end - have).div_ceil(PAGE)) == usize::MAX {
            unreachable();
        }
    }

    fn answer(mut n: u64) {
        // SAFETY: out is only used here, through raw pointers, i in 0..=20.
        let out = unsafe { &raw mut ST.out }.cast::<u8>();
        let mut i = 20;
        unsafe {
            out.add(20).write(b'\n');
            loop {
                i -= 1;
                out.add(i).write(b'0' + (n % 10) as u8);
                n /= 10;
                if n == 0 {
                    break;
                }
            }
        }
        let mut p = unsafe { out.add(i) }.cast_const();
        let mut left = 21 - i;
        while left != 0 {
            let n = syscall(fd_write, 1, p, left);
            if n == 0 || n > left {
                unreachable();
            }
            // SAFETY: n <= left.
            p = unsafe { p.add(n) };
            left -= n;
        }
    }

    #[panic_handler]
    fn panic(_: &core::panic::PanicInfo) -> ! {
        unreachable()
    }

    #[unsafe(no_mangle)]
    #[target_feature(enable = "simd128")]
    extern "C" fn _start() {
        // Nothing lives from __heap_base on: the pointer is made from the
        // plain address (exposed provenance), as for any memory Rust didn't
        // allocate. buf[LAG - 1] is fresh memory, zero: not '\r'.
        let base = (&raw const __heap_base).expose_provenance();
        let buf: *mut u8 = core::ptr::with_exposed_provenance_mut(base);
        let mut n = 0;
        loop {
            // The input so far, then room for at least one more byte and the
            // 65 the strip reads past it.
            if n > CAP {
                unreachable();
            }
            reach(base + LAG + n + 1 + 65);
            let room = memory_size(0) * PAGE - (base + LAG + n + 65);
            // SAFETY: buf[LAG + n..][..room] is inside memory, past the
            // statics.
            let got = syscall(fd_read, 0, unsafe { buf.add(LAG + n) }, room.min(CAP + 1 - n));
            if got == 0 {
                break;
            }
            n += got;
        }
        // SAFETY: table is only used here.
        let t = unsafe { &mut *&raw mut ST.table };
        fill(t);
        // SAFETY: buf[..LAG + n + 65] exists (reach above), fresh past the
        // input: zero, no '\n'.
        let len = unsafe { strip(buf, n, t) };
        // The ring after the barcode, in what the strip freed if it fits.
        let ring = (len + B) & !(B - 1);
        reach(base + ring + len + B);
        // SAFETY: buf[..len] is the barcode; buf[ring..ring + len + B]
        // exists and is disjoint from it; keys is only used by period.
        answer(unsafe { period(buf, len, buf.add(ring), &raw mut ST.keys) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solve(input: &[u8]) -> u64 {
        let mut t = [0; 256];
        fill(&mut t);
        let mut buf = vec![0u8; LAG + 2 * input.len() + 65 + B];
        buf[LAG..LAG + input.len()].copy_from_slice(input);
        let n = unsafe { strip(buf.as_mut_ptr(), input.len(), &t) };
        let (s, ring) = buf.split_at_mut(n);
        unsafe { period(s.as_ptr(), n, ring.as_mut_ptr()) }
    }

    #[test]
    fn example_2() {
        assert_eq!(solve(include_bytes!("example-2.txt")), 16);
    }
}
