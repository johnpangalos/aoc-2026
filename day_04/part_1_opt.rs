#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_04_part_1"
edition = "2024"
---
#![cfg_attr(target_os = "wasi", no_std, no_main)]

// Natively this uses aoc.rs's std I/O; on wasm it has its own, below, so a
// normal run reads through one 4 KiB page.
#[cfg(not(target_os = "wasi"))]
#[path = "../aoc.rs"]
mod aoc;

// The sum over the lines (as str::lines splits them) of each line's
// shortest period, '?' matching any colour: the smallest w such that, in
// every column i mod w, all the known bytes are the same. The reference
// compares bytes, so any byte other than '?' is a "colour". An empty line
// adds usize::MAX (the reference's starting minimum), wrapping as the
// 64-bit reference does in release builds.
//
// Lines of up to 8 bytes (all of the real input's) take a branch-free path
// on one u64; longer ones the general one of part 2.

const Q: u8 = b'?';
const ONES: u64 = 0x0101_0101_0101_0101;
#[cfg(not(target_arch = "wasm32"))]
const LO: u64 = 0x7f7f_7f7f_7f7f_7f7f;
#[cfg(not(target_arch = "wasm32"))]
const HI: u64 = !LO;

// High bit of each zero byte of t (exactly, unlike the borrow trick).
#[cfg(not(target_arch = "wasm32"))]
#[inline(always)]
fn zero_bytes(t: u64) -> u64 {
    !(((t & LO) + LO) | t) & HI
}

// The shortest period of a line of len 1..=8 bytes, from the 8 bytes at
// its start (those past len are ignored). With y the line XOR '?' ('?' and
// the bytes past the line are then 0), two bytes clash if they differ and
// neither is 0; w is a period if no two bytes a multiple of w apart clash.
// w = len always is (no two bytes are len apart).
//
// On wasm all 28 pairs of byte positions are tested at once (two vectors
// of pairs), then all eight w against the pairs each one rules out.
#[cfg(target_arch = "wasm32")]
#[target_feature(enable = "simd128")]
#[inline]
fn short_period(x: u64, len: usize) -> u64 {
    use core::arch::wasm32::*;
    let y = (x ^ Q as u64 * ONES) & u64::MAX >> (64 - 8 * len);
    let z = u64x2_splat(0);
    let a = u64x2_splat(y);
    // Pair n is (i, k), i < k, by distance then i; pairs 28..31 are (0, 0).
    let i1 = i8x16_shuffle::<0, 1, 2, 3, 4, 5, 6, 0, 1, 2, 3, 4, 5, 0, 1, 2>(a, a);
    let k1 = i8x16_shuffle::<1, 2, 3, 4, 5, 6, 7, 2, 3, 4, 5, 6, 7, 3, 4, 5>(a, a);
    let i2 = i8x16_shuffle::<3, 4, 0, 1, 2, 3, 0, 1, 2, 0, 1, 0, 0, 0, 0, 0>(a, a);
    let k2 = i8x16_shuffle::<6, 7, 4, 5, 6, 7, 5, 6, 7, 6, 7, 7, 0, 0, 0, 0>(a, a);
    let clash = |p: v128, q: v128| u8x16_bitmask(v128_and(u8x16_ne(p, q), u8x16_ne(u8x16_min(p, q), z))) as u32;
    let pairs = u32x4_splat(clash(i1, k1) | clash(i2, k2) << 16);
    // Lane w - 1: the pairs a multiple of w apart, for w in 1..=8.
    let lo = u32x4_eq(v128_and(pairs, u32x4(0xfff_ffff, 0x63c_1f80, 0x603_e000, 0x3c_0000)), z);
    let hi = u32x4_eq(v128_and(pairs, u32x4(0x1c0_0000, 0x600_0000, 0x800_0000, 0)), z);
    (u16x8_bitmask(i16x8_narrow_i32x4(lo, hi)).trailing_zeros() + 1) as u64
}

// Natively: the distances d (bit d) at which bytes clash, then the first w
// none of whose multiples is one (byte w - 1 of MULTIPLES: the multiples
// of w among 1..=7).
#[cfg(not(target_arch = "wasm32"))]
fn short_period(x: u64, len: usize) -> u64 {
    const MULTIPLES: u64 = u64::from_le_bytes([0xfe, 0x54, 0x48, 0x10, 0x20, 0x40, 0x80, 0]);
    let y = (x ^ Q as u64 * ONES) & u64::MAX >> (64 - 8 * len);
    let mut d_set = 0;
    for d in 1..8 {
        let b = y >> (8 * d);
        let clash = !zero_bytes(y ^ b) & !zero_bytes(y) & !zero_bytes(b) & HI;
        d_set |= ((clash != 0) as u64) << d;
    }
    (zero_bytes(d_set * ONES & MULTIPLES).trailing_zeros() / 8 + 1) as u64
}

