#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_01_part_2"
edition = "2024"
---
#![cfg_attr(target_os = "wasi", no_std, no_main)]

// Natively this uses aoc.rs's std I/O; on wasm it has its own, below, so the
// counts can share a 4 KiB page with the I/O state.
#[cfg(not(target_os = "wasi"))]
#[path = "../aoc.rs"]
mod aoc;

// Line parser state carried across reads: the number so far and whether the
// current line has digits. At a line start (no digits) n is 0.
struct Parse {
    n: usize,
    digits: bool,
}

impl Parse {
    // Counts every number completed in `rest` with `inc`, taking whole runs
    // of "ddd\n" lines with `fast` (which returns how many bytes it took).
    // Lines may be split anywhere between chunks.
    #[inline(always)]
    fn feed(&mut self, mut rest: &[u8], fast: &mut impl FnMut(&[u8]) -> usize, inc: &mut impl FnMut(usize)) {
        loop {
            // Fast path, at a line start: lines of exactly three digits and '\n'.
            if !self.digits {
                rest = &rest[fast(rest)..];
                // On wasm `fast` takes blocks of 128 and 16 bytes; the lines
                // left before a chunk's end (three at most, if they are all
                // "ddd\n") go through the byte loop below.
                #[cfg(not(target_os = "wasi"))]
                while let [a @ b'0'..=b'9', b @ b'0'..=b'9', c @ b'0'..=b'9', b'\n', tail @ ..] = rest {
                    inc((*a - b'0') as usize * 100 + (*b - b'0') as usize * 10 + (*c - b'0') as usize);
                    rest = tail;
                }
            }
            // Anything else, one byte at a time up to the end of the line:
            // other widths, CRLF, a line split by the chunk's end.
            loop {
                let [b, tail @ ..] = rest else { return };
                rest = tail;
                match *b {
                    b'0'..=b'9' => {
                        self.n = self.n * 10 + (b - b'0') as usize;
                        self.digits = true;
                    }
                    // '\n', or the '\r' of a CRLF ending (its '\n' then sees no digits)
                    b'\n' | b'\r' => {
                        if self.digits {
                            inc(self.n);
                        }
                        self.n = 0;
                        self.digits = false;
                        if *b == b'\n' {
                            break;
                        }
                    }
                    _ => panic!("not a digit: {b}"),
                }
            }
        }
    }

    // The last line, if it has no final '\n'.
    fn finish(self, inc: &mut impl FnMut(usize)) {
        if self.digits {
            inc(self.n);
        }
    }
}

// Product of the numbers in the three lowest keys (count << 10 | number, so
// one compare ranks by count, ties going to the smaller number); numbers that
// never appear get key u32::MAX and are left out.
fn bottom3_product(count: impl Fn(usize) -> u32) -> u64 {
    let (mut t0, mut t1, mut t2) = (u32::MAX, u32::MAX, u32::MAX);
    for n in 0..1000 {
        let c = count(n);
        let x = if c == 0 { u32::MAX } else { c << 10 | n as u32 };
        let y = t0.max(x);
        t0 = t0.min(x);
        let z = t1.max(y);
        t1 = t1.min(y);
        t2 = t2.min(z);
    }
    product(t0, t1, t2)
}

// The product of the numbers in the bottom three keys that were seen. Shared
// by both bottom-3 versions; three scalars, not an array, so nothing goes through
// the shadow stack (a fresh memory page).
#[inline(never)]
fn product(a: u32, b: u32, c: u32) -> u64 {
    let f = |key: u32| if key != u32::MAX { (key & 1023) as u64 } else { 1 };
    f(a) * f(b) * f(c)
}

// Product of the three least frequent numbers (one 3-digit number per line).
#[cfg(not(target_os = "wasi"))]
fn main() {
    let mut counts = [0u32; 1000];
    let mut p = Parse { n: 0, digits: false };
    let mut inc = |n: usize| counts[n] += 1;
    p.feed(aoc::input(), &mut |_| 0, &mut inc);
    p.finish(&mut inc);
    aoc::answer(bottom3_product(|n| counts[n]));
}

#[cfg(target_os = "wasi")]
mod wasi {
    use super::{Parse, bottom3_product};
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

    // Bytes per read: the rest of State's first 4 KiB page, a whole number
    // of 128-byte blocks.
    const BUF: usize = 4096 - 24 - 1000;
    const _: () = assert!(BUF % 128 == 0);

