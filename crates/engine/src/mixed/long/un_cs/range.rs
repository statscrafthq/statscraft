//! Try ordinary arithmetic first. If an operation runs out of exponent range,
//! replay the same sweep with a binary exponent on every scalar.

use super::{Scaled, scale, scaled_sum};
use std::ops::{Add, Div, Mul, Sub};

pub(super) trait Scalar:
    Copy + From<f64> + Add<Output = Self> + Sub<Output = Self> + Mul<Output = Self> + Div<Output = Self>
{
    fn shifted(x: f64, shift: i32) -> Self;
    fn scaled(self) -> Scaled;
    fn is_zero(self) -> bool;
    fn abs(self) -> Self;
    fn lost(self, magnitude: Self) -> bool;
    // Refine when cancellation costs at least half the mantissa. A result can
    // still be nonzero after losing the bits needed by a later subtraction.
    fn check(self, magnitude: Self, refine: &mut bool) -> Self {
        *refine |= !magnitude.is_zero() && self.lost(magnitude);
        self
    }
    fn combine(self, y: Self, refine: &mut bool) -> Self {
        (self + y).check(self.abs() + y.abs(), refine)
    }
    fn split(self, y: Self) -> [Self; 2];
    fn total(values: impl Iterator<Item = Self>) -> Self;
    fn log(self) -> f64;
    fn compact(
        _terms: impl Iterator<Item = (Self, Self)>,
        _local: &Sum<Self>,
        _common: &Sum<Self>,
    ) -> Option<Self> {
        None
    }
}

// A nonfinite result signals the caller to replay. It never decides positivity.
#[derive(Clone, Copy)]
pub(super) struct Fast(pub(super) f64);

impl Fast {
    fn checked(x: f64, zero: bool) -> Self {
        if x.abs() >= f64::MIN_POSITIVE || zero {
            Self(x)
        } else {
            Self(f64::NAN)
        }
    }
}

impl From<f64> for Fast {
    fn from(x: f64) -> Self {
        Self(x)
    }
}

impl Add for Fast {
    type Output = Self;
    fn add(self, y: Self) -> Self {
        Self(self.0 + y.0)
    }
}

impl Sub for Fast {
    type Output = Self;
    fn sub(self, y: Self) -> Self {
        Self(self.0 - y.0)
    }
}

impl Mul for Fast {
    type Output = Self;
    fn mul(self, y: Self) -> Self {
        Self::checked(self.0 * y.0, self.0 == 0.0 || y.0 == 0.0)
    }
}

impl Div for Fast {
    type Output = Self;
    fn div(self, y: Self) -> Self {
        Self::checked(self.0 / y.0, self.0 == 0.0)
    }
}

// A pair is usually enough. Track discarded bits so cancellation can trigger
// a full expansion for just this output.
#[derive(Default)]
struct Pair {
    high: f64,
    low: f64,
    lost: f64,
}

impl Pair {
    fn add(&mut self, x: f64) {
        let (high, error) = two_sum(self.high, x);
        let (low, lost) = two_sum(self.low, error);
        self.high = high;
        self.low = low;
        self.lost += lost.abs();
    }

    fn product(&mut self, x: Fast, y: Fast) {
        let [high, low] = x.split(y);
        self.add(high.0);
        self.add(low.0);
    }
}

impl Scalar for Fast {
    fn abs(self) -> Self {
        Self(self.0.abs())
    }
    fn lost(self, magnitude: Self) -> bool {
        self.0.abs() <= magnitude.0 * f64::EPSILON.sqrt()
    }

    fn compact(
        terms: impl Iterator<Item = (Self, Self)>,
        local: &Sum<Self>,
        common: &Sum<Self>,
    ) -> Option<Self> {
        let mut here = Pair::default();
        for (u, x) in terms {
            here.product(u, x);
        }
        let mut y = Pair::default();
        for &v in &local.0 {
            y.product(v, Self(here.high));
            y.product(v, Self(here.low));
            y.lost += v.0.abs() * here.lost;
        }
        for &x in &common.0 {
            y.add(x.0);
        }
        let value = y.high + y.low;
        (value.abs() + y.lost == value.abs()).then_some(Self(value))
    }

