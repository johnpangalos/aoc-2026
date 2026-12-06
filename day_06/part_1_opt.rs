#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_06_part_1"
edition = "2024"
---
#![cfg_attr(target_os = "wasi", no_std, no_main)]

// Natively this uses aoc.rs's std I/O; on wasm it has its own, below, so a
// normal run reads through one 4 KiB page.
#[cfg(not(target_os = "wasi"))]
#[path = "../aoc.rs"]
mod aoc;

// The lights form an s x s grid (s odd); the answer is the middle light.
//
// Every connection goes into an adjacency table (each light's up to four
// neighbours, deduplicated, as edges may be listed from both sides). Then
// no search: from a corner (degree 2), walk along the boundary (degree
// under 4) to the next corner, s - 1 steps; walk back to the middle of
// that side, (s - 1) / 2 steps; step into the grid and go straight on
// (the neighbour that shares no neighbour with the previous light but the
// current one) until (s - 1) / 2 steps in. That is the middle.
//
// Fast path: IDs up to MAX_FAST (all of the real input's) index the table
// directly, slot = ID + 1, a u64 of four u16 lanes holding neighbour
// slots (0: empty). The table is a 512 KiB static, but only the pages of
// IDs in use get touched (4 for the real input). Input goes through one
// 4 KiB read buffer, complete lines at a time, 64 bytes at a time: SIMD
// decodes every number in the block at once, then each connection is
// linked to the last light (a number followed by '-') before it, with no
// branch on which kind a number is. Any number that doesn't fit (over 7
// characters or over MAX_FAST) sends the rest to `general`: IDs hashed
// to dense indices, everything parsed again from where the fast path
// stood (re-inserting an edge changes nothing).

const SLOTS: usize = 1 << 16;
const MAX_FAST: u64 = SLOTS as u64 - 2;

// ---- The fast table.

const LANES: u64 = 0x0001_0001_0001_0001;

// Whether a u16 lane of x is zero. (Which lanes it flags is inexact, a
// borrow can flag the lane above a zero one, but whether any is isn't.)
#[inline(always)]
fn has_zero16(x: u64) -> bool {
    x.wrapping_sub(LANES) & !x & 0x8000_8000_8000_8000 != 0
}

// Adds b (nonzero) to slot a's neighbours, unless it is there already:
// shifted in at lane 0, so the taken lanes are always the low ones. (A
// fifth neighbour, in a broken input, pushes out the first.)
//
// SAFETY: t[a] in bounds.
#[inline(always)]
unsafe fn insert(t: *mut u64, a: usize, b: u64) {
    unsafe {
        let w = *t.add(a);
        // Empty lanes are 0, so only a lane holding b matches.
        *t.add(a) = if has_zero16(w ^ b * LANES) { w } else { w << 16 | b };
    }
}

// The number decoder, a 64-byte block at a time: `block` returns the
// block's digit mask (bit k set iff p[k] is a digit) and '-' mask, and
// sets vals[k] to the value of the digits ending at p[k] (the last 4 of
// them; 0 if p[k] is no digit). Input bytes are digits, '-', ',', '\n' or
// '\r' (and 0 in the pads): of those, only digits have bit 4 set.
//
// On wasm, all 64 at once, in u16 lanes: with a_k the digit at k (0 for a
// non-digit), two steps of a_k += 10^w * a_{k-w} (w = 1, then 2), each
// only where k - w + 1..=k are all digits. The state carries the previous
// block's last 8 lanes.
#[cfg(target_arch = "wasm32")]
struct Dec {
    a0: core::arch::wasm32::v128,
    p0: core::arch::wasm32::v128,
    a1: core::arch::wasm32::v128,
}

#[cfg(target_arch = "wasm32")]
impl Dec {
    #[target_feature(enable = "simd128")]
    #[inline]
    fn new() -> Dec {
        use core::arch::wasm32::*;
        Dec { a0: u64x2_splat(0), p0: u64x2_splat(0), a1: u64x2_splat(0) }
    }