    // All mutable state in one static whose first 4 KiB page is all a normal
    // run touches (see claude/d1-D02: a fresh page costs more than an extra
    // fd_read on x86 Wasmtime). Each fd_read costs too (0.3-0.5 us), so the
    // counts are bytes: that leaves 3 KiB of the page for the read buffer,
    // and an 8 KB input takes 3 reads and the EOF read (u16 counts left
    // 2 KiB: 4 reads). ST is the only static, right after the 16 KiB stack,
    // so it starts on a page boundary.
    #[repr(C, align(4096))]
    struct State {
        // The counts mod 256, and 4 spare bytes for `bump`. (First, so they
        // start at a multiple of 4096: Cranelift's AArch64 code adds that
        // address in one instruction.)
        counts: [u8; 1004],
        // What the 1000 counts add up to: the lines counted, less 256 per
        // wrap.
        sum: u32,
        // Set once a count has wrapped (see `inc`).
        wrapped: u32,
        iov: Iovec,
        nio: usize,
        // The read buffer; the answer's digits go here too, once it's done.
        buf: [u8; BUF],
        // 256 for each time a count wrapped, on the next page: touched only
        // by an input with some number on 256 lines or more.
        hi: [u32; 1000],
    }
    const _: () = assert!(core::mem::offset_of!(State, hi) == 4096);
    static mut ST: State = State {
        counts: [0; 1004],
        sum: 0,
        wrapped: 0,
        iov: Iovec { buf: core::ptr::null(), len: 0 },
        nio: 0,
        buf: [0; BUF],
        hi: [0; 1000],
    };

    // One fd_read/fd_write of `len` bytes at `buf` on `fd`; returns how many
    // bytes it moved. Any error traps.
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
        // The read buffer is free by now: u64::MAX has 20 digits, plus the
        // newline.
        // SAFETY: nothing else refers to buf any more; i stays in 0..=20.
        let out = unsafe { &raw mut ST.buf }.cast::<u8>();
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

    // Counts one line with number k, noting a wrap of its byte in `hi`.
    fn inc(k: usize) {
        assert!(k < 1000);
        // SAFETY: k < 1000; counts, hi and wrapped are only reached through
        // raw pointers, single-threaded, one access at a time.
        unsafe {
            let c = (&raw mut ST.counts).cast::<u8>().add(k);
            let v = (*c).wrapping_add(1);
            *c = v;
            ST.sum += 1;
            if v == 0 {
                ST.sum -= 256;
                *(&raw mut ST.hi).cast::<u32>().add(k) += 256;
                ST.wrapped = 1;
            }
        }
    }

