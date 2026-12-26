//! The outline of an island: what kind of land a seed gives.
use crate::util::*;
use glam::{Vec2, vec2};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Shape { Broad, Long, Crescent, Twins, Ring, Highlands }

impl Shape {
    pub const ALL: [Shape; 6] = [Shape::Broad, Shape::Long, Shape::Crescent, Shape::Twins, Shape::Ring, Shape::Highlands];

    pub fn of(seed: u32) -> Shape {
        Self::ALL[(hash2(seed as i32, 977, 5) * 6.0) as usize % 6]
    }
    /// How it is described before anybody sets foot on it.
    pub fn title(self) -> &'static str {
        match self {
            Shape::Broad => "A broad green island",
            Shape::Long => "A long, narrow island",
            Shape::Crescent => "A crescent round a wide bay",
            Shape::Twins => "Two lands joined by a neck",
            Shape::Ring => "A ring round a lagoon",
            Shape::Highlands => "High mountains and deep valleys",
        }
    }
    /// Fewest and most villages, where there is room for them.
    pub fn villages(self) -> (usize, usize) {
        match self {
            Shape::Broad => (18, 22),
            Shape::Long => (12, 15),
            Shape::Crescent => (13, 17),
            Shape::Twins => (13, 17),
            Shape::Ring => (13, 17),
            Shape::Highlands => (14, 18),
        }
    }
}

pub struct Isle {
    pub shape: Shape,
    turn: Vec2,
    stretch: f32,
    lean: f32,
}

impl Isle {
    pub fn new(seed: u32) -> Isle {
        let r = |k| hash2(seed as i32, k, 31);
        Isle { shape: Shape::of(seed), turn: Vec2::from_angle(r(1) * std::f32::consts::TAU), stretch: r(2), lean: r(3) }
    }
    /// Above nought is land, and the more the further inland. `p` runs from -1 to 1 both ways.
    pub fn inland(&self, p: Vec2) -> f32 {
        let q = self.turn.rotate(p);
        let (s, l) = (self.stretch, self.lean);
        let line = |a: Vec2, b: Vec2| {
            let t = ((q - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
            (q - a.lerp(b, t)).length()
        };
        // Distance to an arc that opens towards +x, by half its opening.
        let arc = |r: f32, open: f32| {
            let a = q.y.atan2(q.x).abs();
            if a > open { (q.length() - r).abs() } else { (vec2(q.x, q.y.abs()) - Vec2::from_angle(open) * r).length() }
        };
        match self.shape {
            Shape::Broad => 0.80 - vec2(q.x * (0.94 + 0.1 * s), q.y * (1.08 + 0.2 * s)).length(),
            Shape::Highlands => 0.76 - vec2(q.x * (0.94 + 0.1 * s), q.y * (1.04 + 0.2 * s)).length(),
            Shape::Long => {
                // Bent a little, so that it is no sausage.
                let k = (l - 0.5) * 0.5;
                let d = line(vec2(-0.52, -k), vec2(0.0, k)).min(line(vec2(0.0, k), vec2(0.52, -k)));
                (0.33 + 0.05 * s - d) * 1.4
            }
            Shape::Crescent => (0.28 + 0.03 * s - arc(0.5, 0.95 + 0.35 * l)) * 1.5,
            Shape::Twins => {
                let (a, b) = (vec2(-0.45, 0.12 * (l - 0.5)), vec2(0.46, 0.3 * (s - 0.5)));
                let halves = (0.43 + 0.04 * l - (q - a).length()).max(0.42 + 0.04 * s - (q - b).length());
                halves.max(0.13 - line(a, b)) * 1.3
            }
            Shape::Ring => (0.25 + 0.02 * s - arc(0.55, 0.2)) * 1.6,
        }
    }
    /// Water that must stay open: the way into a lagoon. Nought or more where it does not matter.
    pub fn channel(&self, p: Vec2) -> f32 {
        let q = self.turn.rotate(p);
        if self.shape != Shape::Ring || q.x < 0.0 { 1.0 } else { (q.y.abs() - 0.075) * 1.6 }
    }
    /// Ground that must stay dry and wide enough for a road: the neck between two lands.
    pub fn neck(&self, p: Vec2) -> f32 {
        let q = self.turn.rotate(p);
        if self.shape != Shape::Twins || q.x.abs() > 0.4 { -1.0 } else { 0.09 - (q.y - (self.stretch - 0.5) * 0.15).abs() }
    }
}