    // SAFETY: p[..64] readable, vals[..64] writable.
    #[target_feature(enable = "simd128")]
    #[inline]
    unsafe fn block(&mut self, p: *const u8, vals: *mut u16) -> (u64, u64) {
        use core::arch::wasm32::*;
        // u16 lanes of (prev, cur) moved up by 1 or 2, prev's top coming in.
        let sh1 = |a, b| i8x16_shuffle::<14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29>(a, b);
        let sh2 = |a, b| i8x16_shuffle::<12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27>(a, b);
        let (mut d, mut h) = (0, 0);
        for q in 0..4 {
            let v = unsafe { v128_load(p.add(16 * q).cast()) };
            let m = i8x16_eq(v128_and(v, u8x16_splat(0x10)), u8x16_splat(0x10));
            d |= (i8x16_bitmask(m) as u64) << (16 * q);
            h |= (i8x16_bitmask(i8x16_eq(v, u8x16_splat(b'-'))) as u64) << (16 * q);
            let dv = v128_and(v128_and(v, u8x16_splat(0x0f)), m);
            for half in 0..2 {
                let (a0, p0) = if half == 0 {
                    (u16x8_extend_low_u8x16(dv), i16x8_extend_low_i8x16(m))
                } else {
                    (u16x8_extend_high_u8x16(dv), i16x8_extend_high_i8x16(m))
                };
                let a1 = i16x8_add(a0, v128_and(p0, i16x8_mul(sh1(self.a0, a0), i16x8_splat(10))));
                let p1 = v128_and(p0, sh1(self.p0, p0));
                let a2 = i16x8_add(a1, v128_and(p1, i16x8_mul(sh2(self.a1, a1), i16x8_splat(100))));
                unsafe { v128_store(vals.add(16 * q + 8 * half).cast(), a2) };
                (self.a0, self.p0, self.a1) = (a0, p0, a1);
            }
        }
        (d, h)
    }
}

// Natively, one byte at a time.
#[cfg(not(target_arch = "wasm32"))]
struct Dec(u32);

#[cfg(not(target_arch = "wasm32"))]
impl Dec {
    fn new() -> Dec {
        Dec(0)
    }

    unsafe fn block(&mut self, p: *const u8, vals: *mut u16) -> (u64, u64) {
        let (mut d, mut h) = (0, 0);
        for k in 0..64 {
            let c = unsafe { *p.add(k) };
            let digit = c >> 4 & 1 != 0;
            self.0 = if digit { (self.0 * 10 + (c & 15) as u32) % 10000 } else { 0 };
            d |= (digit as u64) << k;
            h |= ((c == b'-') as u64) << k;
            unsafe { *vals.add(k) = self.0 as u16 };
        }
        (d, h)
    }
}

// The number whose last digit is at p, for blocks with longer numbers
// than vals holds. From the 8 bytes ending at p (the first at the lowest
// address), everything up to the last non-digit is cleared, leaving
// leading zeros. 2^32 (over MAX_FAST) if it has more than 7 characters.
//
// SAFETY: p[-7..=0] readable.
#[inline]
unsafe fn decode(p: *const u8) -> u64 {
    let x = u64::from_le(unsafe { p.sub(7).cast::<u64>().read_unaligned() });
    let nd = !x & 0x1010_1010_1010_1010;
    if nd == 0 {
        return 1 << 32;
    }
    // Wrapping: callers may decode at a non-digit and drop the result.
    let v = x & 0x0f0f_0f0f_0f0f_0f0f & (!0u64).wrapping_shl(67 - nd.leading_zeros());
    let v = (v * 10 + (v >> 8)) & 0x00ff_00ff_00ff_00ff;
    let v = (v * 100 + (v >> 16)) & 0x0000_ffff_0000_ffff;
    (v * 10000 + (v >> 32)) & 0xffff_ffff
}