    // Counts whole "ddd\n" lines from the start of `input`: 128-byte blocks
    // of 32, then 16-byte blocks of four. Returns where it stopped: the first
    // block that isn't all such lines, or fewer than 16 bytes from the end.
    #[target_feature(enable = "simd128")]
    fn count(input: &[u8], counts: *mut u8) -> usize {
        // XOR maps a digit to 0..=9 (and nothing else there) and '\n' to 0
        // (and nothing else there), so a block is good when no byte is above
        // its `max`.
        let key = u8x16(48, 48, 48, 10, 48, 48, 48, 10, 48, 48, 48, 10, 48, 48, 48, 10);
        let max = u8x16(9, 9, 9, 0, 9, 9, 9, 0, 9, 9, 9, 0, 9, 9, 9, 0);
        // The 128-byte block at input[$i..]: counts its 32 lines, or is
        // false (and counts nothing) if they aren't 32 "ddd\n" lines.
        macro_rules! block {
            ($i:expr) => {{
                // SAFETY: the caller checked $i + 128 <= input.len();
                // v128_load has no alignment need.
                let load = |k: usize| unsafe { v128_load(input.as_ptr().add($i + 16 * k).cast()) };
                let e0 = v128_xor(load(0), key);
                let e1 = v128_xor(load(1), key);
                let e2 = v128_xor(load(2), key);
                let e3 = v128_xor(load(3), key);
                let e4 = v128_xor(load(4), key);
                let e5 = v128_xor(load(5), key);
                let e6 = v128_xor(load(6), key);
                let e7 = v128_xor(load(7), key);
                let m = u8x16_max(
                    u8x16_max(u8x16_max(e0, e1), u8x16_max(e2, e3)),
                    u8x16_max(u8x16_max(e4, e5), u8x16_max(e6, e7)),
                );
                let good = !v128_any_true(u8x16_sub_sat(m, max));
                if good {
                    // SAFETY: each address is counts plus a 3-digit number,
                    // in bounds of the 1000 counts, which only this function
                    // uses meanwhile.
                    unsafe {
                        bump(counts, numbers(e0));
                        bump(counts, numbers(e1));
                        bump(counts, numbers(e2));
                        bump(counts, numbers(e3));
                        bump(counts, numbers(e4));
                        bump(counts, numbers(e5));
                        bump(counts, numbers(e6));
                        bump(counts, numbers(e7));
                    }
                }
                good
            }};
        }
        // Two blocks per round: each round of a Cranelift loop costs x86
        // instructions of its own (an epoch check, and a store and a reload
        // of each of the three constants), 15 to 19 here.
        let mut i = 0;
        while i + 128 <= input.len() {
            if !block!(i) {
                break;
            }
            i += 128;
            if i + 128 > input.len() || !block!(i) {
                break;
            }
            i += 128;
        }
        // The rest, four lines at a time: the byte loop in `feed`, at some
        // 140 x86 instructions a line, is left with at most three lines of
        // a chunk that is all "ddd\n".
        while i + 16 <= input.len() {
            // SAFETY: i + 16 <= input.len().
            let e = v128_xor(unsafe { v128_load(input.as_ptr().add(i).cast()) }, key);
            if v128_any_true(u8x16_sub_sat(e, max)) {
                break;
            }
            // SAFETY: as in `block`.
            unsafe { bump(counts, numbers(e)) };
            i += 16;
        }
        if i != 0 {
            // The increments above let a count wrap past 255, and carry into
            // the counts after it (see `bump`). Each wrap leaves the counts
            // adding up to at least 255 less than they should, so one sum
            // per call finds out, and the lines are then counted again.
            let sum = byte_sum(counts);
            // SAFETY: ST.sum is only used here and in inc, one at a time.
            unsafe {
                if sum == ST.sum + (i / 4) as u32 {
                    ST.sum = sum;
                } else {
                    recount(&input[..i]);
                }
            }
        }
        i
    }

    // The 1000 counts added up.
    #[inline(always)]
    fn byte_sum(c: *const u8) -> u32 {
        // SAFETY (all loads): within the 1000 counts.
        let pairs = |i: usize| u16x8_extadd_pairwise_u8x16(unsafe { v128_load(c.add(i).cast()) });
        // u16 lanes: each takes at most 32 sums of two bytes, 16320. Four
        // vectors per iteration: a Cranelift loop pays for every round (an
        // epoch check, and every live vector spilled and reloaded).
        let mut a = u16x8_splat(0);
        let mut b = u16x8_splat(0);
        let mut i = 0;
        while i < 960 {
            a = u16x8_add(a, u16x8_add(pairs(i), pairs(i + 16)));
            b = u16x8_add(b, u16x8_add(pairs(i + 32), pairs(i + 48)));
            i += 64;
        }
        a = u16x8_add(a, pairs(960));
        b = u16x8_add(b, pairs(976));
        a = u16x8_add(a, u16x8_extadd_pairwise_u8x16(unsafe { v128_load64_zero(c.add(992).cast()) }));
        let one = i16x8_splat(1);
        let s = u32x4_add(i32x4_dot_i16x8(a, one), i32x4_dot_i16x8(b, one));
        let s = u32x4_add(s, i64x2_shuffle::<1, 0>(s, s));
        u32x4_extract_lane::<0>(s) + u32x4_extract_lane::<1>(s)
    }

    // After `count` wrapped a count on these "ddd\n" lines: takes them all
    // back, last line first (each step undoes one `bump` exactly, carries
    // included; ST.sum was left alone), and counts them again one by one,
    // noting each wrap.
    #[cold]
    #[inline(never)]
    fn recount(lines: &[u8]) {
        let number = |l: &[u8]| (l[0] - b'0') as usize * 100 + (l[1] - b'0') as usize * 10 + (l[2] - b'0') as usize;
        for l in lines.chunks_exact(4).rev() {
            let k = number(l);
            assert!(k < 1000);
            // SAFETY: k < 1000, so the four bytes are in the counts and
            // their spare bytes; see `inc`.
            unsafe {
                let c = (&raw mut ST.counts).cast::<u8>().add(k).cast::<u32>();
                c.write_unaligned(c.read_unaligned().wrapping_sub(1));
            }
        }
        for l in lines.chunks_exact(4) {
            inc(number(l));
        }
    }

