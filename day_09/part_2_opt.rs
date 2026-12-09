#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_09_part_2"
edition = "2024"
---
#![cfg_attr(target_os = "wasi", no_std, no_main)]

#[cfg(not(target_os = "wasi"))]
#[path = "../aoc.rs"]
mod aoc;

// Part 2: the single-loop rule (see `join`) on top of part 1.
const LOOP: bool = true;

// The board is worked on in place, one state byte per input byte: bits
// 0-3 are the directions (up, right, down, left) a tile is known to
// connect to, bits 4-7 those it is known not to. Obstructions and the
// newlines (and the virtual rows above and below) are 0xf0. Both ends of
// a connection always agree, so a damaged tile's unknown sides always face
// damaged tiles.
//
// Part 1's deduction is then: a damaged tile with two known connections
// can't have more, and one with two known non-connections must connect to
// the other two. Tiles that become determined go on a stack; each sets its
// unknown sides, which may determine its neighbours. A tile with three of
// either is a contradiction, as is a trace facing an obstruction, the edge
// or a trace that doesn't connect back: the reference rejects those
// boards, and this traps.

const U: u8 = 1;
const R: u8 = 2;
const D: u8 = 4;
const L: u8 = 8;
const WALL: u8 = 0xf0;

#[cold]
fn bad() -> ! {
    #[cfg(target_arch = "wasm32")]
    core::arch::wasm32::unreachable();
    #[cfg(not(target_arch = "wasm32"))]
    panic!("invalid board");
}

// The state of an input byte before deduction; None for a bad byte.
#[inline(always)]
fn code(c: u8) -> Option<u8> {
    let m = match c {
        b'.' => return Some(0),
        b'#' => return Some(WALL),
        b'|' => U | D,
        b'-' => L | R,
        b'F' => D | R,
        b'7' => D | L,
        b'L' => U | R,
        b'J' => U | L,
        _ => return None,
    };
    Some(m | (!m & 15) << 4)
}

// Base print times by connection mask, 4 bits each.
const BASE: u64 = 2 << 20 | 3 << 40 | 5 << 24 | 7 << 48 | 11 << 12 | 13 << 36;

struct Board {
    s: *mut u8,
    stride: usize,
    stack: *mut u32,
    sp: usize,
    // Part 2: for a tile at one end of a piece of trace, 1 + the tile at
    // the other end (0 for a tile on its own).
    oe: *mut u32,
    edges: usize,
    cells: usize,
}

impl Board {
    #[inline(always)]
    fn nb(&self, i: usize, d: u8) -> usize {
        match d {
            U => i - self.stride,
            R => i + 1,
            D => i + self.stride,
            _ => i - 1,
        }
    }

    #[inline(always)]
    unsafe fn push(&mut self, i: usize) {
        unsafe { *self.stack.add(self.sp) = i as u32 };
        self.sp += 1;
    }

    // Sets the side d of tile i (and the matching side of its neighbour)
    // to a connection or not.
    #[inline(always)]
    unsafe fn set(&mut self, i: usize, d: u8, yes: bool) {
        unsafe {
            let si = *self.s.add(i);
            if (si | si >> 4) & d != 0 {
                // Known already (part 2's loop rule may have set it).
                if (si & d != 0) != yes {
                    bad();
                }
                return;
            }
            let j = self.nb(i, d);
            let od = (d << 2 | d >> 2) & 15;
            *self.s.add(i) = si | if yes { d } else { d << 4 };
            let sj = *self.s.add(j) | if yes { od } else { od << 4 };
            *self.s.add(j) = sj;
            let n = if yes { (sj & 15).count_ones() } else { (sj >> 4).count_ones() };
            if n > 2 {
                bad();
            }
            if n == 2 && (sj | sj >> 4) & 15 != 15 {
                self.push(j);
            }
            if LOOP && yes {
                self.join(i, j);
            }
        }
    }

    // Part 2: tiles i and j now connect. Their pieces of trace are paths;
    // joining the ends of one path makes a loop, which must be the one
    // through every tile. Otherwise the new path's two ends can't connect
    // to each other (unless that closes the full loop): if they are
    // neighbours, that side is set to no connection.
    #[inline(always)]
    unsafe fn join(&mut self, i: usize, j: usize) {
        unsafe {
            let end = |x: usize| match *self.oe.add(x) {
                0 => x,
                e => e as usize - 1,
            };
            let (a, b) = (end(i), end(j));
            self.edges += 1;
            if a == j {
                if self.edges != self.cells {
                    bad();
                }
                return;
            }
            *self.oe.add(a) = b as u32 + 1;
            *self.oe.add(b) = a as u32 + 1;
            if self.edges + 1 != self.cells {
                let d = if b == a + 1 {
                    R
                } else if a == b + 1 {
                    L
                } else if b == a + self.stride {
                    D
                } else if a == b + self.stride {
                    U
                } else {
                    return;
                };
                let sa = *self.s.add(a);
                if (sa | sa >> 4) & d == 0 {
                    self.set(a, d, false);
                }
            }
        }
    }

