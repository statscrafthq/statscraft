//! Arithmetic in units of the smallest positive binary64 number.

use crate::correlations::{exponent, scale};
use num_bigint::{BigInt, Sign};

pub(crate) const UNIT: i32 = f64::MIN_EXP - f64::MANTISSA_DIGITS as i32;

pub(crate) fn parts(v: f64) -> (i128, usize) {
    let e = exponent(v) - 52;
    (scale(v, -e) as i128, (e - UNIT) as usize)
}

// Round the quotient once, including when its last bit is subnormal.
pub(crate) fn ratio(n: BigInt, d: &BigInt, shift: i32) -> f64 {
    if n == BigInt::ZERO {
        return 0.0;
    }
    let (a, b) = (n.magnitude(), d.magnitude());
    let e = a.bits() as i32 - b.bits() as i32;
    let below = (a << (-e).max(0) as usize) < (b << e.max(0) as usize);
    let unit = (shift + e - i32::from(below) - 52).max(UNIT);
    let a = a << (shift - unit).max(0) as usize;
    let b = b << (unit - shift).max(0) as usize;
    let q = &a / &b;
    let twice = (a - &q * &b) << 1usize;
    let round = twice > b || (twice == b && q.bit(0));
    let v = scale((u64::try_from(q).unwrap() + u64::from(round)) as f64, unit);
    if n.sign() == Sign::Minus { -v } else { v }
}