// Parses the lines in buf[..m] (from a line start to just past a '\n', or
// to the end of the input) into t. Returns false, part way, at a number it
// can't take.
//
// SAFETY: buf[-8..0] readable, non-digits; buf[m..m + 65] readable, not
// digits or '-'; t[..SLOTS] and vals[..64] writable.
#[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
#[inline]
unsafe fn lines(buf: *const u8, m: usize, t: *mut u64, vals: *mut u16) -> bool {
    // The slot of the last line's light in the blocks before.
    let mut last = 0;
    let mut dec = Dec::new();
    // The previous block's digit mask.
    let mut prev = 0;
    let mut i = 0;
    while i < m {
        unsafe {
            let (d, h) = dec.block(buf.add(i), vals);
            let next = *buf.add(i + 64);
            // Last digits: a digit followed by a non-digit; lights' are
            // followed by '-'.
            let mut e = d & !(d >> 1 | ((next >> 4 & 1) as u64) << 63);
            if m - i < 64 {
                e &= (1 << (m - i)) - 1;
            }
            let ids = e & (h >> 1 | ((next == b'-') as u64) << 63);
            // A run of 5 or more digits ending here: vals can't hold it.
            let c = (d as u128) << 64 | prev as u128;
            let c = c & c << 1;
            let c = c & c << 2;
            let long = (c & c << 1) >> 64 != 0;
            prev = d;
            if long {
                if !connect::<true>(t, ids, e & !ids, &mut last, |k| decode(buf.add(i + k))) {
                    return false;
                }
            } else {
                connect::<false>(t, ids, e & !ids, &mut last, |k| *vals.add(k) as u64);
            }
        }
        i += 64;
    }
    true
}

// Links the connections whose last digits are at `nbs` (bits of a block)
// to their lines' lights: each to the last light before it in `ids`, or
// to `last` if none. Then sets `last` to the block's last light. `val(k)`
// is the number ending at k; with CHECK, it may be too big, and then this
// returns false, part way.
//
// SAFETY: t[..SLOTS] writable; `val` gives at most MAX_FAST without CHECK.
#[inline(always)]
unsafe fn connect<const CHECK: bool>(t: *mut u64, ids: u64, mut nbs: u64, last: &mut u64, val: impl Fn(usize) -> u64) -> bool {
    while nbs != 0 {
        let bit = nbs & nbs.wrapping_neg();
        let k = nbs.trailing_zeros() as usize;
        nbs &= nbs - 1;
        let before = ids & (bit - 1);
        let a = val(63 - (before | 1).leading_zeros() as usize) + 1;
        let a = if before != 0 { a } else { *last };
        let b = val(k) + 1;
        if CHECK && (a > MAX_FAST + 1) | (b > MAX_FAST + 1) {
            return false;
        }
        unsafe {
            insert(t, a as usize, b);
            insert(t, b as usize, a);
        }
    }
    if ids != 0 {
        *last = val(63 - ids.leading_zeros() as usize) + 1;
        if CHECK && *last > MAX_FAST + 1 {
            return false;
        }
    }
    true
}

// Where the unfinished line at the end of buf[..n] starts: one past the
// last '\n', or 0.
//
// SAFETY: buf[..n] readable.
#[inline]
unsafe fn last_start(buf: *const u8, n: usize) -> usize {
    let mut m = n;
    while m > 0 && unsafe { *buf.add(m - 1) } != b'\n' {
        m -= 1;
    }
    m
}

// Bytes kept readable past the data in the read buffer.
const PAD: usize = 65;

// Reads stdin through `read` (fd_read-like: fills up to len bytes at p,
// returns how many, 0 at the end) into buf, up to cap bytes at a time, and
// parses its complete lines into t. If the fast path can't take the input,
// hands what buf holds (buf[..n], from a line start) to `rest`, which
// reads the rest and answers.
//
// SAFETY: buf[-8..0] readable, non-digits; buf[..cap + PAD] writable;
// t[..SLOTS] writable, zero; vals[..64] writable; `read` writes only
// within the range it is given and returns at most len.
#[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
#[inline]
unsafe fn solve(
    buf: *mut u8,
    cap: usize,
    t: *mut u64,
    vals: *mut u16,
    mut read: impl FnMut(*mut u8, usize) -> usize,
    rest: impl FnOnce(*const u8, usize, *const u64) -> u64,
) -> u64 {
    let mut keep = 0;
    loop {
        unsafe {
            let got = read(buf.add(keep), cap - keep);
            let n = keep + got;
            buf.add(n).write_bytes(0, PAD);
            // Complete lines only, but at the end everything.
            let m = if got == 0 { n } else { last_start(buf, n) };
            if !lines(buf, m, t, vals) || n - m > cap / 2 {
                return rest(buf, n, t);
            }
            if got == 0 {
                break;
            }
            keep = n - m;
            core::ptr::copy(buf.add(m), buf, keep);
        }
    }
    let corner = unsafe { find_corner(t) };
    (middle(&Fast(t), corner as u32, SLOTS) - 1) as u64
}

