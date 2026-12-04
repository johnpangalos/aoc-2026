#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_01_part_1"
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
    // Counts every number completed in `chunk` with `inc`. Lines may be split
    // anywhere between chunks.
    #[inline(always)]
    fn feed(&mut self, mut rest: &[u8], inc: &mut impl FnMut(usize)) {
        loop {
            // Fast path, at a line start: lines of exactly three digits and '\n'.
            if !self.digits {
                // Sixteen such lines per step on wasm; the few lines left
                // before a chunk's end go through the byte loop below.
                #[cfg(target_arch = "wasm32")]
                {
                    rest = &rest[simd::count(rest, inc)..];
                }
                #[cfg(not(target_arch = "wasm32"))]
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
                            self.count(inc);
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
            self.count(inc);
        }
    }

    // Counts n, which must be below 1000 (counts has a few spare entries
    // past 999 for the SIMD scan; they must stay 0).
    #[inline(always)]
    fn count(&self, inc: &mut impl FnMut(usize)) {
        assert!(self.n < 1000, "not a 3-digit number");
        inc(self.n);
    }
}

// Product of the numbers in the three highest keys (count << 10 | number, so
// one compare ranks by count, ties going to the larger number); numbers that
// never appear have count 0 and are left out.
fn top3_product(count: impl Fn(usize) -> u32) -> u64 {
    let mut top = [0u32; 3];
    for n in 0..1000 {
        let key = count(n) << 10 | n as u32;
        if key > top[2] {
            top[2] = key;
            if top[2] > top[1] {
                top.swap(1, 2);
                if top[1] > top[0] {
                    top.swap(0, 1);
                }
            }
        }
    }
    product(top)
}

// The product of the numbers in the top three keys that were seen. Inlined
// so the SIMD version keeps the keys in registers: a [u32; 3] passed between
// functions goes through the shadow stack, a fresh memory page.
#[inline(always)]
fn product(top: [u32; 3]) -> u64 {
    let seen = top.iter().filter(|&&key| key >> 10 != 0);
    seen.map(|&key| (key & 1023) as u64).product()
}

// The board runs Wasmtime (Cranelift, ahead of time), where each loop
// iteration also pays an interrupt check, so the loops here do a lot per
// iteration.
#[cfg(target_arch = "wasm32")]
mod simd {
    use core::arch::wasm32::*;

    // Counts 64-byte blocks of sixteen "ddd\n" lines with `inc`; returns
    // where it stopped (the first block that isn't sixteen such lines, or
    // fewer than 64 bytes left).
    #[target_feature(enable = "simd128")]
    pub fn count(input: &[u8], inc: &mut impl FnMut(usize)) -> usize {
        // XOR maps a digit to 0..=9 (and nothing else there) and '\n' to 0
        // (and nothing else there), so a block is good when every byte is
        // below its `lim`.
        let key = u8x16(48, 48, 48, 10, 48, 48, 48, 10, 48, 48, 48, 10, 48, 48, 48, 10);
        let lim = u8x16(10, 10, 10, 1, 10, 10, 10, 1, 10, 10, 10, 1, 10, 10, 10, 1);
        let mut i = 0;
        while i + 32 <= input.len() {
            // SAFETY: i + 32 <= input.len(); v128_load has no alignment need.
            let e0 = v128_xor(unsafe { v128_load(input.as_ptr().add(i).cast()) }, key);
            let e1 = v128_xor(unsafe { v128_load(input.as_ptr().add(i + 16).cast()) }, key);
            if !u8x16_all_true(u8x16_lt(u8x16_max(e0, e1), lim)) {
                break;
            }
            for e in [e0, e1] {
                let v = numbers(e);
                inc(u32x4_extract_lane::<0>(v) as usize);
                inc(u32x4_extract_lane::<1>(v) as usize);
                inc(u32x4_extract_lane::<2>(v) as usize);
                inc(u32x4_extract_lane::<3>(v) as usize);
            }
            i += 32;
        }
        i
    }

    // The numbers 100a + 10b + c of four checked lines, digits a, b, c and a
    // 0 for the '\n'. As u16 lanes a line is x = a + 256b, then c:
    // 100x - 25590 * (x >> 8) = 100a + 10b, the c lane is c, and the
    // pairwise add sums the two.
    #[inline(always)]
    fn numbers(e: v128) -> v128 {
        let y = i16x8_sub(
            i16x8_mul(e, i16x8(100, 1, 100, 1, 100, 1, 100, 1)),
            i16x8_mul(u16x8_shr(e, 8), i16x8(25590, 0, 25590, 0, 25590, 0, 25590, 0)),
        );
        u32x4_extadd_pairwise_u16x8(y)
    }

    // Keeps each lane's three highest keys in t, highest first.
    #[inline(always)]
    fn insert(t: &mut [v128; 3], v: v128) {
        let x = u32x4_min(t[0], v);
        t[0] = u32x4_max(t[0], v);
        let y = u32x4_min(t[1], x);
        t[1] = u32x4_max(t[1], x);
        t[2] = u32x4_max(t[2], y);
    }

