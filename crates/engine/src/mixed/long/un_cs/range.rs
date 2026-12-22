//! Try ordinary arithmetic first. If an operation runs out of exponent range,
//! replay the same sweep with a binary exponent on every scalar.

use super::{Scaled, scale, scaled_sum};
use std::ops::{Add, Div, Mul, Sub};

pub(super) trait Scalar:
    Copy + From<f64> + Add<Output = Self> + Sub<Output = Self> + Mul<Output = Self> + Div<Output = Self>
{
    fn shifted(x: f64, shift: i32) -> Self;
    fn scaled(self) -> Scaled;
    fn total(values: impl Iterator<Item = Self>) -> Self;
    fn log(self) -> f64;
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

impl Scalar for Fast {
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
        let Self(y, e) = Self::new(factor);
        let high = self.0 * y;
        let low = self.0.mul_add(y, -high);
        [Self(high, self.1 + e), Self(low, self.1 + e)]
    }

    pub(super) fn parts(values: impl Iterator<Item = Self>) -> Vec<Self> {
        // TwoSum retains the low part of a pattern mean across exponent changes.
        let mut parts = Vec::<Self>::new();
        for mut x in values {
            parts.retain_mut(|y| {
                let sum = x + *y;
                let b = sum - x;
                *y = (x - (sum - b)) + (*y - b);
                x = sum;
                y.0 != 0.0
            });
            parts.push(x);
        }
        parts
    }
}