// The first slot of degree 2 (lanes 0 and 1 taken, 2 and 3 empty). Valid
// inputs have one among the slots in use, so the scan stays on pages
// already touched. Slot 0 is all empty (or junk, in a broken input).
//
// SAFETY: t[..SLOTS] readable.
#[cfg(target_arch = "wasm32")]
#[target_feature(enable = "simd128")]
#[inline]
unsafe fn find_corner(t: *const u64) -> usize {
    use core::arch::wasm32::*;
    let mut c = 0;
    while c < SLOTS {
        // Bits 0-3: slot c's empty lanes, bits 4-7: slot c + 1's.
        let z = i16x8_bitmask(i16x8_eq(unsafe { v128_load(t.add(c).cast()) }, i16x8_splat(0)));
        if z & 0xe == 0xc {
            return c;
        }
        if z & 0xe0 == 0xc0 {
            return c + 1;
        }
        c += 2;
    }
    bad()
}

#[cfg(not(target_arch = "wasm32"))]
unsafe fn find_corner(t: *const u64) -> usize {
    (0..SLOTS).find(|&c| (unsafe { *t.add(c) } >> 16).wrapping_sub(1) < 0xffff).unwrap_or_else(|| bad())
}

// ---- The walk.

trait Graph {
    // Node v's neighbours (nonzero) from the front, then zeros.
    fn nb(&self, v: u32) -> [u32; 4];
}

struct Fast(*const u64);

impl Graph for Fast {
    #[inline]
    fn nb(&self, v: u32) -> [u32; 4] {
        // SAFETY: v is 0 or a slot from the table, both < SLOTS.
        let w = unsafe { *self.0.add(v as usize) };
        [w as u16 as u32, (w >> 16) as u16 as u32, (w >> 32) as u16 as u32, (w >> 48) as u32]
    }
}

struct Dense<'a>(&'a [[u32; 4]]);

impl Graph for Dense<'_> {
    #[inline]
    fn nb(&self, v: u32) -> [u32; 4] {
        self.0[v as usize]
    }
}

fn deg(l: [u32; 4]) -> u32 {
    l.iter().map(|&x| (x != 0) as u32).sum()
}

// Not a square grid (the reference panics on what reaches this).
#[cold]
fn bad() -> ! {
    #[cfg(target_arch = "wasm32")]
    core::arch::wasm32::unreachable();
    #[cfg(not(target_arch = "wasm32"))]
    panic!("not a square grid");
}

// The light after c coming from p along the boundary: c's first neighbour
// other than p with degree under 4.
fn along(g: &impl Graph, p: u32, c: u32) -> u32 {
    for x in g.nb(c) {
        if x != 0 && x != p && deg(g.nb(x)) < 4 {
            return x;
        }
    }
    bad()
}

// The light after c going straight on from p: the neighbour of c other
// than p that shares no neighbour with p but c (one to the side shares
// the fourth corner of a square).
fn straight(g: &impl Graph, p: u32, c: u32) -> u32 {
    let np = g.nb(p);
    'x: for x in g.nb(c) {
        if x == 0 || x == p {
            continue;
        }
        for y in g.nb(x) {
            if y != 0 && y != c && np.contains(&y) {
                continue 'x;
            }
        }
        return x;
    }
    bad()
}

// The middle light, from a corner; `nodes` bounds the side's length.
fn middle(g: &impl Graph, corner: u32, nodes: usize) -> u32 {
    let (mut p, mut c, mut side) = (0, corner, 0);
    loop {
        (p, c) = (c, along(g, p, c));
        side += 1;
        if deg(g.nb(c)) == 2 {
            break;
        }
        if side > nodes {
            bad();
        }
    }
    let half = side / 2;
    (p, c) = (0, corner);
    for _ in 0..half {
        (p, c) = (c, along(g, p, c));
    }
    let Some(&inner) = g.nb(c).iter().find(|&&x| x != 0 && deg(g.nb(x)) == 4) else { bad() };
    (p, c) = (c, inner);
    for _ in 1..half {
        (p, c) = (c, straight(g, p, c));
    }
    c
}

// ---- The general path: any IDs (up to u32), hashed to dense nodes 1..=n.