    // super::top3_product over u8 counts (n >= 1000 have count 0), keys
    // built sixteen at a time: two independent sets of lanes halve the
    // dependency chain. The overall top three are among the lanes' top
    // threes: merge the sets, then fold lanes 2-3 into 0-1 and lane 1 into
    // lane 0 (each lane's keys are distinct from the other's).
    #[target_feature(enable = "simd128")]
    pub fn top3_product(counts: &[u8; 1008]) -> u64 {
        let mut a = [u32x4_splat(0); 3];
        let mut n = u32x4(0, 1, 2, 3);
        let four = u32x4_splat(4);
        for c in counts.chunks_exact(16) {
            // SAFETY: c has 16 bytes.
            let v = unsafe { v128_load(c.as_ptr().cast()) };
            let lo = u16x8_extend_low_u8x16(v);
            let hi = u16x8_extend_high_u8x16(v);
            let k0 = v128_or(u32x4_shl(u32x4_extend_low_u16x8(lo), 10), n);
            let k1 = v128_or(u32x4_shl(u32x4_extend_high_u16x8(lo), 10), u32x4_add(n, four));
            let k2 = v128_or(u32x4_shl(u32x4_extend_low_u16x8(hi), 10), u32x4_add(n, u32x4_splat(8)));
            let k3 = v128_or(u32x4_shl(u32x4_extend_high_u16x8(hi), 10), u32x4_add(n, u32x4_splat(12)));
            n = u32x4_add(n, u32x4_splat(16));
            insert(&mut a, k0);
            insert(&mut a, k1);
            insert(&mut a, k2);
            insert(&mut a, k3);
        }
        let s = a.map(|v| i32x4_shuffle::<2, 3, 0, 1>(v, v));
        for v in s {
            insert(&mut a, v);
        }
        let s = a.map(|v| i32x4_shuffle::<1, 0, 3, 2>(v, v));
        for v in s {
            insert(&mut a, v);
        }
        super::product(a.map(|v| u32x4_extract_lane::<0>(v)))
    }
}

// Product of the three most frequent numbers (one 3-digit number per line).
#[cfg(not(target_os = "wasi"))]
fn main() {
    let mut counts = [0u32; 1000];
    let mut p = Parse { n: 0, digits: false };
    let mut inc = |n: usize| counts[n] += 1;
    p.feed(aoc::input(), &mut inc);
    p.finish(&mut inc);
    aoc::answer(top3_product(|n| counts[n]));
}

#[cfg(target_os = "wasi")]
mod wasi {
    use super::{Parse, top3_product};
    use core::arch::wasm32::unreachable;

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
    const BUF: usize = 4096 - 40 - 1008;

    // All mutable state in one static whose first 4 KiB page is all a normal
    // run touches. On x86 Wasmtime a fresh page costs about as much as an
    // extra fd_read, so reading through this one page (4 reads for an 8 KiB
    // input) beat reading the whole input into fresh pages (3 pages, 2 reads)
    // in the x86 bench (D02). The page's first touch is the iovec store
    // before the first fd_read, a write, so it takes one fault, not a
    // zero-page read fault and then a copy. ST is the only static, right
    // after the 16 KiB stack, so it starts on a page boundary.
    #[repr(C)]
    struct State {
        iov: Iovec,
        nio: usize,
        // The answer's digits: u64::MAX has 20, plus the newline.
        out: [u8; 24],
        // Set once any count wraps.
        ovf: u32,
        // Low bytes of the counts: u8 so counts and buf fit in one page.
        counts: [u8; 1008],
        buf: [u8; BUF],
        // High parts of the counts (a 1 MiB input has at most 262144 lines,
        // 1024 << 8), on the next page: touched only once some count wraps.
        hi: [u16; 1008],
    }
    const _: () = assert!(core::mem::offset_of!(State, hi) == 4096);
    static mut ST: State = State {
        iov: Iovec { buf: core::ptr::null(), len: 0 },
        nio: 0,
        out: [0; 24],
        ovf: 0,
        counts: [0; 1008],
        buf: [0; BUF],
        hi: [0; 1008],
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

    // Count n's low byte just wrapped: carry into hi. Out of line, so each of
    // the many inlined increments carries only a test and a call.
    #[cold]
    #[inline(never)]
    fn wrapped(n: usize) {
        // SAFETY: hi and ovf are only reached here and, after the reads, in
        // _start; nothing else holds a reference meanwhile.
        unsafe {
            (*(&raw mut ST.hi))[n] += 1;
            ST.ovf = 1;
        }
    }

    #[unsafe(no_mangle)]
    extern "C" fn _start() {
        let buf = unsafe { &raw mut ST.buf }.cast::<u8>();
        let mut p = Parse { n: 0, digits: false };
        // Captures nothing: a closure holding references to the counts is
        // kept on the shadow stack (a fresh page) once it is passed down to
        // the SIMD loop.
        let mut inc = |n: usize| {
            // SAFETY: n < 1000: the SIMD and fast paths build it from three
            // digits, and Parse::count checks it. counts is only reached here
            // and, after the reads, below.
            unsafe {
                let c = (&raw mut ST.counts).cast::<u8>().add(n);
                *c = (*c).wrapping_add(1);
                if *c == 0 {
                    wrapped(n);
                }
            }
        };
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
            // SAFETY: buf[..n] was just written by fd_read.
            p.feed(unsafe { core::slice::from_raw_parts(buf, n) }, &mut inc);
        }
        p.finish(&mut inc);
        // SAFETY: nothing else refers to these from here on.
        let (counts, hi) = unsafe { (&*(&raw const ST.counts), &*(&raw const ST.hi)) };
        if unsafe { ST.ovf } == 0 {
            answer(super::simd::top3_product(counts));
        } else {
            answer(top3_product(|n| counts[n] as u32 | (hi[n] as u32) << 8));
        }
    }
}
