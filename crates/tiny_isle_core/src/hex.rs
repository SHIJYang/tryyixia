//! Hex grid math and 2D positions on the ground plane.
//!
//! Layout: pointy-top hexes, axial coordinates `(q, r)`, neighbour centre
//! distance = 1.0 world unit. `x = q + r/2`, `z = (sqrt(3)/2) * r`.

use serde::{Deserialize, Serialize};
use std::ops::{Add, AddAssign, Mul, Sub, SubAssign};

/// Axial hex coordinate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Hex {
    /// Axial column.
    pub q: i32,
    /// Axial row.
    pub r: i32,
}

/// The six axial neighbour offsets, ordered counter-clockwise starting east.
pub const HEX_DIRS: [Hex; 6] = [
    Hex { q: 1, r: 0 },
    Hex { q: 1, r: -1 },
    Hex { q: 0, r: -1 },
    Hex { q: -1, r: 0 },
    Hex { q: -1, r: 1 },
    Hex { q: 0, r: 1 },
];

impl Hex {
    /// Creates a coordinate.
    #[must_use]
    pub const fn new(q: i32, r: i32) -> Self {
        Self { q, r }
    }

    /// Origin.
    pub const ZERO: Self = Self { q: 0, r: 0 };

    /// Position along one of the six straight directions at `steps` distance.
    #[must_use]
    pub fn along(dir: usize, steps: i32) -> Self {
        let d = HEX_DIRS[dir % 6];
        Self {
            q: d.q * steps,
            r: d.r * steps,
        }
    }

    /// Offsets this coordinate by another coordinate.
    #[must_use]
    pub fn offset(self, other: Self) -> Self {
        Self {
            q: self.q + other.q,
            r: self.r + other.r,
        }
    }

    /// Hex distance in steps.
    #[must_use]
    pub fn distance(self, other: Self) -> i32 {
        let dq = self.q - other.q;
        let dr = self.r - other.r;
        (dq.abs() + dr.abs() + (dq + dr).abs()) / 2
    }

    /// Ring radius (`max(|q|, |r|, |q + r|)`).
    #[must_use]
    pub fn length(self) -> i32 {
        self.q.abs().max(self.r.abs()).max((self.q + self.r).abs())
    }

    /// All six neighbours.
    #[must_use]
    pub fn neighbors(self) -> [Self; 6] {
        HEX_DIRS.map(|d| self.offset(d))
    }

    /// Ground-plane centre position.
    #[must_use]
    pub fn to_pos(self) -> Pos {
        Pos {
            x: self.q as f32 + self.r as f32 * 0.5,
            z: (self.r as f32) * 0.866_025_4,
        }
    }

    /// Rounds a fractional axial coordinate to the nearest hex.
    #[must_use]
    pub fn round(q: f32, r: f32) -> Self {
        let s = -q - r;
        let mut rq = q.round();
        let mut rr = r.round();
        let rs = s.round();
        let q_diff = (rq - q).abs();
        let r_diff = (rr - r).abs();
        let s_diff = (rs - s).abs();
        if q_diff > r_diff && q_diff > s_diff {
            rq = -rr - rs;
        } else if r_diff > s_diff {
            rr = -rq - rs;
        }
        Self {
            q: rq as i32,
            r: rr as i32,
        }
    }

    /// Converts a ground position back to the nearest hex.
    #[must_use]
    pub fn from_pos(pos: Pos) -> Self {
        let r = pos.z * (2.0 / 1.732_050_8);
        let q = pos.x - r * 0.5;
        Self::round(q, r)
    }
}

/// World position on the XZ ground plane (Y is height).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Pos {
    /// X world coordinate.
    pub x: f32,
    /// Z world coordinate.
    pub z: f32,
}

impl Pos {
    /// Creates a position.
    #[must_use]
    pub const fn new(x: f32, z: f32) -> Self {
        Self { x, z }
    }

    /// Zero position.
    pub const ZERO: Self = Self { x: 0.0, z: 0.0 };

    /// Vector length.
    #[must_use]
    pub fn length(self) -> f32 {
        (self.x * self.x + self.z * self.z).sqrt()
    }

    /// Distance to another point.
    #[must_use]
    pub fn distance(self, other: Self) -> f32 {
        (self - other).length()
    }

    /// Normalised vector (zero stays zero).
    #[must_use]
    pub fn normalized(self) -> Self {
        let len = self.length();
        if len > 1e-6 {
            self * (1.0 / len)
        } else {
            Self::ZERO
        }
    }

    /// Rotated 90 degrees in the ground plane.
    #[must_use]
    pub fn perp(self) -> Self {
        Self {
            x: -self.z,
            z: self.x,
        }
    }

    /// Linear interpolation.
    #[must_use]
    pub fn lerp(self, other: Self, t: f32) -> Self {
        self * (1.0 - t) + other * t
    }
}

impl Add for Pos {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self {
            x: self.x + rhs.x,
            z: self.z + rhs.z,
        }
    }
}

impl AddAssign for Pos {
    fn add_assign(&mut self, rhs: Self) {
        self.x += rhs.x;
        self.z += rhs.z;
    }
}

impl Sub for Pos {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self {
            x: self.x - rhs.x,
            z: self.z - rhs.z,
        }
    }
}

impl SubAssign for Pos {
    fn sub_assign(&mut self, rhs: Self) {
        self.x -= rhs.x;
        self.z -= rhs.z;
    }
}

impl Mul<f32> for Pos {
    type Output = Self;
    fn mul(self, rhs: f32) -> Self {
        Self {
            x: self.x * rhs,
            z: self.z * rhs,
        }
    }
}

impl Mul<Pos> for f32 {
    type Output = Pos;
    fn mul(self, rhs: Pos) -> Pos {
        Pos {
            x: self * rhs.x,
            z: self * rhs.z,
        }
    }
}

/// `smoothstep` easing.
#[must_use]
pub fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbor_distance_is_one() {
        assert_eq!(Hex::ZERO.distance(Hex::new(1, 0)), 1);
        assert_eq!(Hex::new(2, -1).distance(Hex::new(1, 1)), 2);
    }

    #[test]
    fn world_round_trip() {
        for q in -3..=3 {
            for r in -3..=3 {
                let h = Hex::new(q, r);
                let pos = h.to_pos();
                assert_eq!(Hex::from_pos(pos), h, "hex {h:?} pos {pos:?}");
            }
        }
    }

    #[test]
    fn neighbor_positions_are_unit_apart() {
        let p = Hex::ZERO.to_pos();
        for n in Hex::ZERO.neighbors() {
            let d = p.distance(n.to_pos());
            assert!((d - 1.0).abs() < 1e-4, "distance {d}");
        }
    }

    #[test]
    fn continuous_rounding_picks_nearest() {
        let a = Hex::new(1, 0);
        let b = Hex::new(0, 1);
        let mid = a.to_pos().lerp(b.to_pos(), 0.3);
        assert_eq!(Hex::from_pos(mid), a);
    }
}