// For `len` bytes of text: the table lengths (nodes + 1, as node 0 is a
// dummy) and the hash table's size. Every number may be a new light, and
// so may every light of the fast table.
fn general_sizes(len: usize) -> (usize, usize) {
    let nodes = len / 2 + 1 + SLOTS;
    (nodes + 1, (2 * nodes).next_power_of_two())
}

struct General<'a> {
    // Hash table: an ID and its node (0: empty slot).
    keys: &'a mut [u32],
    vals: &'a mut [u32],
    adj: &'a mut [[u32; 4]],
    ids: &'a mut [u32],
    n: u32,
}

impl General<'_> {
    fn node(&mut self, id: u32) -> u32 {
        let mask = self.keys.len() - 1;
        let mut h = ((id as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 32) as usize & mask;
        loop {
            let v = self.vals[h];
            if v == 0 {
                self.n += 1;
                (self.keys[h], self.vals[h]) = (id, self.n);
                self.ids[self.n as usize] = id;
                return self.n;
            }
            if self.keys[h] == id {
                return v;
            }
            h = (h + 1) & mask;
        }
    }

    fn link(&mut self, a: u32, b: u32) {
        for (u, v) in [(a, b), (b, a)] {
            let l = &mut self.adj[u as usize];
            if !l.contains(&v) {
                if let Some(e) = l.iter_mut().find(|e| **e == 0) {
                    *e = v;
                }
            }
        }
    }
}

// The answer from the fast table t and the text after what it holds (from
// a line start), in zeroed tables of the sizes general_sizes gives.
fn general(text: &[u8], t: &[u64], keys: &mut [u32], vals: &mut [u32], adj: &mut [[u32; 4]], ids: &mut [u32]) -> u64 {
    let mut g = General { keys, vals, adj, ids, n: 0 };
    for (slot, &w) in t.iter().enumerate().skip(1) {
        if w != 0 {
            let a = g.node(slot as u32 - 1);
            for k in 0..4 {
                let b = (w >> (16 * k)) as u16 as u32;
                if b != 0 {
                    let b = g.node(b - 1);
                    g.link(a, b);
                }
            }
        }
    }
    // As in `lines`: a number followed by '-' is a line's light.
    let (mut cur, mut v, mut digits) = (0, 0u64, false);
    for (i, &c) in text.iter().enumerate() {
        if c.is_ascii_digit() {
            v = v.wrapping_mul(10).wrapping_add((c - b'0') as u64);
            digits = true;
        }
        if digits && (i + 1 == text.len() || !text[i + 1].is_ascii_digit()) {
            let x = g.node(v as u32);
            if text.get(i + 1) == Some(&b'-') {
                cur = x;
            } else {
                g.link(cur, x);
            }
            (v, digits) = (0, false);
        }
    }
    let n = g.n as usize;
    let Some(corner) = (1..=n).find(|&v| deg(g.adj[v]) == 2) else { bad() };
    let m = middle(&Dense(g.adj), corner as u32, n);
    g.ids[m as usize] as u64
}

#[cfg(not(target_os = "wasi"))]
fn main() {
    let input = aoc::input();
    // Reads of uneven sizes, so lines get split between them.
    const SIZES: [usize; 8] = [4000, 1, 7, 100, 64, 63, 65, 3000];
    const CAP: usize = 4096 - 172 - PAD;
    let pos = core::cell::Cell::new(0);
    let mut k = 0;
    let mut mem = vec![0u8; 8 + CAP + PAD];
    let mut t = vec![0u64; SLOTS];
    let mut vals = [0u16; 64];
    let answer = unsafe {
        solve(
            mem.as_mut_ptr().add(8),
            CAP,
            t.as_mut_ptr(),
            vals.as_mut_ptr(),
            |p, len| {
                let n = len.min(SIZES[k % SIZES.len()]).min(input.len() - pos.get());
                k += 1;
                core::ptr::copy_nonoverlapping(input[pos.get()..].as_ptr(), p, n);
                pos.set(pos.get() + n);
                n
            },
            |b, n, t| {
                let mut text: Vec<u8> = core::slice::from_raw_parts(b, n).to_vec();
                text.extend_from_slice(&input[pos.get()..]);
                let (nodes, cap) = general_sizes(text.len());
                general(
                    &text,
                    core::slice::from_raw_parts(t, SLOTS),
                    &mut vec![0; cap],
                    &mut vec![0; cap],
                    &mut vec![[0; 4]; nodes],
                    &mut vec![0; nodes],
                )
            },
        )
    };
    aoc::answer(answer);
}