// ---- Lines over 8 bytes: as in part 2.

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
    const QS: u64 = Q as u64 * ONES;
    // High bit of each byte of v that is not zero.
    let nz = |v: u64| ((v & LO).wrapping_add(LO) | v) & HI;
    let (a, b) = unsafe { (prev.cast::<u64>().read_unaligned(), cur.cast::<u64>().read_unaligned()) };
    let known = nz(b ^ QS);
    let clash = nz(a ^ QS) & known & nz(a ^ b);
    let sel = (known >> 7) * 0xff;
    unsafe { out.cast::<u64>().write_unaligned(a ^ (a ^ b) & sel) };
    clash != 0
}

// Whether s[..n] has period w (0 < w < n), row by row: `ring` holds, per
// column, the last colour seen in it ('?' if none).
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

// The shortest period of s[..n], n > 0.
//
// SAFETY: as for `fits`, with ring[..n.max(B)] writable.
#[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
#[inline(never)]
unsafe fn long_period(s: *const u8, n: usize, ring: *mut u8) -> u64 {
    for w in 1..n {
        // SAFETY: the caller's promise; w < n.
        if unsafe { fits(s, n, w, ring) } {
            return w as u64;
        }
    }
    n as u64
}

// ---- Lines.

// How far past the data the line scan reads.
const SLACK: usize = 64;

// The '\n' among the GROUP bytes at p: bit i * NL_BIT for byte i.
#[cfg(target_arch = "wasm32")]
const GROUP: usize = 64;
#[cfg(target_arch = "wasm32")]
const NL_BIT: u32 = 1;
#[cfg(not(target_arch = "wasm32"))]
const GROUP: usize = 8;
#[cfg(not(target_arch = "wasm32"))]
const NL_BIT: u32 = 8;

// SAFETY: GROUP bytes readable at p.
#[cfg(target_arch = "wasm32")]
#[target_feature(enable = "simd128")]
#[inline]
unsafe fn newlines(p: *const u8) -> u64 {
    use core::arch::wasm32::*;
    let nl = |k: usize| {
        let v = unsafe { v128_load(p.add(16 * k).cast()) };
        u8x16_bitmask(u8x16_eq(v, u8x16_splat(b'\n'))) as u64
    };
    nl(0) | nl(1) << 16 | nl(2) << 32 | nl(3) << 48
}

#[cfg(not(target_arch = "wasm32"))]
unsafe fn newlines(p: *const u8) -> u64 {
    zero_bytes(unsafe { p.cast::<u64>().read_unaligned() } ^ 0x0a0a_0a0a_0a0a_0a0a)
}

// What a line adds to the total. The line is buf[c..end] (a '\r' before a
// '\n' already dropped); ring is scratch for a long line.
//
// SAFETY: buf[c..end + 8] readable; ring[..(end - c).max(B)] writable and
// disjoint from the line.
#[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
#[inline]
unsafe fn line(buf: *const u8, c: usize, end: usize, ring: *mut u8) -> u64 {
    let len = end - c;
    if len.wrapping_sub(1) < 8 {
        short_period(unsafe { buf.add(c).cast::<u64>().read_unaligned() }, len)
    } else if len == 0 {
        u64::MAX
    } else {
        unsafe { long_period(buf.add(c), len, ring) }
    }
}

// Adds every line ending in buf[..n] to total; returns where the line left
// unfinished starts. Every '\n' is found GROUP bytes at a time, a fixed
// stride, so no load waits on the line before.
//
// SAFETY: buf[..n + SLACK] readable; ring as for `line`, for any line
// here, and disjoint from buf[..n + SLACK].
#[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
#[inline]
unsafe fn lines(buf: *const u8, n: usize, ring: *mut u8, total: &mut u64) -> usize {
    let mut c = 0;
    let mut sum = 0u64;
    let mut pos = 0;
    while pos < n {
        // SAFETY: pos < n, so the GROUP bytes at pos are readable.
        let mut m = unsafe { newlines(buf.add(pos)) };
        if n - pos < GROUP {
            m &= (1 << ((n - pos) as u32 * NL_BIT)) - 1;
        }
        while m != 0 {
            let j = pos + (m.trailing_zeros() / NL_BIT) as usize;
            m &= m - 1;
            // SAFETY: c <= j < n.
            let cr = j > c && unsafe { *buf.add(j - 1) } == b'\r';
            sum = sum.wrapping_add(unsafe { line(buf, c, j - cr as usize, ring) });
            c = j + 1;
        }
        pos += GROUP;
    }
    *total = total.wrapping_add(sum);
    c
}

