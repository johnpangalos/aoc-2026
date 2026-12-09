#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_07_part_1_ref"
edition = "2024"
[dependencies]
---

// Every statement is a linear equation on the locations (x and y are two
// systems with the same coefficients):
//   N is at X,Y            N = (X, Y)
//   N is DX,DY from M      N - M = (DX, DY)
//   N is between A and B   2N - A - B = 0
// Solved exactly over the rationals (i128, overflow traps). Rows go into
// echelon form, each keyed by its lowest variable; the target's row is
// then reduced by the rows below it. Traps on a line it can't read, an
// inconsistent system, a target that is missing or not uniquely
// determined, or a target that isn't at integer coordinates.

use std::collections::HashMap;

const TARGET: &str = "SHOVEL";

fn gcd(mut a: i128, mut b: i128) -> i128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a.abs()
}

// A rational in lowest terms, den > 0.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Q {
    num: i128,
    den: i128,
}

const ZERO: Q = Q { num: 0, den: 1 };

impl Q {
    fn new(num: i128, den: i128) -> Q {
        assert!(den != 0);
        let g = gcd(num, den);
        let (num, den) = (num / g, den / g);
        if den < 0 { Q { num: num.checked_neg().unwrap(), den: -den } } else { Q { num, den } }
    }
    fn int(n: i128) -> Q {
        Q { num: n, den: 1 }
    }
    fn add(self, o: Q) -> Q {
        let g = gcd(self.den, o.den);
        let (a, b) = (self.den / g, o.den / g);
        let n = self.num.checked_mul(b).unwrap().checked_add(o.num.checked_mul(a).unwrap()).unwrap();
        Q::new(n, self.den.checked_mul(b).unwrap())
    }
    fn mul(self, o: Q) -> Q {
        let g1 = gcd(self.num, o.den).max(1);
        let g2 = gcd(o.num, self.den).max(1);
        Q::new(
            (self.num / g1).checked_mul(o.num / g2).unwrap(),
            (self.den / g2).checked_mul(o.den / g1).unwrap(),
        )
    }
    fn sub(self, o: Q) -> Q {
        self.add(Q { num: o.num.checked_neg().unwrap(), den: o.den })
    }
    fn div(self, o: Q) -> Q {
        assert!(o.num != 0);
        self.mul(Q::new(o.den, o.num))
    }
}

// Sparse coefficients sorted by variable (no zeros), and the right-hand
// sides for x and y.
#[derive(Clone, Debug)]
struct Row {
    coef: Vec<(usize, Q)>,
    rhs: [Q; 2],
}

impl Row {
    // self - c * other
    fn sub_scaled(&self, c: Q, other: &Row) -> Row {
        let (a, b) = (&self.coef, &other.coef);
        let mut coef = Vec::with_capacity(a.len() + b.len());
        let (mut i, mut j) = (0, 0);
        while i < a.len() || j < b.len() {
            let x = if j == b.len() || (i < a.len() && a[i].0 < b[j].0) {
                i += 1;
                a[i - 1]
            } else if i == a.len() || b[j].0 < a[i].0 {
                j += 1;
                (b[j - 1].0, ZERO.sub(c.mul(b[j - 1].1)))
            } else {
                i += 1;
                j += 1;
                (a[i - 1].0, a[i - 1].1.sub(c.mul(b[j - 1].1)))
            };
            if x.1 != ZERO {
                coef.push(x);
            }
        }
        Row { coef, rhs: [0, 1].map(|k| self.rhs[k].sub(c.mul(other.rhs[k]))) }
    }
}

fn name(s: &str) -> &str {
    assert!(!s.is_empty() && s.bytes().all(|b| b.is_ascii_uppercase()), "bad name {s:?}");
    s
}

// An integer: "-"? digits, or with `signed` "+" or "-" then digits; i64.
fn num(s: &str, signed: bool) -> i128 {
    let digits = if signed { s.strip_prefix(['+', '-']).expect("no sign") } else { s.strip_prefix('-').unwrap_or(s) };
    assert!(!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()), "bad number {s:?}");
    s.parse::<i64>().expect("number out of range") as i128
}