    // The numbers 100a + 10b + c of four checked lines (digits a, b, c and
    // a 0 for the '\n'), each in the high half of its u32 lane. As u16 lanes
    // a line is x = a + 256b, then c. 2561x wraps to a + 256(10a + b), as
    // 256 * 2560b is a multiple of 65536; the c lane becomes 256c. The dot
    // product with the same (2561, 256) is 65536(100a + 10b + c) plus
    // 5121a + 256b, which stays below 65536. (On x86 that is one pmullw and
    // one pmaddwd, and one constant to keep in a register.)
    #[inline(always)]
    fn numbers(e: v128) -> v128 {
        let m = i16x8(2561, 256, 2561, 256, 2561, 256, 2561, 256);
        i32x4_dot_i16x8(i16x8_mul(e, m), m)
    }

    // Adds one to the count of each of four numbers (from `numbers`), as a
    // 32-bit add on the four bytes from the count on: Cranelift's x86 code
    // does that in one `add [mem], 1`, where a byte takes a load, an add and
    // a store. Until a count passes 255 it is the same thing; then the carry
    // goes into the next count (or the spare bytes), and `count` finds out.
    // SAFETY: the caller passes numbers below 1000, and nothing else is
    // using the counts.
    #[inline(always)]
    unsafe fn bump(c: *mut u8, a: v128) {
        macro_rules! lane {
            ($n:literal) => {
                // SAFETY: bytes k..k + 4, k < 1000, of the 1004.
                unsafe {
                    let p = c.add(u16x8_extract_lane::<$n>(a) as usize).cast::<u32>();
                    p.write_unaligned(p.read_unaligned().wrapping_add(1));
                }
            };
        }
        lane!(1);
        lane!(3);
        lane!(5);
        lane!(7);
    }

    // Keeps each lane's three highest bytes in $t0 >= $t1 >= $t2: a
    // branchless min/max insertion network.
    macro_rules! insert {
        ($t0:ident, $t1:ident, $t2:ident, $v:expr) => {
            let v = $v;
            let x = u8x16_min($t0, v);
            $t0 = u8x16_max($t0, v);
            let y = u8x16_min($t1, x);
            $t1 = u8x16_max($t1, x);
            $t2 = u8x16_max($t2, y);
        };
    }