    // Sets the unknown sides of tile i if it is determined.
    #[inline(always)]
    unsafe fn settle(&mut self, i: usize) {
        unsafe {
            let s = *self.s.add(i);
            let unk = !(s | s >> 4) & 15;
            if unk == 0 {
                return;
            }
            let yes = if (s & 15).count_ones() == 2 {
                false
            } else if (s >> 4).count_ones() == 2 {
                true
            } else {
                return;
            };
            for d in [U, R, D, L] {
                if unk & d != 0 {
                    self.set(i, d, yes);
                }
            }
        }
    }
}

// The answer for the board in s[..len] (stdin, '\r's before '\n's
// removed); s[len] writable.
//
// SAFETY: s[..=len] writable; stack and (part 2) oe have room for 2 * len
// and len + 1 entries; oe zero.
unsafe fn solve(s: *mut u8, len: usize, stack: *mut u32, oe: *mut u32) -> u64 {
    unsafe {
        if len == 0 {
            return 0;
        }
        let mut w = 0;
        while w < len && *s.add(w) != b'\n' {
            w += 1;
        }
        let stride = w + 1;
        // Every line w bytes and a '\n', but the last one's is optional.
        let n = len + (*s.add(len - 1) != b'\n') as usize;
        if n % stride != 0 {
            bad();
        }
        let h = n / stride;
        *s.add(len) = b'\n';
        // Pass 1: bytes to states; count the tiles that aren't obstructions.
        let mut cells = 0;
        for r in 0..h {
            for c in 0..stride {
                let i = r * stride + c;
                let ch = *s.add(i);
                let st = if c == w {
                    if ch != b'\n' {
                        bad();
                    }
                    WALL
                } else {
                    match code(ch) {
                        Some(x) => x,
                        None => bad(),
                    }
                };
                cells += (st != WALL) as usize;
                *s.add(i) = st;
            }
        }
        // Pass 2: each tile takes what its neighbours know about the sides
        // between them (a trace facing an obstruction, the edge or a trace
        // that doesn't connect back gets both bits: a contradiction). A
        // damaged neighbour's side facing a tile is still unknown, or (if
        // processed already) what the tile itself says.
        let mut b = Board { s, stride, stack, sp: 0, oe, edges: 0, cells };
        for r in 0..h {
            for c in 0..w {
                let i = r * stride + c;
                let old = *s.add(i);
                if old == WALL {
                    continue;
                }
                let up = if r == 0 { WALL } else { *s.add(i - stride) };
                let dn = if r + 1 == h { WALL } else { *s.add(i + stride) };
                let lf = if i == 0 { WALL } else { *s.add(i - 1) };
                let rt = *s.add(i + 1);
                let st = old | (up >> 2 & 0x11) | (dn << 2 & 0x44) | (lf << 2 & 0x88) | (rt >> 2 & 0x22);
                if st & st >> 4 != 0 || (st & 15).count_ones() > 2 || (st >> 4).count_ones() > 2 {
                    bad();
                }
                *s.add(i) = st;
                if (st | st >> 4) & 15 != 15 && ((st & 15).count_ones() == 2 || (st >> 4).count_ones() == 2) {
                    b.push(i);
                }
            }
        }
        if LOOP {
            for r in 0..h {
                for c in 0..w {
                    let i = r * stride + c;
                    let st = *s.add(i);
                    if st != WALL {
                        if st & R != 0 {
                            b.join(i, i + 1);
                        }
                        if st & D != 0 {
                            b.join(i, i + stride);
                        }
                    }
                }
            }
        }
        while b.sp > 0 {
            b.sp -= 1;
            let i = *b.stack.add(b.sp) as usize;
            b.settle(i);
        }
        let mut sum = 0u64;
        for r in 0..h {
            for c in 0..w {
                let st = *s.add(r * stride + c);
                if (st & 15).count_ones() == 2 {
                    sum += (BASE >> (4 * (st & 15)) & 15) * (1 + r as u64 + 1000 * c as u64);
                }
            }
        }
        sum
    }
}

// Removes each '\r' before a '\n' from buf[..len]; returns the new length.
// Any other '\r' is left (and rejected later).
fn strip_cr(buf: &mut [u8]) -> usize {
    let len = buf.len();
    let mut o = 0;
    for i in 0..len {
        let c = buf[i];
        if !(c == b'\r' && i + 1 < len && buf[i + 1] == b'\n') {
            buf[o] = c;
            o += 1;
        }
    }
    o
}

#[cfg(not(target_os = "wasi"))]
fn main() {
    let input = aoc::input();
    let mut s = input.to_vec();
    let len = strip_cr(&mut s);
    s.truncate(len);
    s.push(0);
    let mut stack = vec![0u32; 2 * len + 1];
    let mut oe = vec![0u32; len + 1];
    let answer = unsafe { solve(s.as_mut_ptr(), len, stack.as_mut_ptr(), oe.as_mut_ptr()) };
    if std::env::var_os("SHOW").is_some() {
        let m: String = s[..len].iter().map(|&x| match x & 15 { 5 => '|', 10 => '-', 6 => 'F', 12 => '7', 3 => 'L', 9 => 'J', _ => if x == 0xf0 { '#' } else { '.' } }).collect();
        eprintln!("{}", m.replace("#\n", "\n"));
        for l in s[..len].split(|&x| x == 0xf0) { let _ = l; }
    }
    aoc::answer(answer);
}