fn main() {
    let input = std::io::read_to_string(std::io::stdin()).unwrap();
    let mut ids: HashMap<&str, usize> = HashMap::new();
    let mut rows: Vec<Row> = Vec::new();
    for line in input.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if line.is_empty() {
            continue;
        }
        let (n, rest) = line.split_once(" is ").expect("bad line");
        let terms: Vec<(&str, i128)>;
        let rhs;
        if let Some(r) = rest.strip_prefix("at ") {
            let (x, y) = r.split_once(',').expect("bad line");
            terms = vec![(name(n), 1)];
            rhs = [num(x, false), num(y, false)];
        } else if let Some(r) = rest.strip_prefix("between ") {
            let (a, b) = r.split_once(" and ").expect("bad line");
            terms = vec![(name(n), 2), (name(a), -1), (name(b), -1)];
            rhs = [0, 0];
        } else {
            let (d, m) = rest.split_once(" from ").expect("bad line");
            let (dx, dy) = d.split_once(',').expect("bad line");
            terms = vec![(name(n), 1), (name(m), -1)];
            rhs = [num(dx, true), num(dy, true)];
        }
        let mut coef: Vec<(usize, Q)> = Vec::new();
        for (s, c) in terms {
            let k = ids.len();
            let v = *ids.entry(s).or_insert(k);
            match coef.iter_mut().find(|e| e.0 == v) {
                Some(e) => e.1 = e.1.add(Q::int(c)),
                None => coef.push((v, Q::int(c))),
            }
        }
        coef.retain(|e| e.1 != ZERO);
        coef.sort_by_key(|e| e.0);
        rows.push(Row { coef, rhs: rhs.map(Q::int) });
    }

    // Echelon form: piv[v] is the row whose lowest variable is v, scaled so
    // that its coefficient is 1. A new row loses its lowest variable to that
    // variable's row (adding only higher ones) until its lowest variable has
    // no row yet, or nothing is left (then it must read 0 = 0).
    let n = ids.len();
    let mut piv: Vec<Option<Row>> = vec![None; n];
    for mut row in rows {
        loop {
            let Some(&(v, c)) = row.coef.first() else {
                assert!(row.rhs == [ZERO, ZERO], "inconsistent");
                break;
            };
            match &piv[v] {
                Some(p) => row = row.sub_scaled(c, p),
                None => {
                    let inv = Q::int(1).div(c);
                    row.coef.iter_mut().for_each(|e| e.1 = e.1.mul(inv));
                    row.rhs = row.rhs.map(|x| x.mul(inv));
                    piv[v] = Some(row);
                    break;
                }
            }
        }
    }

    // Reduce the target's row: every higher variable with a row of its own
    // is replaced by that row, itself reduced first (iteratively, deepest
    // first). The target is determined iff nothing but itself is left.
    let t = *ids.get(TARGET).expect("no target");
    assert!(piv[t].is_some(), "target not determined");
    let mut done = vec![false; n];
    let mut stack = vec![t];
    while let Some(&v) = stack.last() {
        let row = piv[v].as_ref().unwrap();
        let pending: Vec<usize> = row.coef[1..].iter().map(|e| e.0).filter(|&q| piv[q].is_some() && !done[q]).collect();
        if !pending.is_empty() {
            stack.extend(pending);
            continue;
        }
        stack.pop();
        if done[v] {
            continue;
        }
        let mut row = row.clone();
        let deps: Vec<(usize, Q)> = row.coef[1..].iter().copied().filter(|e| piv[e.0].is_some()).collect();
        for (q, c) in deps {
            row = row.sub_scaled(c, piv[q].as_ref().unwrap());
        }
        piv[v] = Some(row);
        done[v] = true;
    }
    let row = piv[t].as_ref().unwrap();
    assert!(row.coef.len() == 1, "target not determined");
    let [x, y] = row.rhs;
    assert!(x.den == 1 && y.den == 1, "target not at integer coordinates");
    println!("{},{}", x.num, y.num);
}