    // bottom3_product over byte counts (none wrapped), in two passes over
    // each count's rank, 0 - count as a byte: 0 for a number not seen, higher
    // for a lower count. First the third highest rank (with repeats), from
    // each lane's top three folded into lane 0; then only the numbers ranked
    // at least that high, a handful unless many tie, go through the scalar
    // key compare.
    #[target_feature(enable = "simd128")]
    fn bottom3_simd(c: *const u8) -> u64 {
        // SAFETY (all loads): within the 1000 counts; the last 8 are loaded
        // into a vector's low half, the rest of it zero.
        let rank = |i: usize| i8x16_neg(unsafe { v128_load(c.add(i).cast()) });
        let last = i8x16_neg(unsafe { v128_load64_zero(c.add(992).cast()) });
        let z = u8x16_splat(0);
        let (mut a0, mut a1, mut a2) = (z, z, z);
        // Straight-line code, 64 bytes a row: as a loop (two sets of lanes,
        // four vectors a round) this ran 12 x86 instructions a vector, half
        // of them the loop's own; it runs 7.5 this way, 1.5 of them spills,
        // as Cranelift puts every load before the first min.
        macro_rules! rows {
            ($($r:literal)*) => {$(
                insert!(a0, a1, a2, rank($r * 64));
                insert!(a0, a1, a2, rank($r * 64 + 16));
                insert!(a0, a1, a2, rank($r * 64 + 32));
                insert!(a0, a1, a2, rank($r * 64 + 48));
            )*};
        }
        rows!(0 1 2 3 4 5 6 7 8 9 10 11 12 13 14);
        insert!(a0, a1, a2, rank(960));
        insert!(a0, a1, a2, rank(976));
        insert!(a0, a1, a2, last);
        // Lanes 8-15 into 0-7, then 4-7 into 0-3, 2-3 into 0-1, 1 into 0.
        let (s0, s1, s2) = (i64x2_shuffle::<1, 0>(a0, a0), i64x2_shuffle::<1, 0>(a1, a1), i64x2_shuffle::<1, 0>(a2, a2));
        insert!(a0, a1, a2, s0);
        insert!(a0, a1, a2, s1);
        insert!(a0, a1, a2, s2);
        let (s0, s1, s2) = (u64x2_shr(a0, 32), u64x2_shr(a1, 32), u64x2_shr(a2, 32));
        insert!(a0, a1, a2, s0);
        insert!(a0, a1, a2, s1);
        insert!(a0, a1, a2, s2);
        let (s0, s1, s2) = (u64x2_shr(a0, 16), u64x2_shr(a1, 16), u64x2_shr(a2, 16));
        insert!(a0, a1, a2, s0);
        insert!(a0, a1, a2, s1);
        insert!(a0, a1, a2, s2);
        let (s0, s1, s2) = (u64x2_shr(a0, 8), u64x2_shr(a1, 8), u64x2_shr(a2, 8));
        insert!(a0, a1, a2, s0);
        insert!(a0, a1, a2, s1);
        insert!(a0, a1, a2, s2);
        let _ = (a0, a1);
        let third = u8x16_extract_lane::<0>(a2);
        if third == 0 {
            // Fewer than three numbers seen: every number would qualify.
            // SAFETY: k < 1000.
            return bottom3_product(|k| unsafe { *c.add(k) } as u32);
        }
        let th = u8x16_splat(third);
        // Keys rank << 10 | 1023 - number: the highest three are the lowest
        // counts, ties going to the smaller number.
        let (mut t0, mut t1, mut t2) = (0, 0, 0);
        let mut i = 0;
        // The numbers i + (a set bit of m): the highest keys stay in t0-t2.
        macro_rules! take {
            ($m:expr) => {
                let mut m: u64 = $m;
                while m != 0 {
                    let k = i + m.trailing_zeros() as usize;
                    m &= m - 1;
                    // SAFETY: k < 1000: a zero lane is below `third`.
                    let x = (unsafe { *c.add(k) }.wrapping_neg() as u32) << 10 | (1023 - k as u32);
                    let y = t0.min(x);
                    t0 = t0.max(x);
                    let z = t1.min(y);
                    t1 = t1.max(y);
                    t2 = t2.max(z);
                }
            };
        }
        let mask = |v: v128| u8x16_bitmask(u8x16_ge(v, th)) as u64;
        while i < 960 {
            let (v0, v1, v2, v3) = (rank(i), rank(i + 16), rank(i + 32), rank(i + 48));
            let m = u8x16_max(u8x16_max(v0, v1), u8x16_max(v2, v3));
            if v128_any_true(u8x16_ge(m, th)) {
                take!(mask(v0) | mask(v1) << 16 | mask(v2) << 32 | mask(v3) << 48);
            }
            i += 64;
        }
        take!(mask(rank(960)) | mask(rank(976)) << 16 | mask(last) << 32);
        // third > 0: all three keys are numbers that were seen.
        let n = |t: u32| (1023 - (t & 1023)) as u64;
        n(t0) * n(t1) * n(t2)
    }

    #[unsafe(no_mangle)]
    extern "C" fn _start() {
        let counts = unsafe { &raw mut ST.counts }.cast::<u8>();
        let buf = unsafe { &raw mut ST.buf }.cast::<u8>();
        let mut p = Parse { n: 0, digits: false };
        let mut total = 0;
        loop {
            let n = syscall(fd_read, 0, buf, BUF);
            if n == 0 {
                break;
            }
            total += n;
            if n > BUF || total > CAP {
                unreachable();
            }
            // SAFETY: buf[..n] was just written by fd_read, and the slice
            // dies before the next read. count and inc reach the counts
            // through raw pointers, each only inside its own call.
            let chunk = unsafe { core::slice::from_raw_parts(buf, n) };
            p.feed(chunk, &mut |s: &[u8]| count(s, counts), &mut inc);
        }
        p.finish(&mut inc);
        if unsafe { ST.wrapped } == 0 {
            answer(bottom3_simd(counts));
        } else {
            // SAFETY: k < 1000, and nothing writes the counts any more.
            answer(bottom3_product(|k| unsafe {
                *(&raw const ST.hi).cast::<u32>().add(k) + *counts.add(k) as u32
            }));
        }
    }
}