    fn is_zero(self) -> bool {
        self.0 == 0.0
    }
    fn split(self, y: Self) -> [Self; 2] {
        let high = self.0 * y.0;
        // The last bit of an exact product can be two mantissas below its leading bit.
        if high.abs() < f64::MIN_POSITIVE / (f64::EPSILON * f64::EPSILON)
            && !self.is_zero()
            && !y.is_zero()
        {
            return [Self(f64::NAN), Self(0.0)];
        }
        [Self(high), Self(self.0.mul_add(y.0, -high))]
    }
    fn shifted(x: f64, shift: i32) -> Self {
        Self::checked(scale(x, shift), x == 0.0)
    }
    fn scaled(self) -> Scaled {
        Scaled::new(self.0)
    }
    fn total(values: impl Iterator<Item = Self>) -> Self {
        Self(scaled_sum(values.map(|x| x.0)))
    }
    fn log(self) -> f64 {
        self.0.ln()
    }
}

impl From<f64> for Scaled {
    fn from(x: f64) -> Self {
        Self::shifted(x, 0)
    }
}

impl Add for Scaled {
    type Output = Self;
    fn add(self, y: Self) -> Self {
        let Self(x, e) = self.plus(y);
        Self::shifted(x, e)
    }
}

impl Sub for Scaled {
    type Output = Self;
    fn sub(self, y: Self) -> Self {
        self + Self(-y.0, y.1)
    }
}

impl Mul for Scaled {
    type Output = Self;
    fn mul(self, y: Self) -> Self {
        Self::shifted(self.0 * y.0, self.1 + y.1)
    }
}

impl Div for Scaled {
    type Output = Self;
    fn div(self, y: Self) -> Self {
        Self::shifted(self.0 / y.0, self.1 - y.1)
    }
}

impl Scalar for Scaled {
    fn abs(self) -> Self {
        Self(self.0.abs(), self.1)
    }
    fn lost(self, magnitude: Self) -> bool {
        self.value(-magnitude.1).abs() <= magnitude.0 * f64::EPSILON.sqrt()
    }

    fn is_zero(self) -> bool {
        self.0 == 0.0
    }
    fn split(self, y: Self) -> [Self; 2] {
        let high = self.0 * y.0;
        let low = self.0.mul_add(y.0, -high);
        [Self(high, self.1 + y.1), Self(low, self.1 + y.1)]
    }
    fn shifted(x: f64, shift: i32) -> Self {
        if x == 0.0 {
            return Self(0.0, 0);
        }
        let Self(v, e) = Self::new(x);
        Self(v, e + shift)
    }
    fn scaled(self) -> Scaled {
        self
    }
    fn total(values: impl Iterator<Item = Self>) -> Self {
        Self::parts(values)
            .into_iter()
            .fold(Self::from(0.0), |x, y| x + y)
    }
    fn log(self) -> f64 {
        let x = self.value(0);
        if x.is_normal() {
            x.ln()
        } else {
            self.0.ln() + f64::from(self.1) * std::f64::consts::LN_2
        }
    }
}

impl Scaled {
    // Both factors are in mantissa units, so the low product stays in range.
    pub(super) fn split_product(self, factor: f64) -> [Self; 2] {
        self.split(Self::new(factor))
    }

    pub(super) fn parts(values: impl Iterator<Item = Self>) -> Vec<Self> {
        let mut sum = Sum::new();
        for x in values {
            sum.add(x);
        }
        sum.0
    }
}

fn two_sum<T: Copy + Add<Output = T> + Sub<Output = T>>(x: T, y: T) -> (T, T) {
    let sum = x + y;
    let b = sum - x;
    (sum, (x - (sum - b)) + (y - b))
}

// Keep the low parts of both products and additions until all outcomes have contributed.
#[derive(Clone)]
pub(super) struct Sum<T>(pub(super) Vec<T>);

impl<T: Scalar> Sum<T> {
    pub(super) fn new() -> Self {
        Self(Vec::new())
    }
    pub(super) fn add(&mut self, mut x: T) {
        if x.is_zero() {
            return;
        }
        self.0.retain_mut(|y| {
            (x, *y) = two_sum(x, *y);
            !y.is_zero()
        });
        if !x.is_zero() {
            self.0.push(x);
        }
    }
    pub(super) fn product(&mut self, x: T, y: T) {
        let [hi, lo] = x.split(y);
        self.add(hi);
        self.add(lo);
    }
    pub(super) fn project(
        &mut self,
        terms: impl Iterator<Item = (T, T)>,
        shift: T,
        refine: &mut bool,
    ) -> T {
        self.0.clear();
        self.add(shift);
        let mut magnitude = shift.abs();
        for (x, y) in terms {
            let [hi, lo] = x.split(y);
            self.add(hi);
            self.add(lo);
            magnitude = magnitude + hi.abs();
        }
        self.value().check(magnitude, refine)
    }

    pub(super) fn value(&self) -> T {
        self.0.iter().copied().fold(T::from(0.0), |x, y| x + y)
    }
}
