#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_07_part_1_ref"
edition = "2024"
[dependencies]
---

// Every statement is a linear equation on the locations' coordinates (x and
// y are separate systems with the same coefficients):
//   N is at X,Y            N = (X, Y)
//   N is DX,DY from M      N - M = (DX, DY)
//   N is between A and B   2N - A - B = 0
// Solved exactly over the rationals into reduced row echelon form. Traps on
// a line it can't read, an inconsistent system, a target that is missing or
// not uniquely determined, a non-integer answer, or i128 overflow.

use std::collections::{BTreeMap, HashMap};

const TARGET: &str = "SHOVEL";

fn gcd(mut a: i128, mut b: i128) -> i128 {
    (a, b) = (a.abs(), b.abs());
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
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
        let s = if den < 0 { -1 } else { 1 };
        Q { num: s * num / g, den: s * den / g }
    }
    fn int(n: i128) -> Q {
        Q { num: n, den: 1 }
    }
    fn add(self, o: Q) -> Q {
        let n = self.num.checked_mul(o.den).and_then(|a| o.num.checked_mul(self.den).and_then(|b| a.checked_add(b)));
        Q::new(n.expect("overflow"), self.den.checked_mul(o.den).expect("overflow"))
    }
    fn mul(self, o: Q) -> Q {
        Q::new(self.num.checked_mul(o.num).expect("overflow"), self.den.checked_mul(o.den).expect("overflow"))
    }
    fn neg(self) -> Q {
        Q { num: -self.num, den: self.den }
    }
    fn sub(self, o: Q) -> Q {
        self.add(o.neg())
    }
    fn div(self, o: Q) -> Q {
        assert!(o.num != 0);
        Q::new(self.num.checked_mul(o.den).expect("overflow"), self.den.checked_mul(o.num).expect("overflow"))
    }
}

// Coefficients by variable (no zeros) and the right-hand sides for x and y.
#[derive(Clone)]
struct Row {
    coef: BTreeMap<usize, Q>,
    rhs: [Q; 2],
}

impl Row {
    // self -= c * other
    fn sub_scaled(&mut self, c: Q, other: &Row) {
        for (&v, &a) in &other.coef {
            let x = self.coef.get(&v).copied().unwrap_or(ZERO).sub(c.mul(a));
            if x == ZERO {
                self.coef.remove(&v);
            } else {
                self.coef.insert(v, x);
            }
        }
        for k in 0..2 {
            self.rhs[k] = self.rhs[k].sub(c.mul(other.rhs[k]));
        }
    }
}

fn name(s: &str) -> &str {
    assert!(!s.is_empty() && s.bytes().all(|b| b.is_ascii_uppercase()), "bad name {s:?}");
    s
}

// An integer: "-"? digits, or with `signed` "+" or "-" then digits.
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
        let mut terms: Vec<(&str, i128)> = vec![(name(n), 1)];
        let rhs;
        if let Some(r) = rest.strip_prefix("at ") {
            let (x, y) = r.split_once(',').expect("bad line");
            rhs = [num(x, false), num(y, false)];
        } else if let Some(r) = rest.strip_prefix("between ") {
            let (a, b) = r.split_once(" and ").expect("bad line");
            terms = vec![(name(n), 2), (name(a), -1), (name(b), -1)];
            rhs = [0, 0];
        } else {
            let (d, m) = rest.split_once(" from ").expect("bad line");
            let (dx, dy) = d.split_once(',').expect("bad line");
            terms.push((name(m), -1));
            rhs = [num(dx, true), num(dy, true)];
        }
        let mut row = Row { coef: BTreeMap::new(), rhs: rhs.map(Q::int) };
        for (s, c) in terms {
            let k = ids.len();
            let v = *ids.entry(s).or_insert(k);
            let x = row.coef.get(&v).copied().unwrap_or(ZERO).add(Q::int(c));
            if x == ZERO {
                row.coef.remove(&v);
            } else {
                row.coef.insert(v, x);
            }
        }
        rows.push(row);
    }

    // Reduced row echelon form, one equation at a time: each pivot row has
    // its pivot with coefficient 1 and no other pivot variable.
    let mut pivots: BTreeMap<usize, Row> = BTreeMap::new();
    for mut row in rows {
        let present: Vec<usize> = row.coef.keys().copied().filter(|v| pivots.contains_key(v)).collect();
        for v in present {
            let c = row.coef[&v];
            row.sub_scaled(c, &pivots[&v]);
        }
        let Some((&p, &c)) = row.coef.iter().next() else {
            assert!(row.rhs == [ZERO, ZERO], "inconsistent");
            continue;
        };
        for x in row.coef.values_mut() {
            *x = x.div(c);
        }
        row.rhs = row.rhs.map(|x| x.div(c));
        for other in pivots.values_mut() {
            if let Some(&a) = other.coef.get(&p) {
                other.sub_scaled(a, &row);
            }
        }
        pivots.insert(p, row);
    }

    let t = *ids.get(TARGET).expect("no target");
    let row = pivots.get(&t).expect("target not determined");
    assert!(row.coef.len() == 1, "target not determined");
    let [x, y] = row.rhs;
    assert!(x.den == 1 && y.den == 1, "target not at integer coordinates");
    println!("{},{}", x.num, y.num);
}
