//! 原本 web/lib/worldbox/rng.ts の移植（シード付き乱数）。

/// mulberry32: シード付き疑似乱数。同じシード → 同じ列。
pub struct Rng {
    s: i32,
}

/// 原本 makeRng(seed)。
pub fn make_rng(seed: i64) -> Rng {
    Rng {
        s: (seed as u32) as i32,
    }
}

impl Rng {
    /// 次の乱数 [0, 1) を返す。
    pub fn next_f64(&mut self) -> f64 {
        self.s = self.s.wrapping_add(0x6d2b79f5);
        let mut t = (self.s ^ logical_shr(self.s, 15)).wrapping_mul(1 | self.s);
        t = (t.wrapping_add((t ^ logical_shr(t, 7)).wrapping_mul(61 | t))) ^ t;
        (((t ^ logical_shr(t, 14)) as u32) as f64) / 4_294_967_296.0
    }
}

/// JS の `>>>`（符号なし右シフト）。
fn logical_shr(v: i32, n: u32) -> i32 {
    ((v as u32) >> n) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_sequence() {
        let mut a = make_rng(42);
        let mut b = make_rng(42);
        for _ in 0..16 {
            let v = a.next_f64();
            assert_eq!(v, b.next_f64());
            assert!((0.0..1.0).contains(&v));
        }
    }
}