#[cfg(not(target_os = "wasi"))]
fn main() {
    let input = aoc::input();
    // Like the wasm reads: pieces of up to 4000 bytes after the carried
    // part of a line, so lines get split between reads.
    let mut buf = vec![0u8; input.len() + SLACK + 8];
    let mut ring = vec![0u8; input.len() + B];
    let (mut keep, mut total) = (0, 0u64);
    for chunk in input.chunks(4000) {
        buf[keep..keep + chunk.len()].copy_from_slice(chunk);
        let n = keep + chunk.len();
        let c = unsafe { lines(buf.as_ptr(), n, ring.as_mut_ptr(), &mut total) };
        buf.copy_within(c..n, 0);
        keep = n - c;
    }
    if keep > 0 {
        total = total.wrapping_add(unsafe { line(buf.as_ptr(), 0, keep, ring.as_mut_ptr()) });
    }
    aoc::answer(total);
}

#[cfg(target_os = "wasi")]
mod wasi {
    use super::{B, SLACK, line, lines};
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

    // The board caps input at 1 MiB; anything longer traps.
    const CAP: usize = 1 << 20;

    // Bytes per read: with the carried part of a line (normally under 10
    // bytes) and the SLACK the line scan reads past the data, a read stays
    // in State's first 4 KiB page.
    const READ: usize = 4096 - core::mem::offset_of!(State, buf) - 16 - SLACK;

    // All mutable state in one static, page-aligned: the I/O fields, then
    // the read buffer (which only a line longer than a read outgrows), then
    // room for a long line's ring. Fresh memory is zero: no data segment.
    #[repr(C, align(4096))]
    struct State {
        iov: Iovec,
        nio: usize,
        // The answer's digits: u64::MAX has 20, plus the newline.
        out: [u8; 24],
        buf: [u8; 2 * CAP + 2 * SLACK + 4 * B],
    }
    static mut ST: State =
        State { iov: Iovec { buf: core::ptr::null(), len: 0 }, nio: 0, out: [0; 24], buf: [0; 2 * CAP + 2 * SLACK + 4 * B] };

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
        let buf = unsafe { &raw mut ST.buf }.cast::<u8>();
        let (mut keep, mut total, mut read) = (0, 0u64, 0);
        loop {
            // SAFETY: keep <= read <= CAP, so the read (at most READ bytes)
            // fits, with SLACK past it for the line scan.
            let n = syscall(fd_read, 0, unsafe { buf.add(keep) }, READ);
            if n == 0 {
                break;
            }
            read += n;
            if n > READ || read > CAP {
                unreachable();
            }
            let n = keep + n;
            // SAFETY: buf[..n] was just written (the part kept, earlier);
            // the ring starts past the scan's reads and, as a line is at
            // most n bytes, ends within buf: n + SLACK + B + n + B fits.
            let c = unsafe { lines(buf, n, buf.add((n + SLACK + B) & !(B - 1)), &mut total) };
            // The unfinished line moves to the front; it is n - c bytes.
            unsafe { core::ptr::copy(buf.add(c), buf, n - c) };
            keep = n - c;
        }
        if keep > 0 {
            // SAFETY: as above, with n = keep.
            total = total.wrapping_add(unsafe { line(buf, 0, keep, buf.add((keep + SLACK + B) & !(B - 1))) });
        }
        answer(total);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solve(input: &[u8]) -> u64 {
        let mut buf = input.to_vec();
        buf.resize(input.len() + SLACK + 8, 0);
        let mut ring = vec![0; input.len() + B];
        let mut total = 0;
        let c = unsafe { lines(buf.as_ptr(), input.len(), ring.as_mut_ptr(), &mut total) };
        if c < input.len() {
            total += unsafe { line(buf.as_ptr(), c, input.len(), ring.as_mut_ptr()) };
        }
        total
    }

    #[test]
    fn example_1() {
        assert_eq!(solve(include_bytes!("example.txt")), 16);
    }
}
