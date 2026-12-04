#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_01_part_1"
edition = "2024"
---
#![cfg_attr(target_os = "wasi", no_std, no_main)]
#![allow(unexpected_cfgs)]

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
    let seen = top.iter().filter(|&&key| key >> 10 != 0);
    seen.map(|&key| (key & 1023) as u64).product()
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

    // The board caps input at 1 MiB; the spare byte detects anything longer,
    // which traps.
    const CAP: usize = 1 << 20;

    // All mutable state in one static, in one 4 KiB page, so the run touches
    // as few fresh pages as possible (each first touch is a page fault). Its
    // first touch is the iovec store before the first fd_read, a write, so
    // the page takes one fault, not a zero-page read fault then a copy.
    #[cfg(not(d02_chunk))]
    #[repr(C)]
    struct State {
        iov: Iovec,
        nio: usize,
        // The answer's digits: u64::MAX has 20, plus the newline.
        out: [u8; 24],
        counts: [u32; 1000],
    }
    #[cfg(not(d02_chunk))]
    const _: () = assert!(core::mem::size_of::<State>() <= 4096);
    #[cfg(not(d02_chunk))]
    static mut ST: State =
        State { iov: Iovec { buf: core::ptr::null(), len: 0 }, nio: 0, out: [0; 24], counts: [0; 1000] };

    #[cfg(all(d02_chunk, d02_u8))]
    type C = u8;
    #[cfg(all(d02_chunk, not(d02_u8)))]
    type C = u16;
    #[cfg(d02_chunk)]
    const PAGES: usize = if cfg!(d02_1pg) { 1 } else { 2 };
    #[cfg(d02_chunk)]
    const BUF: usize = PAGES * 4096 - 40 - 1000 * core::mem::size_of::<C>();
    #[cfg(d02_chunk)]
    #[repr(C)]
    struct State {
        iov: Iovec,
        nio: usize,
        out: [u8; 24],
        ovf: u32,
        counts: [C; 1000],
        buf: [u8; BUF],
        // High parts of counts, touched only once some count wraps.
        hi: [u16; 1000],
    }
    #[cfg(d02_chunk)]
    const _: () = assert!(core::mem::offset_of!(State, hi) == PAGES * 4096);
    #[cfg(d02_chunk)]
    static mut ST: State = State {
        iov: Iovec { buf: core::ptr::null(), len: 0 },
        nio: 0,
        out: [0; 24],
        ovf: 0,
        counts: [0; 1000],
        buf: [0; BUF],
        hi: [0; 1000],
    };

    unsafe extern "C" {
        // Set by wasm-ld: the end of the statics, where nothing else lives.
        static __heap_base: u8;
    }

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

    // Reads all of stdin from the end of the statics on (right after ST, in
    // the same page), growing memory as it fills; returns the input. Each
    // read is checked at the top of the loop, so len ends up <= CAP.
    #[cfg(not(d02_chunk))]
    fn read_stdin() -> &'static [u8] {
        use core::arch::wasm32::{memory_grow, memory_size};
        const PAGE: usize = 65536;
        // Outside every Rust object: made from the plain address.
        let start: *mut u8 =
            core::ptr::with_exposed_provenance_mut((&raw const __heap_base).expose_provenance());
        let mut len = 0;
        loop {
            if len > CAP {
                unreachable();
            }
            let mut room = memory_size(0) * PAGE - (start as usize + len);
            if room == 0 {
                if memory_grow(0, len / PAGE + 1) == usize::MAX {
                    unreachable();
                }
                room = memory_size(0) * PAGE - (start as usize + len);
            }
            // SAFETY: start + len .. + room is inside memory and owned by
            // nothing else.
            let n = syscall(fd_read, 0, unsafe { start.add(len) }, room.min(CAP + 1 - len));
            if n == 0 {
                break;
            }
            len += n;
        }
        // SAFETY: start[..len] was written above and is not written again.
        unsafe { core::slice::from_raw_parts(start, len) }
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

    #[cfg(not(d02_chunk))]
    #[unsafe(no_mangle)]
    extern "C" fn _start() {
        let input = read_stdin();
        // SAFETY: counts is only reached through this reference meanwhile.
        let counts = unsafe { &mut *(&raw mut ST.counts) };
        let mut p = Parse { n: 0, digits: false };
        let mut inc = |n: usize| counts[n] += 1;
        p.feed(input, &mut inc);
        p.finish(&mut inc);
        answer(top3_product(|n| counts[n]));
    }

    #[cfg(d02_chunk)]
    #[unsafe(no_mangle)]
    extern "C" fn _start() {
        // SAFETY: the fields are only reached through these references meanwhile.
        let counts = unsafe { &mut *(&raw mut ST.counts) };
        let hi = unsafe { &mut *(&raw mut ST.hi) };
        let ovf = unsafe { &mut *(&raw mut ST.ovf) };
        let buf = unsafe { &raw mut ST.buf }.cast::<u8>();
        let mut p = Parse { n: 0, digits: false };
        let mut inc = |n: usize| {
            let c = &mut counts[n];
            *c = c.wrapping_add(1);
            if *c == 0 {
                hi[n] += 1;
                *ovf = 1;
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
            // SAFETY: buf[..n] was just written; the slice dies before the next read.
            p.feed(unsafe { core::slice::from_raw_parts(buf, n) }, &mut inc);
        }
        p.finish(&mut inc);
        let bits = 8 * core::mem::size_of::<C>() as u32;
        if *ovf == 0 {
            answer(top3_product(|n| counts[n] as u32));
        } else {
            answer(top3_product(|n| counts[n] as u32 | (hi[n] as u32) << bits));
        }
    }
}