#[cfg(target_os = "wasi")]
mod wasi {
    use super::{PAD, SLOTS, general, general_sizes, solve};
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

    // The read buffer: the rest of State's page.
    const BUF: usize = 4096 - 172;

    // All state but the table in one page-aligned static, the read buffer
    // last, so a normal run touches this page and the table's pages in
    // use. Fresh memory is zero: no data segment. `pre` stays zero: the
    // non-digits `decode` may read before the buffer.
    #[repr(C, align(4096))]
    struct State {
        iov: Iovec,
        nio: usize,
        // The answer's digits: u64::MAX has 20, plus the newline.
        out: [u8; 24],
        vals: [u16; 64],
        pre: [u8; 8],
        buf: [u8; BUF],
    }
    const _: () = assert!(core::mem::size_of::<State>() == 4096);
    static mut ST: State =
        State { iov: Iovec { buf: core::ptr::null(), len: 0 }, nio: 0, out: [0; 24], vals: [0; 64], pre: [0; 8], buf: [0; BUF] };

    #[repr(C, align(4096))]
    struct Table([u64; SLOTS]);
    static mut T: Table = Table([0; SLOTS]);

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
    fn reach(end: usize) {
        let have = memory_size(0) * PAGE;
        if end > have && memory_grow(0, (end - have).div_ceil(PAGE)) == usize::MAX {
            unreachable();
        }
    }

    // The general path: buf[..n] and the rest of the input go past the
    // statics (memory grown as it fills), then its tables. Rare, so it may
    // touch pages freely.
    #[inline(never)]
    fn rest(buf: *const u8, n: usize, t: *const u64) -> u64 {
        // Nothing lives from __heap_base on: the pointer is made from the
        // plain address (exposed provenance), as for any memory Rust didn't
        // allocate. Memory there is still zero.
        let base = (&raw const __heap_base).expose_provenance();
        let big: *mut u8 = core::ptr::with_exposed_provenance_mut(base);
        reach(base + n);
        // SAFETY: big[..n] exists now and is no static; buf is ST.buf.
        unsafe { core::ptr::copy_nonoverlapping(buf, big, n) };
        let mut len = n;
        loop {
            if len > CAP {
                unreachable();
            }
            reach(base + len + 1);
            let room = memory_size(0) * PAGE - (base + len);
            // SAFETY: big[len..len + room] is inside memory, past the statics.
            let got = syscall(fd_read, 0, unsafe { big.add(len) }, room.min(CAP + 1 - len));
            if got == 0 {
                break;
            }
            len += got;
        }
        let (nodes, cap) = general_sizes(len);
        let at = |off: usize| (base + off + 15) & !15;
        let keys = at(len);
        let vals = at(keys - base + 4 * cap);
        let adj = at(vals - base + 4 * cap);
        let ids = at(adj - base + 16 * nodes);
        reach(ids + 4 * nodes);
        // SAFETY: all inside memory, past the text, disjoint, zero (never
        // written before), aligned.
        unsafe {
            use core::slice::{from_raw_parts, from_raw_parts_mut};
            let p = |a: usize| core::ptr::with_exposed_provenance_mut::<u8>(a);
            general(
                from_raw_parts(big, len),
                from_raw_parts(t, SLOTS),
                from_raw_parts_mut(p(keys).cast(), cap),
                from_raw_parts_mut(p(vals).cast(), cap),
                from_raw_parts_mut(p(adj).cast(), nodes),
                from_raw_parts_mut(p(ids).cast(), nodes),
            )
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
        let t = (&raw mut T).cast::<u64>();
        let answer_ = unsafe {
            solve(
                buf,
                BUF - PAD,
                t,
                (&raw mut ST.vals).cast(),
                |p, len| {
                    let n = syscall(fd_read, 0, p, len);
                    if n > len {
                        unreachable();
                    }
                    n
                },
                rest,
            )
        };
        answer(answer_);
    }
}
