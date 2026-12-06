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
                // On wasm `fast` takes 64-byte blocks; the few lines left
                // before a chunk's end go through the byte loop below.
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

    // Bytes per read: the rest of State's first 4 KiB page.
    const BUF: usize = 4096 - 40 - 2000;

    // All mutable state in one static whose first 4 KiB page is all a normal
    // run touches (see claude/d1-D02: a fresh page costs about as much as an
    // extra fd_read on x86 Wasmtime). ST is the only static, right after the
    // 16 KiB stack, so it starts on a page boundary.
    #[repr(C)]
    struct State {
        iov: Iovec,
        nio: usize,
        // The answer's digits: u64::MAX has 20, plus the newline.
        out: [u8; 24],
        // Lines counted since the counts were last flushed into `hi`.
        since: u32,
        // The counts since the last flush: u16 so counts and buf fit in one
        // page; flushed before they could wrap.
        counts: [u16; 1000],
        buf: [u8; BUF],
        // Flushed counts, on the next page: touched only by a flush, which
        // only an input of more than ~65000 lines needs.
        hi: [u32; 1000],
    }
    const _: () = assert!(core::mem::offset_of!(State, hi) == 4096);
    static mut ST: State = State {
        iov: Iovec { buf: core::ptr::null(), len: 0 },
        nio: 0,
        out: [0; 24],
        since: 0,
        counts: [0; 1000],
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

    // Counts 64-byte blocks of sixteen "ddd\n" lines; returns where it
    // stopped (the first block that isn't sixteen such lines, or the tail).
    #[target_feature(enable = "simd128")]
    fn count(input: &[u8], counts: *mut u16) -> usize {
        // XOR maps a digit to 0..=9 (and nothing else there) and '\n' to 0
        // (and nothing else there), so a block is good when no byte is above
        // its `max`.
        let key = u8x16(48, 48, 48, 10, 48, 48, 48, 10, 48, 48, 48, 10, 48, 48, 48, 10);
        let max = u8x16(9, 9, 9, 0, 9, 9, 9, 0, 9, 9, 9, 0, 9, 9, 9, 0);
        let mut i = 0;
        while i + 64 <= input.len() {
            // SAFETY: i + 64 <= input.len(); v128_load has no alignment need.
            let load = |k: usize| unsafe { v128_load(input.as_ptr().add(i + 16 * k).cast()) };
            let e0 = v128_xor(load(0), key);
            let e1 = v128_xor(load(1), key);
            let e2 = v128_xor(load(2), key);
            let e3 = v128_xor(load(3), key);
            let m = u8x16_max(u8x16_max(e0, e1), u8x16_max(e2, e3));
            if v128_any_true(u8x16_sub_sat(m, max)) {
                break;
            }
            // SAFETY: each address is counts plus 2 * (a 3-digit number), in
            // bounds of the 1000 counts, which only this loop uses meanwhile.
            unsafe {
                bump(counts, offsets(e0));
                bump(counts, offsets(e1));
                bump(counts, offsets(e2));
                bump(counts, offsets(e3));
            }
            i += 64;
        }
        i
    }

    // Byte offsets 2 * (100a + 10b + c) of four checked lines, digits a, b,
    // c and a 0 for the '\n'. As u16 lanes a line is x = a + 256b, then c:
    // 200x - (-14356) * (x >> 8), i.e. 200x + 14356b, wraps to 200a + 20b
    // (51200b + 14356b = 65556b, which is 20b mod 65536), the c lane is
    // 2x - 0 = 2c, and the pairwise add sums the two.
    #[inline(always)]
    fn offsets(e: v128) -> v128 {
        let y = i16x8_sub(
            i16x8_mul(e, i16x8(200, 2, 200, 2, 200, 2, 200, 2)),
            i16x8_mul(u16x8_shr(e, 8), i16x8(-14356, 0, -14356, 0, -14356, 0, -14356, 0)),
        );
        u32x4_extadd_pairwise_u16x8(y)
    }

    // Adds one to the count at each of four byte offsets from c.
    // SAFETY: the caller passes offsets of entries of the counts, which
    // nothing else is using. They can't wrap: see `since`.
    #[inline(always)]
    unsafe fn bump(c: *mut u16, a: v128) {
        unsafe {
            *c.byte_add(u32x4_extract_lane::<0>(a) as usize) += 1;
            *c.byte_add(u32x4_extract_lane::<1>(a) as usize) += 1;
            *c.byte_add(u32x4_extract_lane::<2>(a) as usize) += 1;
            *c.byte_add(u32x4_extract_lane::<3>(a) as usize) += 1;
        }
    }

    // Keeps each lane's three lowest keys in t, lowest first: a branchless
    // min/max insertion network.
    #[inline(always)]
    fn insert(t: &mut [v128; 3], v: v128) {
        let x = u32x4_max(t[0], v);
        t[0] = u32x4_min(t[0], v);
        let y = u32x4_max(t[1], x);
        t[1] = u32x4_min(t[1], x);
        t[2] = u32x4_min(t[2], y);
    }

    // Four keys from u16 counts in lanes n: count << 10 | n, or u32::MAX
    // (all ones) where the count is 0.
    #[inline(always)]
    fn keys(c: v128, n: v128) -> v128 {
        v128_or(v128_or(u32x4_shl(c, 10), n), i32x4_eq(c, u32x4_splat(0)))
    }

    // bottom3_product over u16 counts, keys built four at a time in two
    // independent sets of lanes; the overall bottom three are among the
    // lanes' bottom threes: merge the sets, then fold lanes 2-3 into 0-1 and
    // lane 1 into lane 0 (each lane's seen keys are distinct from the
    // other's; unseen ones are all u32::MAX and count for nothing).
    #[target_feature(enable = "simd128")]
    fn bottom3_simd(counts: &[u16; 1000]) -> u64 {
        let mut a = [u32x4_splat(u32::MAX); 3];
        let mut b = [u32x4_splat(u32::MAX); 3];
        let mut n = u32x4(0, 1, 2, 3);
        for c in counts.chunks_exact(8) {
            // SAFETY: c has 8 u16s.
            let v = unsafe { v128_load(c.as_ptr().cast()) };
            let lo = keys(u32x4_extend_low_u16x8(v), n);
            n = u32x4_add(n, u32x4_splat(4));
            let hi = keys(u32x4_extend_high_u16x8(v), n);
            n = u32x4_add(n, u32x4_splat(4));
            insert(&mut a, lo);
            insert(&mut b, hi);
        }
        for v in b {
            insert(&mut a, v);
        }
        let s = a.map(|v| i32x4_shuffle::<2, 3, 0, 1>(v, v));
        for v in s {
            insert(&mut a, v);
        }
        let s = a.map(|v| i32x4_shuffle::<1, 0, 3, 2>(v, v));
        for v in s {
            insert(&mut a, v);
        }
        let [t0, t1, t2] = a.map(|v| u32x4_extract_lane::<0>(v));
        super::product(t0, t1, t2)
    }

    #[unsafe(no_mangle)]
    extern "C" fn _start() {
        // SAFETY: these fields are only reached through these references
        // meanwhile (buf through a slice that dies before the next read).
        let counts = unsafe { &mut *(&raw mut ST.counts) };
        let hi = unsafe { &mut *(&raw mut ST.hi) };
        let since = unsafe { &mut *(&raw mut ST.since) };
        let buf = unsafe { &raw mut ST.buf }.cast::<u8>();
        let mut p = Parse { n: 0, digits: false };
        let mut flushed = false;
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
            // A chunk of n bytes completes at most n / 2 + 1 lines (each new
            // one takes a digit and an end; one may have begun earlier), and
            // finish adds one more: flush first if a count could pass 65535.
            let lines = (n / 2 + 2) as u32;
            if *since + lines > u16::MAX as u32 {
                for (h, c) in hi.iter_mut().zip(counts.iter_mut()) {
                    *h += *c as u32;
                    *c = 0;
                }
                *since = 0;
                flushed = true;
            }
            *since += lines;
            let c = counts.as_mut_ptr();
            // SAFETY: buf[..n] was just written by fd_read. count and the
            // scalar increment share the counts as a raw pointer, each only
            // touching them inside its own call; k is checked below 1000.
            let chunk = unsafe { core::slice::from_raw_parts(buf, n) };
            p.feed(chunk, &mut |s: &[u8]| count(s, c), &mut |k: usize| {
                assert!(k < 1000);
                unsafe { *c.add(k) += 1 }
            });
        }
        p.finish(&mut |k: usize| counts[k] += 1);
        if !flushed {
            answer(bottom3_simd(counts));
        } else {
            answer(bottom3_product(|k| hi[k] + counts[k] as u32));
        }
    }
}
