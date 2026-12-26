//! Every model in the game is built here from simple shapes; there are no art files.
use crate::util::*;
use bytemuck::{Pod, Zeroable};
use glam::{Mat3, Quat, Vec3, vec3};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Vert {
    pub p: [f32; 3],
    pub n: [i8; 4],
    pub c: [u8; 4],
    pub k: [u8; 4], // part, material, position on a twig
}

// Parts: which bit of the skeleton a vertex belongs to.
const BODY: u8 = 0;
const LEG_L: u8 = 1;
const LEG_R: u8 = 2;
const ARM_L: u8 = 3;
const ARM_R: u8 = 4;
const HEAD: u8 = 5;
const LEAF: u8 = 6;
const SAIL: u8 = 7;
const FLAG: u8 = 8;
const Q_FL: u8 = 10;
const Q_FR: u8 = 11;
const Q_BL: u8 = 12;
const Q_BR: u8 = 13;
const Q_HEAD: u8 = 14;
const WING_L: u8 = 15;
const WING_R: u8 = 16;
const B_LEG: u8 = 17; // birds: tucked away in the air and on the water
const B_HEAD: u8 = 18;
const SWIM: u8 = 19; // bends with the stroke; these models are one long
// Materials: where the colour comes from.
const OWN: u8 = 0;
const C1: u8 = 1;
const C2: u8 = 2;
const SKIN: u8 = 3;
const C3: u8 = 3; // the same slot, for animals
const HAIR: u8 = 4;
const FOLIAGE: u8 = 5;
const GLOW: u8 = 6;
const NEEDLE: u8 = 7;
const CROP: u8 = 8;
const SPRAY: u8 = 9; // a twig of leaves, cut out by the shader
const NEEDLES: u8 = 10;
const SPRIGS: u8 = 11; // four twigs on one card, for trees further off

macro_rules! models {
    ($($n:ident),* $(,)?) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        #[repr(usize)]
        pub enum M { $($n),* }
        impl M { pub const ALL: &'static [M] = &[$(M::$n),*]; }
    };
}
models!(
    Man, Woman, Beard, StrawHat, Hood, Helmet, Cape, Tabard, Axe, Hoe, Rod, Crook, Spear, Bow, Hammer, Shield, Banner,
    Sheaf, LogLoad, Basket, Sack, Cart, Boat, Horse, Sheep, Deer, Bird, Pine, Oak, Birch, PineFar, OakFar, BirchFar,
    Stump, Cottage, Longhouse, Tall, Hall, Smithy, Barn, Mill, Sails, Well, Jetty, Stall, Scaffold, Bridge, Bonfire,
    Grave, Fence, Tent, Bench, Crop, Stook, Rock, Pole,
    OakTiny, BirchTiny, Bush,
    Hind, Boar, Fox, Wolf, Bear, Hare, Hen, Duck, Heron, Eagle, Gull, Fish, Seal, Dolphin, Whale, Arrow,
    Sword, Pick, Plough, Rack, RackBow, RackSword, Mine, Rubble, Wall, Pier, Tower, Gate, Leaf, Monument, Statue
);

#[derive(Default)]
pub struct B {
    pub v: Vec<Vert>,
    pub i: Vec<u32>,
    part: u8,
    mat: u8,
}

type C = [u8; 3];
const WOOD: C = [112, 80, 52];
const DARK: C = [72, 50, 34];
const STONE: C = [142, 138, 130];
const IRON: C = [120, 124, 130];
const WHITE: C = [255, 255, 255];
const STRAW: C = [214, 180, 104];

fn shade(c: C, k: f32) -> C {
    c.map(|v| (v as f32 * k).clamp(0.0, 255.0) as u8)
}

impl B {
    fn on(&mut self, part: u8, mat: u8) -> &mut Self {
        self.part = part;
        self.mat = mat;
        self
    }
    fn vert(&mut self, p: Vec3, n: Vec3, c: C) -> u32 {
        let n = n.normalize_or_zero() * 127.0;
        self.v.push(Vert { p: p.into(), n: [n.x as i8, n.y as i8, n.z as i8, 0], c: [c[0], c[1], c[2], 255], k: [self.part, self.mat, 0, 0] });
        self.v.len() as u32 - 1
    }
    /// Flat polygon, counter-clockwise from outside.
    fn poly(&mut self, p: &[Vec3], c: C) {
        let n = (p[1] - p[0]).cross(p[2] - p[0]);
        let b: Vec<u32> = p.iter().map(|&q| self.vert(q, n, c)).collect();
        for k in 1..b.len() - 1 {
            self.i.extend([b[0], b[k], b[k + 1]]);
        }
    }
    fn boxr(&mut self, c: Vec3, h: Vec3, r: Mat3, col: C) {
        let q = |x: f32, y: f32, z: f32| c + r * vec3(x * h.x, y * h.y, z * h.z);
        for (f, k) in [
            ([(-1., 1., 1.), (1., 1., 1.), (1., 1., -1.), (-1., 1., -1.)], 1.0),
            ([(-1., -1., -1.), (1., -1., -1.), (1., -1., 1.), (-1., -1., 1.)], 0.7),
            ([(-1., -1., 1.), (1., -1., 1.), (1., 1., 1.), (-1., 1., 1.)], 1.0),
            ([(1., -1., -1.), (-1., -1., -1.), (-1., 1., -1.), (1., 1., -1.)], 1.0),
            ([(1., -1., 1.), (1., -1., -1.), (1., 1., -1.), (1., 1., 1.)], 1.0),
            ([(-1., -1., -1.), (-1., -1., 1.), (-1., 1., 1.), (-1., 1., -1.)], 1.0),
        ] {
            self.poly(&f.map(|(x, y, z)| q(x, y, z)), shade(col, k));
        }
    }
    fn bx(&mut self, c: Vec3, h: Vec3, col: C) {
        self.boxr(c, h, Mat3::IDENTITY, col);
    }
    /// Tapered tube between two points, with smooth sides.
    fn tube(&mut self, a: Vec3, b: Vec3, ra: f32, rb: f32, n: u32, ca: C, cb: C) {
        let d = (b - a).normalize_or(Vec3::Y);
        let u = d.any_orthonormal_vector();
        let w = d.cross(u);
        let base = self.v.len() as u32;
        let sl = (ra - rb) / (b - a).length().max(1e-4);
        for k in 0..=n {
            let t = k as f32 / n as f32 * 6.2832;
            let o = u * t.cos() + w * t.sin();
            self.vert(a + o * ra, o + d * sl, ca);
            self.vert(b + o * rb, o + d * sl, cb);
        }
        for k in 0..n {
            let j = base + k * 2;
            self.i.extend([j, j + 2, j + 1, j + 1, j + 2, j + 3]);
        }
        if rb > 0.01 {
            let c = self.vert(b, d, cb);
            let s = self.v.len() as u32;
            for k in 0..=n {
                let t = k as f32 / n as f32 * 6.2832;
                self.vert(b + (u * t.cos() + w * t.sin()) * rb, d, cb);
            }
            for k in 0..n {
                self.i.extend([c, s + k, s + k + 1]);
            }
        }
    }
    /// Lumpy ball: leaves, wool, hair, heads.
    fn blob(&mut self, c: Vec3, r: Vec3, lump: f32, sub: u32, seed: u32, lo: C, hi: C) {
        let t = 1.618;
        let mut p: Vec<Vec3> = [
            (-1., t, 0.), (1., t, 0.), (-1., -t, 0.), (1., -t, 0.), (0., -1., t), (0., 1., t),
            (0., -1., -t), (0., 1., -t), (t, 0., -1.), (t, 0., 1.), (-t, 0., -1.), (-t, 0., 1.),
        ].iter().map(|&(x, y, z)| vec3(x, y, z).normalize()).collect();
        let mut f: Vec<[usize; 3]> = vec![
            [0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11], [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8],
            [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9], [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1],
        ];
        for _ in 0..sub {
            let mut m = std::collections::HashMap::new();
            let mut nf = vec![];
            for [a, b, c] in f {
                let mut mid = |x: usize, y: usize| {
                    *m.entry((x.min(y), x.max(y))).or_insert_with(|| {
                        p.push(((p[x] + p[y]) * 0.5).normalize());
                        p.len() - 1
                    })
                };
                let (x, y, z) = (mid(a, b), mid(b, c), mid(c, a));
                nf.extend([[a, x, z], [b, y, x], [c, z, y], [x, y, z]]);
            }
            f = nf;
        }
        let base = self.v.len() as u32;
        for (k, q) in p.iter().enumerate() {
            let j = 1.0 + (hash2(k as i32, seed as i32, 3) - 0.5) * 2.0 * lump;
            let l = q.y * 0.5 + 0.5;
            let col = [0, 1, 2].map(|i| lerp(lo[i] as f32, hi[i] as f32, l) as u8);
            self.vert(c + *q * r * j, *q / r, col);
        }
        for t in f {
            self.i.extend(t.map(|x| base + x as u32));
        }
    }
    /// Pitched roof with the ridge along x and overhanging, slightly sagging eaves.
    fn roof(&mut self, c: Vec3, hx: f32, hz: f32, rise: f32, thick: f32) {
        let mid = 0.55;
        for s in [1.0f32, -1.0] {
            let pts = [(0.0, rise), (hz * mid, rise * (1.0 - mid) - rise * 0.06), (hz, -rise * 0.02)];
            for w in pts.windows(2) {
                let (a, b) = (w[0], w[1]);
                let q = |x: f32, p: (f32, f32), dy: f32| c + vec3(x, p.1 + dy, p.0 * s);
                let mut f = [q(-hx, b, 0.0), q(hx, b, 0.0), q(hx, a, 0.0), q(-hx, a, 0.0)];
                if s < 0.0 { f.reverse(); }
                let k = if a.0 == 0.0 { 1.0 } else { 0.9 };
                self.poly(&f, shade(WHITE, k));
                let mut g = [q(-hx, b, -thick), q(-hx, a, -thick), q(hx, a, -thick), q(hx, b, -thick)];
                if s < 0.0 { g.reverse(); }
                self.poly(&g, shade(WHITE, 0.45));
                for e in [-1.0f32, 1.0] {
                    let mut g = [q(e * hx, b, -thick), q(e * hx, b, 0.0), q(e * hx, a, 0.0), q(e * hx, a, -thick)];
                    if e * s > 0.0 { g.reverse(); }
                    self.poly(&g, shade(WHITE, 0.7));
                }
            }
            let y = -rise * 0.02;
            let q = |x: f32, dy: f32| c + vec3(x, y + dy, hz * s);
            let mut f = [q(-hx, -thick), q(hx, -thick), q(hx, 0.0), q(-hx, 0.0)];
            if s < 0.0 { f.reverse(); }
            self.poly(&f, shade(WHITE, 0.62));
        }
    }
    fn gable(&mut self, c: Vec3, hx: f32, hz: f32, rise: f32) {
        for s in [1.0f32, -1.0] {
            let mut f = [c + vec3(s * hx, 0.0, hz), c + vec3(s * hx, 0.0, -hz), c + vec3(s * hx, rise, 0.0)];
            if s < 0.0 { f.reverse(); }
            self.poly(&f, WHITE);
        }
    }
    fn window(&mut self, c: Vec3, n: Vec3) {
        let side = vec3(n.z, 0.0, -n.x).abs();
        self.on(BODY, OWN).bx(c, side * 0.30 + Vec3::Y * 0.33 + n.abs() * 0.05, DARK);
        self.on(BODY, GLOW).bx(c + n * 0.03, side * 0.21 + Vec3::Y * 0.24 + n.abs() * 0.05, [255, 206, 128]);
        self.on(BODY, OWN).bx(c + n * 0.06, side * 0.025 + Vec3::Y * 0.24 + n.abs() * 0.05, DARK);
    }
    fn door(&mut self, c: Vec3, w: f32, h: f32) {
        self.on(BODY, OWN).bx(c + vec3(0.0, h * 0.5, 0.0), vec3(w + 0.1, h * 0.5 + 0.08, 0.06), DARK);
        self.bx(c + vec3(0.0, h * 0.5 - 0.04, 0.04), vec3(w, h * 0.5 - 0.02, 0.06), [134, 88, 50]);
        self.bx(c + vec3(0.0, 0.06, 0.35), vec3(w + 0.25, 0.08, 0.3), STONE);
    }
    fn house(&mut self, hx: f32, hz: f32, wall: f32, rise: f32, posts: i32) {
        self.on(BODY, OWN).bx(vec3(0.0, -0.4, 0.0), vec3(hx + 0.08, 0.7, hz + 0.08), STONE);
        self.on(BODY, C1).bx(vec3(0.0, wall * 0.5 + 0.1, 0.0), vec3(hx, wall * 0.5, hz), WHITE);
        self.gable(vec3(0.0, wall + 0.1, 0.0), hx, hz, rise);
        self.on(BODY, OWN);
        for s in [-1.0f32, 1.0] {
            for k in 0..=posts {
                let x = lerp(-hx, hx, k as f32 / posts as f32);
                self.bx(vec3(x, wall * 0.5 + 0.1, s * hz), vec3(0.09, wall * 0.5, 0.06), DARK);
            }
            self.bx(vec3(0.0, wall + 0.03, s * hz), vec3(hx + 0.06, 0.08, 0.07), DARK);
            for z in [-1.0f32, 0.0, 1.0] {
                self.bx(vec3(s * hx, wall * 0.5 + 0.1, z * hz * 0.98), vec3(0.06, wall * 0.5, 0.09), DARK);
            }
            self.bx(vec3(s * hx, wall + 0.03, 0.0), vec3(0.07, 0.08, hz), DARK);
            self.bx(vec3(s * hx, wall + rise * 0.45, 0.0), vec3(0.06, rise * 0.42, 0.07), DARK);
        }
        self.on(BODY, C2).roof(vec3(0.0, wall + 0.2, 0.0), hx + 0.42, hz + 0.55, rise + 0.22, 0.2);
    }
    fn chimney(&mut self, p: Vec3, h: f32) {
        self.on(BODY, OWN).bx(p + vec3(0.0, h * 0.5, 0.0), vec3(0.27, h * 0.5, 0.27), shade(STONE, 0.9));
        self.bx(p + vec3(0.0, h, 0.0), vec3(0.33, 0.07, 0.33), shade(STONE, 0.7));
    }
    fn quadruped(&mut self, body: Vec3, y: f32, leg: f32, mat: u8, col: C, lump: f32, head: f32, neck: Vec3, legc: C) {
        self.on(BODY, mat).blob(vec3(0.0, y, 0.0), body, lump, 1, 4, shade(col, 0.75), col);
        for (part, x, z) in [(Q_FL, 1.0f32, 1.0f32), (Q_FR, -1.0, 1.0), (Q_BL, 1.0, -1.0), (Q_BR, -1.0, -1.0)] {
            self.on(part, OWN).tube(vec3(x * body.x * 0.55, y, z * body.z * 0.62), vec3(x * body.x * 0.55, 0.0, z * body.z * 0.62), leg * 1.4, leg, 5, legc, shade(legc, 0.6));
        }
        let hp = vec3(0.0, y, body.z * 0.8) + neck;
        self.on(Q_HEAD, if mat == C1 { C1 } else { OWN }).tube(vec3(0.0, y + body.y * 0.3, body.z * 0.72), hp, head * 0.95, head * 0.75, 6, shade(col, 0.9), col);
        self.blob(hp + vec3(0.0, 0.0, head * 0.9), vec3(head * 0.72, head * 0.75, head * 1.45), 0.0, 1, 1, legc, legc);
        for s in [-1.0f32, 1.0] {
            self.bx(hp + vec3(s * head * 0.75, head * 0.7, -head * 0.1), vec3(head * 0.35, head * 0.12, head * 0.18), legc);
        }
    }
}

const NAT: C = [236, 236, 236];
const SNOUT: C = [44, 36, 34];

impl B {
    /// A thin sheet seen from both sides.
    fn fin(&mut self, p: &[Vec3], c: C) {
        self.poly(p, c);
        let q: Vec<Vec3> = p.iter().rev().copied().collect();
        self.poly(&q, c);
    }
    /// Coat over the head that `quadruped` made, leaving the muzzle dark.
    fn face(&mut self, y: f32, z: f32, neck: Vec3, head: f32) {
        let hp = vec3(0.0, y + head * 0.08, z * 0.8 + head * 0.55) + neck;
        self.on(Q_HEAD, C1).blob(hp, vec3(head * 0.86, head * 0.88, head * 1.3), 0.0, 1, 1, NAT, WHITE);
        for s in [-1.0f32, 1.0] {
            self.on(Q_HEAD, OWN).blob(hp + vec3(s * head * 0.62, head * 0.3, head * 0.72), Vec3::splat(head * 0.13), 0.0, 0, 0, [18, 14, 12], [18, 14, 12]);
        }
    }
    fn tail(&mut self, a: Vec3, z: Vec3, r: f32, tip: C) {
        self.on(BODY, C1).tube(a, a.lerp(z, 0.5), r * 0.6, r, 6, shade(NAT, 0.85), NAT);
        self.tube(a.lerp(z, 0.5), z, r, r * 0.3, 6, NAT, NAT);
        self.on(BODY, OWN).blob(z, Vec3::splat(r * 0.55), 0.0, 0, 0, tip, tip);
    }
    /// A bird with its body at the origin, so that the wings turn about the shoulders.
    fn bird(&mut self, body: Vec3, neck: Vec3, head: f32, bill: (f32, C), span: f32, chord: f32, leg: (f32, f32, C)) {
        self.on(BODY, C1).blob(Vec3::ZERO, body, 0.0, 1, 0, shade(NAT, 0.8), WHITE);
        self.fin(&[vec3(-body.x * 0.45, 0.0, -body.z * 0.8), vec3(body.x * 0.45, 0.0, -body.z * 0.8), vec3(body.x * 0.8, 0.0, -body.z * 1.6), vec3(-body.x * 0.8, 0.0, -body.z * 1.6)], shade(NAT, 0.9));
        let root = vec3(0.0, body.y * 0.3, body.z * 0.72);
        self.on(B_HEAD, C1).tube(root, root + neck, head * 0.95, head * 0.7, 6, NAT, WHITE);
        self.on(B_HEAD, C2).blob(root + neck, vec3(head, head * 0.95, head * 1.2), 0.0, 1, 0, shade(NAT, 0.85), WHITE);
        self.on(B_HEAD, OWN).tube(root + neck + vec3(0.0, -head * 0.1, head * 0.9), root + neck + vec3(0.0, -head * 0.3, head * 0.9 + bill.0), head * 0.36, head * 0.08, 5, bill.1, shade(bill.1, 0.8));
        for (p, s) in [(WING_L, 1.0f32), (WING_R, -1.0)] {
            let x0 = body.x * 0.4;
            let y = body.y * 0.35;
            let (a, b) = (span * 0.55, span);
            self.on(p, C1).fin(&[vec3(s * x0, y, chord * 0.55), vec3(s * a, y, chord * 0.62), vec3(s * a, y, -chord * 0.42), vec3(s * x0, y, -chord * 0.5)], NAT);
            self.on(p, C3).fin(&[vec3(s * a, y, chord * 0.62), vec3(s * b, y, chord * 0.12), vec3(s * b * 0.97, y, -chord * 0.26), vec3(s * a, y, -chord * 0.42)], NAT);
        }
        for s in [-1.0f32, 1.0] {
            let x = s * body.x * 0.4;
            self.on(B_LEG, OWN).tube(vec3(x, -body.y * 0.6, 0.0), vec3(x, -leg.0, 0.0), leg.1, leg.1, 4, leg.2, leg.2);
            self.bx(vec3(x, -leg.0, leg.1 * 2.5), vec3(leg.1 * 2.0, leg.1 * 0.5, leg.1 * 3.5), leg.2);
        }
    }
    /// Head to tail along z, one long.
    fn swimmer(&mut self, wide: f32, high: f32, belly: C) {
        let ring = [(0.5f32, 0.10f32), (0.42, 0.55), (0.28, 0.92), (0.1, 1.0), (-0.1, 0.86), (-0.3, 0.5), (-0.44, 0.2)];
        // Back and belly are separate sheets, so that the colours meet in a clean line.
        for (low, mat, c) in [(false, C1, NAT), (true, OWN, belly)] {
            self.on(SWIM, mat);
            let base = self.v.len() as u32;
            let n = 6;
            for (z, r) in ring {
                for k in 0..=n {
                    let a = k as f32 / n as f32 * 3.1416 + if low { 3.1416 } else { 0.0 };
                    self.vert(vec3(a.cos() * wide * r, a.sin() * high * r, z), vec3(a.cos() / wide, a.sin() / high, z * 6.0), c);
                }
            }
            let w = n + 1;
            for j in 0..ring.len() as u32 - 1 {
                for k in 0..n {
                    let q = base + j * w + k;
                    self.i.extend([q, q + w, q + 1, q + 1, q + w, q + w + 1]);
                }
            }
        }
    }
}

fn person(b: &mut B, woman: bool) {
    let shoe = [70, 48, 34];
    for (part, x) in [(LEG_L, 0.085f32), (LEG_R, -0.085)] {
        b.on(part, C2).tube(vec3(x, 0.06, 0.0), vec3(x, 0.48, 0.0), 0.06, 0.082, 6, shade(NAT, 0.8), NAT);
        b.on(part, OWN).bx(vec3(x, 0.045, 0.03), vec3(0.062, 0.045, 0.1), shoe);
    }
    b.on(BODY, C1);
    if woman {
        b.tube(vec3(0.0, 0.1, 0.0), vec3(0.0, 0.58, 0.0), 0.235, 0.135, 9, shade(NAT, 0.78), NAT);
        b.tube(vec3(0.0, 0.56, 0.0), vec3(0.0, 0.87, 0.0), 0.135, 0.12, 8, NAT, WHITE);
        b.on(BODY, C2).boxr(vec3(0.0, 0.37, 0.185), vec3(0.09, 0.19, 0.012), Mat3::from_rotation_x(-0.2), WHITE);
    } else {
        b.tube(vec3(0.0, 0.36, 0.0), vec3(0.0, 0.58, 0.0), 0.185, 0.155, 8, shade(NAT, 0.78), NAT);
        b.tube(vec3(0.0, 0.58, 0.0), vec3(0.0, 0.88, 0.0), 0.155, 0.145, 8, NAT, WHITE);
    }
    b.on(BODY, OWN).tube(vec3(0.0, 0.55, 0.0), vec3(0.0, 0.6, 0.0), 0.165, 0.163, 8, DARK, DARK);
    let sh = if woman { 0.165 } else { 0.195 };
    for (part, x) in [(ARM_L, sh), (ARM_R, -sh)] {
        b.on(part, C1).tube(vec3(x * 1.12, 0.56, 0.0), vec3(x, 0.86, 0.0), 0.048, 0.064, 6, shade(NAT, 0.9), WHITE);
        b.on(part, SKIN).blob(vec3(x * 1.13, 0.51, 0.0), Vec3::splat(0.05), 0.0, 0, 0, WHITE, WHITE);
    }
    b.on(HEAD, SKIN).tube(vec3(0.0, 0.84, 0.0), vec3(0.0, 0.94, 0.0), 0.05, 0.05, 6, shade(NAT, 0.8), NAT);
    b.blob(vec3(0.0, 1.02, 0.0), vec3(0.108, 0.125, 0.112), 0.0, 1, 0, NAT, WHITE);
    b.bx(vec3(0.0, 1.01, 0.115), vec3(0.015, 0.022, 0.018), NAT);
    b.on(HEAD, OWN);
    for x in [-0.042f32, 0.042] {
        b.bx(vec3(x, 1.045, 0.1), vec3(0.012, 0.016, 0.01), [36, 28, 26]);
    }
    b.on(HEAD, HAIR).blob(vec3(0.0, 1.065, -0.025), vec3(0.122, 0.112, 0.118), 0.05, 1, 3, NAT, WHITE);
    if woman {
        b.blob(vec3(0.0, 0.96, -0.085), vec3(0.09, 0.16, 0.055), 0.06, 1, 8, NAT, WHITE);
    }
}

/// A twig: one card on which the shader draws a stem with leaves. `n` is the way the crown faces there.
fn twig(b: &mut B, c: Vec3, n: Vec3, along: Vec3, size: f32, r: f32, col: C) {
    let a = along.normalize_or(Vec3::Y);
    let tilt = Quat::from_axis_angle(a, (r - 0.5) * 1.5);
    let side = tilt * a.cross(n).normalize_or(a.any_orthonormal_vector());
    let i = b.v.len() as u32;
    let q = n.normalize_or(Vec3::Y) * 127.0;
    for (u, v) in [(0u8, 0u8), (255, 0), (0, 255), (255, 255)] {
        let p = c + side * (u as f32 / 255.0 - 0.5) * size + a * (v as f32 / 255.0 - 0.3) * size;
        b.v.push(Vert { p: p.into(), n: [q.x as i8, q.y as i8, q.z as i8, (r * 127.0) as i8], c: [col[0], col[1], col[2], 255], k: [b.part, b.mat, u, v] });
    }
    b.i.extend([i, i + 1, i + 2, i + 1, i + 3, i + 2]);
}

/// Leaves all over a set of overlapping balls (centre, radii), leaving out whatever is hidden inside.
fn leaves(b: &mut B, mat: u8, balls: &[(Vec3, Vec3)], per: u32, size: f32, y0: f32, y1: f32) {
    b.on(LEAF, mat);
    for (k, &(c, r)) in balls.iter().enumerate() {
        for j in 0..per {
            let h = |s: u32| hash2(j as i32, k as i32, s);
            let y = 1.0 - (j as f32 + 0.5) / per as f32 * 1.8;
            let a = j as f32 * 2.39996 + k as f32;
            let w = (1.0 - y * y).max(0.0).sqrt();
            let n = vec3(a.cos() * w, y, a.sin() * w);
            let p = c + n * r * (0.88 + 0.2 * h(1));
            if balls.iter().enumerate().any(|(o, q)| o != k && ((p - q.0) / q.1).length() < 0.82) {
                continue;
            }
            let round = Quat::from_axis_angle(n, h(2) * 6.283) * n.any_orthonormal_vector();
            let along = round + n * 0.55 + Vec3::NEG_Y * 0.25;
            let light = 0.66 + 0.36 * ((p.y - y0) / (y1 - y0)).clamp(0.0, 1.0) + 0.12 * (h(3) - 0.5);
            twig(b, p, n + Vec3::Y * 0.15, along, size * (0.8 + 0.4 * h(4)), h(5), shade(WHITE, light.min(1.0)));
        }
    }
}

/// `lod`: 0 close by, 1 further off, 2 a speck on a hillside.
fn broadleaf(b: &mut B, birch: bool, lod: u32) {
    let (h, bark) = if birch { (6.2, [214, 208, 196]) } else { (5.2, [98, 76, 56]) };
    let r = if birch { 0.13 } else { 0.26 };
    b.on(LEAF, OWN).tube(vec3(0.0, -0.3, 0.0), vec3(0.0, h * 0.66, 0.0), r * 1.25, r * 0.5, if lod > 0 { 4 } else { 7 }, shade(bark, 0.8), bark);
    let lumps: &[(f32, f32, f32, f32)] = if birch {
        &[(0.0, 0.92, 0.0, 0.78), (0.45, 0.70, 0.2, 0.86), (-0.45, 0.62, -0.25, 0.86), (0.1, 0.50, -0.45, 0.7), (-0.2, 0.78, 0.4, 0.75)]
    } else {
        &[(0.0, 0.90, 0.0, 1.35), (1.05, 0.68, 0.25, 1.15), (-1.0, 0.70, -0.3, 1.2), (0.15, 0.64, 1.05, 1.1), (-0.1, 0.62, -1.1, 1.1), (0.55, 0.86, -0.6, 0.95)]
    };
    let lo = [120, 128, 120];
    if lod == 2 {
        let (w, t) = if birch { (1.05, 1.6) } else { (1.95, 1.55) };
        b.on(LEAF, FOLIAGE).blob(vec3(0.0, h * 0.72, 0.0), vec3(w, t, w), 0.16, 0, 9, lo, WHITE);
        b.blob(vec3(w * 0.3, h * 0.85, w * 0.2), vec3(w, t, w) * 0.68, 0.16, 0, 5, lo, WHITE);
        return;
    }
    let mut balls = vec![];
    for (k, &(x, y, z, s)) in lumps.iter().enumerate() {
        let c = vec3(x, h * y, z);
        let size = vec3(s, s * if birch { 1.05 } else { 0.8 }, s);
        b.on(LEAF, OWN).tube(vec3(0.0, h * (y - 0.32).max(0.25), 0.0), c, r * 0.42, 0.03, if lod > 0 { 3 } else { 4 }, bark, shade(bark, 1.05));
        // The shaded inside of the crown, seen between the leaves.
        b.on(LEAF, FOLIAGE).blob(c, size * 0.84, 0.13, if lod > 0 { 0 } else { 1 }, k as u32 + 1, shade(lo, 0.55 + y * 0.2), [172, 178, 172]);
        balls.push((c, size));
    }
    let (per, size) = match (birch, lod) {
        (false, 0) => (72, 0.72),
        (true, 0) => (52, 0.56),
        (false, _) => (30, 0.98),
        (true, _) => (22, 0.78),
    };
    leaves(b, if lod > 0 { SPRIGS } else { SPRAY }, &balls, per, size, h * 0.45, h * 1.05);
}

fn bush(b: &mut B) {
    let balls = [(vec3(0.0, 0.42, 0.0), vec3(0.62, 0.5, 0.6)), (vec3(0.55, 0.3, 0.2), vec3(0.45, 0.38, 0.45)), (vec3(-0.4, 0.3, -0.35), vec3(0.5, 0.4, 0.45))];
    for (k, &(c, r)) in balls.iter().enumerate() {
        b.on(LEAF, FOLIAGE).blob(c, r * 0.82, 0.12, 0, k as u32 + 3, [90, 96, 90], [160, 166, 160]);
    }
    leaves(b, SPRAY, &balls, 30, 0.5, 0.0, 1.0);
}

fn pine(b: &mut B, far: bool) {
    b.on(LEAF, OWN).tube(vec3(0.0, -0.3, 0.0), vec3(0.0, 2.2, 0.0), 0.2, 0.13, if far { 4 } else { 6 }, [84, 62, 46], [104, 78, 56]);
    let n = if far { 4 } else { 5 };
    for k in 0..n {
        let t = k as f32 / n as f32;
        let y = 1.1 + t * 5.0;
        let r = 1.55 * (1.0 - t * 0.82);
        let top = y + if far { 2.3 } else { 2.0 };
        let r1 = if far { r } else { r * 0.8 };
        b.on(LEAF, NEEDLE).tube(vec3(0.0, y, 0.0), vec3(0.07 * (k % 2) as f32, top, 0.05), r1, 0.0, if far { 8 } else { 9 }, if far { [118, 126, 120] } else { [84, 92, 86] }, [235, 240, 235]);
        if far {
            continue;
        }
        // Boughs that droop from the trunk, in two rows for each tier.
        b.on(LEAF, NEEDLES);
        for row in 0..2 {
            let m = ((13 - k * 2) as f32 * (1.0 - row as f32 * 0.3)) as i32;
            for j in 0..m {
                let h = |s: u32| hash2(j, k * 7 + row, s);
                let a = (j as f32 + h(1) * 0.7 + row as f32 * 0.5) / m as f32 * 6.283;
                let out = vec3(a.cos(), 0.0, a.sin());
                let q = row as f32 * 0.36;
                let p = out * r * (0.68 - q * 0.75) + Vec3::Y * (y + 0.12 + q * 1.9);
                let size = (0.45 + r * 0.55) * (0.85 + 0.3 * h(2));
                twig(b, p, out + Vec3::Y * 0.7, out + Vec3::NEG_Y * (0.3 + 0.3 * h(3)), size, 0.5 + (h(4) - 0.5) * 0.4, shade(WHITE, 0.78 + 0.2 * t));
            }
        }
    }
}

fn crop(b: &mut B) {
    b.on(LEAF, CROP);
    for k in 0..5 {
        let a = k as f32 * 1.3;
        let (x, z) = (a.cos() * 0.16, a.sin() * 0.13);
        let l = vec3(x * 0.5, 0.0, z * 0.5);
        let s = vec3(a.sin(), 0.0, a.cos()) * 0.045;
        let t = vec3(x * 1.7, 0.85 + 0.1 * (k % 3) as f32, z * 1.7);
        let i = b.v.len() as u32;
        b.vert(l - s, Vec3::Y, shade(WHITE, 0.55));
        b.vert(l + s, Vec3::Y, shade(WHITE, 0.55));
        b.vert(t - s * 1.6, Vec3::Y, WHITE);
        b.vert(t + s * 1.6, Vec3::Y, WHITE);
        b.i.extend([i, i + 1, i + 2, i + 1, i + 3, i + 2]);
    }
}

pub fn build(m: M) -> B {
    let mut o = B::default();
    let b = &mut o;
    let rx = Mat3::from_rotation_x;
    let rz = Mat3::from_rotation_z;
    match m {
        M::Man => person(b, false),
        M::Woman => person(b, true),
        M::Beard => b.on(HEAD, HAIR).blob(vec3(0.0, 0.955, 0.075), vec3(0.075, 0.085, 0.05), 0.08, 1, 4, NAT, WHITE),
        M::StrawHat => {
            b.on(HEAD, OWN).tube(vec3(0.0, 1.10, 0.0), vec3(0.0, 1.125, 0.0), 0.235, 0.22, 10, shade(STRAW, 0.7), STRAW);
            b.tube(vec3(0.0, 1.11, 0.0), vec3(0.0, 1.23, 0.0), 0.125, 0.09, 8, STRAW, STRAW);
        }
        M::Hood => {
            b.on(HEAD, C2).blob(vec3(0.0, 1.06, -0.035), vec3(0.14, 0.145, 0.135), 0.04, 1, 7, shade(NAT, 0.8), NAT);
            b.tube(vec3(0.0, 0.83, -0.01), vec3(0.0, 0.95, -0.02), 0.19, 0.11, 8, shade(NAT, 0.8), NAT);
        }
        M::Helmet => {
            b.on(HEAD, OWN).tube(vec3(0.0, 1.06, 0.0), vec3(0.0, 1.14, 0.0), 0.135, 0.12, 9, shade(IRON, 0.8), IRON);
            b.tube(vec3(0.0, 1.14, 0.0), vec3(0.0, 1.27, 0.0), 0.12, 0.02, 9, IRON, WHITE);
        }
        M::Cape => {
            b.on(FLAG, C2);
            for s in [0, 1] {
                let z = -0.15 - 0.012 * s as f32;
                let mut q = [vec3(-0.24, 0.2, z - 0.1), vec3(-0.15, 0.88, z + 0.03), vec3(0.15, 0.88, z + 0.03), vec3(0.24, 0.2, z - 0.1)];
                if s == 0 { q.reverse(); }
                b.poly(&q, if s == 0 { shade(NAT, 0.6) } else { NAT });
            }
        }
        M::Tabard => {
            b.on(BODY, C2).tube(vec3(0.0, 0.40, 0.0), vec3(0.0, 0.60, 0.0), 0.198, 0.172, 8, shade(NAT, 0.8), NAT);
            b.tube(vec3(0.0, 0.60, 0.0), vec3(0.0, 0.875, 0.0), 0.172, 0.155, 8, NAT, WHITE);
        }
        M::Axe => {
            b.on(ARM_R, OWN).tube(vec3(-0.22, 0.51, -0.1), vec3(-0.22, 0.51, 0.52), 0.017, 0.017, 5, WOOD, WOOD);
            b.bx(vec3(-0.22, 0.45, 0.47), vec3(0.014, 0.09, 0.055), IRON);
        }
        M::Hoe => {
            b.on(ARM_R, OWN).tube(vec3(-0.22, 0.75, -0.25), vec3(-0.22, 0.05, 0.6), 0.016, 0.016, 5, WOOD, WOOD);
            b.bx(vec3(-0.22, 0.03, 0.54), vec3(0.075, 0.014, 0.07), IRON);
        }
        M::Rod => b.on(ARM_R, OWN).tube(vec3(-0.22, 0.45, -0.1), vec3(-0.22, 1.35, 1.5), 0.016, 0.006, 4, WOOD, WOOD),
        M::Crook => {
            b.on(ARM_R, OWN).tube(vec3(-0.24, 0.0, 0.08), vec3(-0.24, 1.32, 0.08), 0.018, 0.016, 5, WOOD, WOOD);
            b.tube(vec3(-0.24, 1.32, 0.08), vec3(-0.24, 1.42, 0.18), 0.016, 0.014, 5, WOOD, WOOD);
            b.tube(vec3(-0.24, 1.42, 0.18), vec3(-0.24, 1.30, 0.26), 0.014, 0.012, 5, WOOD, WOOD);
        }
        M::Spear => {
            b.on(ARM_R, OWN).tube(vec3(-0.24, 0.0, 0.05), vec3(-0.24, 1.6, 0.05), 0.017, 0.015, 5, WOOD, WOOD);
            b.tube(vec3(-0.24, 1.58, 0.05), vec3(-0.24, 1.8, 0.05), 0.036, 0.0, 4, IRON, WHITE);
        }
        M::Bow => {
            for s in [-1.0f32, 1.0] {
                b.on(ARM_L, OWN).tube(vec3(0.24, 0.52, 0.12), vec3(0.24, 0.52 + s * 0.38, 0.0), 0.018, 0.008, 4, WOOD, WOOD);
            }
        }
        M::Hammer => {
            b.on(ARM_R, OWN).tube(vec3(-0.22, 0.51, -0.05), vec3(-0.22, 0.51, 0.32), 0.016, 0.016, 5, WOOD, WOOD);
            b.bx(vec3(-0.22, 0.51, 0.32), vec3(0.035, 0.07, 0.035), IRON);
        }
        M::Shield => {
            b.on(ARM_L, C2).tube(vec3(0.24, 0.62, 0.02), vec3(0.28, 0.62, 0.02), 0.2, 0.19, 10, shade(NAT, 0.7), WHITE);
            b.on(ARM_L, OWN).tube(vec3(0.27, 0.62, 0.02), vec3(0.32, 0.62, 0.02), 0.05, 0.03, 6, IRON, IRON);
        }
        M::Banner => {
            b.on(BODY, OWN).tube(vec3(-0.27, 0.35, 0.0), vec3(-0.27, 2.75, 0.0), 0.022, 0.018, 5, WOOD, WOOD);
            b.blob(vec3(-0.27, 2.78, 0.0), Vec3::splat(0.05), 0.0, 0, 0, STRAW, STRAW);
            b.on(FLAG, C2);
            for k in 0..6 {
                let (z0, z1) = (-0.02 - k as f32 * 0.17, -0.02 - (k + 1) as f32 * 0.17);
                let (t0, t1) = (0.32 - k as f32 * 0.022, 0.32 - (k + 1) as f32 * 0.022);
                for s in [0.0f32, 1.0] {
                    let x = -0.27 + s * 0.008;
                    let mut q = [vec3(x, 2.38 - t0, z0), vec3(x, 2.38 - t1, z1), vec3(x, 2.38 + t1, z1), vec3(x, 2.38 + t0, z0)];
                    if s == 0.0 { q.reverse(); }
                    b.poly(&q, WHITE);
                }
            }
        }
        M::Sheaf => {
            b.on(BODY, OWN).tube(vec3(-0.35, 0.86, -0.12), vec3(0.0, 0.92, -0.14), 0.15, 0.08, 7, shade(STRAW, 0.8), STRAW);
            b.tube(vec3(0.0, 0.92, -0.14), vec3(0.4, 0.98, -0.12), 0.08, 0.17, 7, STRAW, STRAW);
        }
        M::LogLoad => b.on(BODY, OWN).tube(vec3(0.24, 0.9, -0.6), vec3(0.22, 0.98, 0.65), 0.1, 0.09, 7, [104, 78, 56], [214, 176, 124]),
        M::Basket => {
            b.on(BODY, OWN).tube(vec3(0.0, 0.52, -0.27), vec3(0.0, 0.8, -0.3), 0.13, 0.17, 8, shade(STRAW, 0.6), shade(STRAW, 0.8));
            b.blob(vec3(0.0, 0.8, -0.3), vec3(0.14, 0.05, 0.14), 0.2, 0, 2, [150, 164, 176], [200, 210, 216]);
        }
        M::Sack => b.on(BODY, OWN).blob(vec3(0.0, 0.76, -0.25), vec3(0.19, 0.24, 0.16), 0.08, 1, 2, [142, 118, 84], [190, 164, 122]),
        M::Cart => {
            b.on(BODY, OWN).bx(vec3(0.0, 0.5, 1.15), vec3(0.42, 0.04, 0.62), WOOD);
            for s in [-1.0f32, 1.0] {
                b.bx(vec3(s * 0.42, 0.64, 1.15), vec3(0.025, 0.13, 0.62), shade(WOOD, 0.9));
                b.tube(vec3(s * 0.46, 0.34, 1.3), vec3(s * 0.52, 0.34, 1.3), 0.34, 0.33, 12, DARK, shade(WOOD, 0.85));
                b.tube(vec3(s * 0.52, 0.34, 1.3), vec3(s * 0.46, 0.34, 1.3), 0.34, 0.33, 12, DARK, shade(WOOD, 0.7));
                b.boxr(vec3(s * 0.3, 0.55, 0.3), vec3(0.025, 0.025, 0.42), rx(-0.03), WOOD);
            }
            b.bx(vec3(0.0, 0.64, 1.76), vec3(0.42, 0.13, 0.025), shade(WOOD, 0.9));
            b.blob(vec3(-0.15, 0.72, 1.0), vec3(0.22, 0.2, 0.24), 0.08, 1, 2, [142, 118, 84], [196, 170, 128]);
            b.blob(vec3(0.17, 0.7, 1.32), vec3(0.2, 0.19, 0.24), 0.08, 1, 5, [142, 118, 84], [188, 160, 118]);
            b.on(BODY, C2).bx(vec3(0.12, 0.72, 0.85), vec3(0.15, 0.12, 0.13), NAT);
        }
        M::Boat => {
            // A closed hull: outside down to the keel, inside down to a floor that rides above the waterline (y = 0).
            const FLOOR: f32 = 0.13;
            b.on(BODY, OWN);
            let ring = [(-1.55f32, 0.16f32, 0.5f32), (-1.0, 0.46, 0.4), (0.0, 0.58, 0.36), (0.9, 0.44, 0.42), (1.65, 0.0, 0.62)];
            let keel = |(z, w, _): (f32, f32, f32), s: f32| vec3(s * w * 0.55, -0.18, z * 0.9);
            let rim = |(z, w, y): (f32, f32, f32), s: f32| vec3(s * w, y, z);
            let inner = |r: (f32, f32, f32), s: f32| rim(r, s) * vec3(0.92, 1.0, 0.97);
            let floor = |r: (f32, f32, f32), s: f32| keel(r, s).lerp(rim(r, s), (FLOOR + 0.18) / (r.2 + 0.18)) * vec3(0.95, 1.0, 0.98);
            for w in ring.windows(2) {
                let (p, q) = (w[0], w[1]);
                for s in [-1.0f32, 1.0] {
                    for (f, c) in [
                        ([keel(p, s), keel(q, s), rim(q, s), rim(p, s)], [138, 94, 58]),
                        ([rim(p, s), rim(q, s), inner(q, s), inner(p, s)], [168, 122, 80]),
                        ([inner(p, s), inner(q, s), floor(q, s), floor(p, s)], [104, 72, 46]),
                    ] {
                        let mut f = f;
                        if s > 0.0 { f.reverse(); }
                        b.poly(&f, c);
                    }
                }
                b.poly(&[floor(p, -1.0), floor(p, 1.0), floor(q, 1.0), floor(q, -1.0)], shade(WOOD, 0.8));
            }
            let stern = ring[0];
            b.poly(&[keel(stern, 1.0), keel(stern, -1.0), rim(stern, -1.0), rim(stern, 1.0)], [126, 86, 54]);
            b.poly(&[floor(stern, -1.0), floor(stern, 1.0), rim(stern, 1.0), rim(stern, -1.0)], [104, 72, 46]);
            for z in [-0.55f32, 0.35] {
                b.bx(vec3(0.0, 0.27, z), vec3(0.47, 0.025, 0.1), WOOD);
            }
            b.blob(vec3(0.0, 0.2, 0.95), vec3(0.24, 0.13, 0.28), 0.15, 1, 4, [120, 124, 110], [170, 172, 150]);
        }
        M::Horse => {
            b.quadruped(vec3(0.27, 0.32, 0.68), 0.92, 0.055, C1, WHITE, 0.0, 0.17, vec3(0.0, 0.52, 0.28), [92, 66, 46]);
            b.on(BODY, OWN).tube(vec3(0.0, 1.0, -0.62), vec3(0.0, 0.5, -0.86), 0.07, 0.03, 5, DARK, DARK);
            b.on(BODY, C2).bx(vec3(0.0, 1.17, -0.02), vec3(0.24, 0.08, 0.26), NAT);
        }
        M::Sheep => b.quadruped(vec3(0.21, 0.21, 0.32), 0.42, 0.035, C1, WHITE, 0.12, 0.085, vec3(0.0, 0.1, 0.12), [58, 50, 46]),
        M::Deer => {
            b.quadruped(vec3(0.17, 0.2, 0.42), 0.72, 0.032, C1, WHITE, 0.0, 0.09, vec3(0.0, 0.36, 0.14), [92, 64, 44]);
            b.face(0.72, 0.42, vec3(0.0, 0.36, 0.14), 0.09);
            for s in [-1.0f32, 1.0] {
                b.on(Q_HEAD, OWN).tube(vec3(s * 0.04, 1.16, 0.46), vec3(s * 0.2, 1.42, 0.38), 0.014, 0.01, 4, STRAW, WHITE);
                b.tube(vec3(s * 0.14, 1.32, 0.41), vec3(s * 0.12, 1.45, 0.52), 0.011, 0.005, 4, STRAW, WHITE);
            }
        }
        M::Hind => {
            b.quadruped(vec3(0.15, 0.18, 0.4), 0.72, 0.03, C1, WHITE, 0.0, 0.085, vec3(0.0, 0.36, 0.14), [92, 64, 44]);
            b.face(0.72, 0.4, vec3(0.0, 0.36, 0.14), 0.085);
            b.on(BODY, OWN).blob(vec3(0.0, 0.76, -0.36), vec3(0.08, 0.1, 0.06), 0.0, 0, 0, WHITE, WHITE);
        }
        M::Boar => {
            b.quadruped(vec3(0.2, 0.25, 0.42), 0.58, 0.045, C1, WHITE, 0.08, 0.15, vec3(0.0, -0.04, 0.16), SNOUT);
            b.face(0.58, 0.42, vec3(0.0, -0.04, 0.16), 0.15);
            for s in [-1.0f32, 1.0] {
                b.on(Q_HEAD, OWN).tube(vec3(s * 0.08, 0.47, 0.72), vec3(s * 0.12, 0.56, 0.76), 0.014, 0.004, 4, STRAW, WHITE);
            }
            b.on(BODY, OWN).bx(vec3(0.0, 0.82, 0.12), vec3(0.02, 0.05, 0.26), SNOUT);
            b.tube(vec3(0.0, 0.62, -0.4), vec3(0.0, 0.44, -0.48), 0.014, 0.01, 4, SNOUT, SNOUT);
        }
        M::Fox => {
            b.quadruped(vec3(0.13, 0.14, 0.38), 0.66, 0.035, C1, WHITE, 0.0, 0.12, vec3(0.0, 0.14, 0.14), SNOUT);
            b.face(0.66, 0.38, vec3(0.0, 0.14, 0.14), 0.12);
            b.tail(vec3(0.0, 0.68, -0.34), vec3(0.0, 0.46, -0.92), 0.1, WHITE);
            b.on(BODY, OWN).blob(vec3(0.0, 0.58, 0.28), vec3(0.09, 0.1, 0.12), 0.0, 0, 0, WHITE, WHITE);
        }
        M::Wolf => {
            b.quadruped(vec3(0.15, 0.18, 0.42), 0.7, 0.04, C1, WHITE, 0.05, 0.125, vec3(0.0, 0.14, 0.18), SNOUT);
            b.face(0.7, 0.42, vec3(0.0, 0.14, 0.18), 0.125);
            b.tail(vec3(0.0, 0.74, -0.38), vec3(0.0, 0.36, -0.72), 0.06, SNOUT);
            b.on(BODY, C2).blob(vec3(0.0, 0.66, 0.24), vec3(0.16, 0.19, 0.2), 0.12, 1, 5, NAT, WHITE);
        }
        M::Bear => {
            b.quadruped(vec3(0.34, 0.36, 0.62), 0.74, 0.1, C1, WHITE, 0.05, 0.21, vec3(0.0, 0.04, 0.2), [70, 48, 36]);
            b.face(0.74, 0.62, vec3(0.0, 0.04, 0.2), 0.21);
            b.on(BODY, C1).blob(vec3(0.0, 0.98, 0.32), vec3(0.24, 0.2, 0.26), 0.05, 1, 2, NAT, WHITE);
        }
        M::Hare => {
            b.quadruped(vec3(0.17, 0.2, 0.34), 0.5, 0.045, C1, WHITE, 0.0, 0.13, vec3(0.0, 0.2, 0.06), [128, 100, 74]);
            b.face(0.5, 0.34, vec3(0.0, 0.2, 0.06), 0.13);
            for s in [-1.0f32, 1.0] {
                b.on(Q_HEAD, C1).tube(vec3(s * 0.05, 0.8, 0.3), vec3(s * 0.09, 1.2, 0.18), 0.035, 0.015, 5, NAT, shade(NAT, 0.5));
            }
            b.on(BODY, OWN).blob(vec3(0.0, 0.56, -0.36), Vec3::splat(0.08), 0.0, 0, 0, WHITE, WHITE);
        }
        M::Hen => {
            b.bird(vec3(0.11, 0.12, 0.16), vec3(0.0, 0.15, 0.05), 0.05, (0.05, STRAW), 0.22, 0.2, (0.2, 0.012, [206, 160, 70]));
            b.on(B_HEAD, OWN).bx(vec3(0.0, 0.25, 0.17), vec3(0.01, 0.03, 0.04), [190, 40, 34]);
            b.on(BODY, C3).fin(&[vec3(0.0, 0.0, -0.1), vec3(0.0, 0.06, -0.12), vec3(0.0, 0.24, -0.26), vec3(0.0, 0.1, -0.3)], NAT);
        }
        M::Duck => b.bird(vec3(0.11, 0.09, 0.2), vec3(0.0, 0.12, 0.05), 0.058, (0.09, [226, 170, 60]), 0.42, 0.17, (0.13, 0.014, [220, 130, 50])),
        M::Heron => b.bird(vec3(0.1, 0.11, 0.26), vec3(0.0, 0.44, 0.1), 0.055, (0.24, [226, 180, 80]), 0.85, 0.32, (0.62, 0.013, [120, 104, 76])),
        M::Eagle => b.bird(vec3(0.13, 0.11, 0.32), vec3(0.0, 0.07, 0.09), 0.085, (0.09, [232, 186, 60]), 1.1, 0.4, (0.24, 0.026, [220, 176, 60])),
        M::Gull => b.bird(vec3(0.075, 0.075, 0.19), vec3(0.0, 0.07, 0.04), 0.05, (0.08, [222, 170, 60]), 0.56, 0.16, (0.15, 0.01, [180, 130, 70])),
        M::Fish => {
            b.swimmer(0.1, 0.13, [206, 212, 212]);
            b.on(SWIM, C1).fin(&[vec3(0.0, 0.0, -0.4), vec3(0.13, 0.01, -0.56), vec3(0.0, 0.0, -0.5), vec3(-0.13, 0.01, -0.56)], NAT);
            b.fin(&[vec3(0.0, 0.0, -0.4), vec3(0.0, 0.14, -0.56), vec3(0.0, 0.0, -0.5), vec3(0.0, -0.14, -0.56)], NAT);
            b.fin(&[vec3(0.0, 0.1, 0.12), vec3(0.0, 0.2, 0.0), vec3(0.0, 0.08, -0.12)], shade(NAT, 0.8));
            for s in [-1.0f32, 1.0] {
                b.fin(&[vec3(s * 0.08, -0.02, 0.2), vec3(s * 0.19, -0.02, 0.08), vec3(s * 0.08, -0.02, 0.1)], shade(NAT, 0.8));
            }
        }
        M::Seal => {
            b.on(SWIM, C1).blob(vec3(0.0, 0.0, 0.05), vec3(0.17, 0.15, 0.36), 0.0, 2, 0, shade(NAT, 1.05), WHITE);
            b.tube(vec3(0.0, 0.02, -0.15), vec3(0.0, -0.05, -0.46), 0.12, 0.035, 8, NAT, NAT);
            b.blob(vec3(0.0, 0.1, 0.4), vec3(0.09, 0.09, 0.11), 0.0, 1, 0, NAT, WHITE);
            b.on(SWIM, OWN).blob(vec3(0.0, 0.08, 0.5), vec3(0.045, 0.035, 0.03), 0.0, 0, 0, SNOUT, SNOUT);
            for s in [-1.0f32, 1.0] {
                b.blob(vec3(s * 0.05, 0.14, 0.47), Vec3::splat(0.014), 0.0, 0, 0, [16, 14, 14], [16, 14, 14]);
                b.on(SWIM, C1).fin(&[vec3(s * 0.13, -0.05, 0.2), vec3(s * 0.32, -0.12, 0.06), vec3(s * 0.13, -0.08, 0.06)], shade(NAT, 0.8));
                b.fin(&[vec3(0.0, -0.05, -0.42), vec3(s * 0.12, -0.06, -0.6), vec3(s * 0.02, -0.06, -0.56)], shade(NAT, 0.8));
                b.on(SWIM, OWN);
            }
        }
        M::Dolphin | M::Whale => {
            let whale = m == M::Whale;
            b.swimmer(if whale { 0.12 } else { 0.1 }, if whale { 0.11 } else { 0.105 }, if whale { [120, 126, 130] } else { [214, 218, 220] });
            b.on(SWIM, C1);
            for s in [-1.0f32, 1.0] {
                b.fin(&[vec3(0.0, 0.0, -0.4), vec3(s * 0.15, 0.0, -0.54), vec3(s * 0.02, 0.0, -0.48)], NAT);
                b.fin(&[vec3(s * 0.08, -0.05, 0.22), vec3(s * 0.24, -0.1, 0.06), vec3(s * 0.08, -0.06, 0.1)], shade(NAT, 0.85));
            }
            let (h, z) = if whale { (0.035, -0.2) } else { (0.12, -0.02) };
            b.fin(&[vec3(0.0, 0.07, z + 0.1), vec3(0.0, 0.09 + h, z - 0.05), vec3(0.0, 0.06, z - 0.07)], shade(NAT, 0.85));
            if !whale {
                b.tube(vec3(0.0, -0.02, 0.46), vec3(0.0, -0.03, 0.57), 0.035, 0.018, 6, NAT, NAT);
            }
        }
        M::Sword => {
            let (h, t) = (vec3(-0.24, 0.5, 0.06), vec3(-0.24, 0.16, 0.66));
            let d = (t - h).normalize();
            b.on(ARM_R, OWN).tube(h - d * 0.14, h, 0.018, 0.018, 5, DARK, DARK);
            b.tube(h, t, 0.03, 0.012, 4, [196, 202, 210], WHITE);
            b.bx(h, vec3(0.085, 0.016, 0.02), STRAW);
        }
        M::Pick => {
            b.on(ARM_R, OWN).tube(vec3(-0.22, 0.51, -0.1), vec3(-0.22, 0.51, 0.5), 0.018, 0.016, 5, WOOD, WOOD);
            b.tube(vec3(-0.22, 0.51, 0.48), vec3(-0.22, 0.73, 0.4), 0.026, 0.006, 5, IRON, IRON);
            b.tube(vec3(-0.22, 0.51, 0.48), vec3(-0.22, 0.29, 0.4), 0.026, 0.006, 5, IRON, IRON);
        }
        M::Plough => {
            b.on(BODY, OWN).tube(vec3(0.0, 0.3, 0.55), vec3(0.0, 0.42, 1.9), 0.045, 0.035, 5, WOOD, WOOD);
            for s in [-1.0f32, 1.0] {
                b.tube(vec3(0.0, 0.22, 0.7), vec3(s * 0.2, 0.74, 0.22), 0.026, 0.022, 5, WOOD, WOOD);
            }
            b.tube(vec3(0.0, 0.34, 0.75), vec3(0.0, -0.08, 0.98), 0.07, 0.02, 4, IRON, IRON);
        }
        M::Rack => {
            b.on(BODY, OWN);
            for s in [-1.0f32, 1.0] {
                b.bx(vec3(s * 1.05, 0.55, 0.0), vec3(0.05, 0.55, 0.05), DARK);
                b.bx(vec3(s * 1.05, 0.04, 0.0), vec3(0.06, 0.04, 0.3), DARK);
            }
            b.bx(vec3(0.0, 0.88, 0.0), vec3(1.1, 0.04, 0.04), WOOD);
            b.bx(vec3(0.0, 0.2, 0.1), vec3(1.1, 0.03, 0.1), WOOD);
        }
        M::RackBow => {
            for s in [-1.0f32, 1.0] {
                b.on(BODY, OWN).tube(vec3(0.0, 0.8, 0.16), vec3(0.0, 0.8 + s * 0.52, 0.0), 0.02, 0.008, 4, [150, 104, 62], WOOD);
            }
        }
        M::RackSword => {
            b.on(BODY, OWN).tube(vec3(0.0, 0.96, 0.08), vec3(0.0, 0.24, 0.12), 0.036, 0.012, 4, [196, 202, 210], WHITE);
            b.tube(vec3(0.0, 0.96, 0.08), vec3(0.0, 1.12, 0.07), 0.02, 0.022, 5, DARK, DARK);
            b.bx(vec3(0.0, 0.96, 0.08), vec3(0.1, 0.018, 0.022), STRAW);
        }
        M::Mine => {
            // Timbered mouth in a shoulder of rock, with a barrow run and a heap of ore.
            b.on(BODY, OWN);
            for (k, (x, y, z, r)) in [(-2.1f32, 0.9f32, -0.3f32, 1.5f32), (2.1, 0.8, -0.4, 1.5), (0.0, 2.9, -1.0, 1.7), (-1.3, 2.4, -1.5, 1.5), (1.4, 2.3, -1.4, 1.6), (0.0, 1.4, -2.4, 2.2)].into_iter().enumerate() {
                b.blob(vec3(x, y, z), vec3(r, r * 0.86, r * 0.9), 0.2, 2, k as u32 + 3, [96, 92, 88], [160, 154, 144]);
            }
            b.bx(vec3(0.0, 1.0, 0.72), vec3(0.95, 1.05, 0.05), [16, 13, 12]);
            for s in [-1.0f32, 1.0] {
                b.bx(vec3(s * 1.0, 1.05, 0.95), vec3(0.14, 1.1, 0.16), WOOD);
                b.bx(vec3(s * 1.0, 1.0, 1.55), vec3(0.12, 1.02, 0.12), shade(WOOD, 0.9));
                b.bx(vec3(s * 0.32, 0.03, 2.4), vec3(0.04, 0.04, 1.7), DARK);
            }
            b.bx(vec3(0.0, 2.2, 0.95), vec3(1.3, 0.14, 0.18), WOOD);
            b.bx(vec3(0.0, 2.08, 1.55), vec3(1.2, 0.11, 0.14), shade(WOOD, 0.9));
            for z in [1.6f32, 2.4, 3.2, 4.0] {
                b.bx(vec3(0.0, 0.0, z), vec3(0.5, 0.03, 0.07), WOOD);
            }
            b.bx(vec3(0.0, 0.42, 3.3), vec3(0.36, 0.24, 0.5), shade(WOOD, 0.8));
            b.blob(vec3(0.0, 0.64, 3.3), vec3(0.34, 0.2, 0.46), 0.3, 1, 8, [92, 62, 50], [150, 98, 74]);
            b.blob(vec3(1.9, 0.1, 2.3), vec3(0.8, 0.55, 0.7), 0.3, 1, 9, [92, 62, 50], [150, 98, 74]);
        }
        M::Rubble => {
            b.on(BODY, OWN);
            for (k, (x, z, r)) in [(0.0f32, 0.0f32, 1.0f32), (1.3, 0.5, 0.65), (-1.2, 0.7, 0.75), (0.4, 1.4, 0.45), (-0.5, -1.2, 0.8)].into_iter().enumerate() {
                b.blob(vec3(x, r * 0.3, z), vec3(r, r * 0.8, r * 0.9), 0.25, 1, k as u32 + 20, [112, 108, 100], [180, 174, 160]);
            }
            for (x, y, z) in [(2.3f32, 0.2f32, -0.6f32), (2.3, 0.2, 0.1), (2.3, 0.6, -0.3), (2.9, 0.2, -0.3)] {
                b.bx(vec3(x, y, z), vec3(0.28, 0.2, 0.3), [172, 166, 152]);
            }
        }
        M::Wall => {
            // One long along z, outside towards +x; stretched to its length and to how far it is built.
            b.on(BODY, OWN).bx(vec3(0.0, -1.1, 0.0), vec3(0.72, 1.5, 0.5), shade(STONE, 0.82));
            b.bx(vec3(0.0, 1.6, 0.0), vec3(0.58, 1.3, 0.5), [150, 146, 136]);
            b.bx(vec3(0.42, 3.2, 0.0), vec3(0.16, 0.35, 0.5), [150, 146, 136]);
            for z in [-0.36f32, -0.12, 0.12, 0.36] {
                b.bx(vec3(0.42, 3.75, z), vec3(0.16, 0.24, 0.07), [164, 160, 149]);
            }
            for (k, y) in [0.75f32, 1.25, 1.75, 2.25, 2.6].into_iter().enumerate() {
                for j in 0..3 {
                    let r = hash2(k as i32, j, 5);
                    let z = (j as f32 + 0.2 + r * 0.6) / 3.0 - 0.5;
                    let c = shade(STONE, 0.86 + r * 0.34);
                    for s in [-1.0f32, 1.0] {
                        b.bx(vec3(s * 0.58, y, z), vec3(0.025, 0.14, 0.05 + r * 0.03), c);
                    }
                }
            }
        }
        M::Pier => {
            b.on(BODY, OWN).tube(vec3(0.0, -2.6, 0.0), vec3(0.0, 3.6, 0.0), 0.95, 0.8, 8, shade(STONE, 0.8), [160, 156, 145]);
        }
        M::Tower => {
            b.on(BODY, OWN).tube(vec3(0.0, -2.6, 0.0), vec3(0.0, 0.5, 0.0), 1.5, 1.4, 12, shade(STONE, 0.75), shade(STONE, 0.9));
            b.tube(vec3(0.0, 0.5, 0.0), vec3(0.0, 4.6, 0.0), 1.3, 1.22, 12, shade(STONE, 0.95), [160, 156, 145]);
            b.tube(vec3(0.0, 4.6, 0.0), vec3(0.0, 5.0, 0.0), 1.22, 1.5, 12, [146, 142, 132], [146, 142, 132]);
            for k in 0..8 {
                let a = k as f32 * 0.7854;
                b.boxr(vec3(a.cos() * 1.38, 5.32, a.sin() * 1.38), vec3(0.13, 0.36, 0.3), Mat3::from_rotation_y(-a), [164, 160, 149]);
            }
            for k in 0..3 {
                let a = k as f32 * 2.0944 + 0.4;
                b.boxr(vec3(a.cos() * 1.24, 2.9, a.sin() * 1.24), vec3(0.05, 0.42, 0.07), Mat3::from_rotation_y(-a), [30, 27, 25]);
            }
        }
        M::Gate => {
            // The arch over the way through; its towers and doors are models of their own.
            b.on(BODY, OWN).bx(vec3(0.0, 3.75, 0.0), vec3(0.62, 0.55, 0.5), [150, 146, 136]);
            for s in [-1.0f32, 1.0] {
                b.boxr(vec3(0.0, 3.05, s * 0.21), vec3(0.6, 0.3, 0.1), Mat3::from_rotation_x(s * 0.1), shade(STONE, 0.95));
            }
            for z in [-0.3f32, 0.0, 0.3] {
                b.bx(vec3(0.42, 4.5, z), vec3(0.16, 0.26, 0.07), [164, 160, 149]);
            }
        }
        M::Leaf => {
            b.on(BODY, OWN).bx(vec3(0.0, 1.5, 0.78), vec3(0.07, 1.5, 0.78), [122, 84, 54]);
            for y in [0.5f32, 1.5, 2.5] {
                b.bx(vec3(0.0, y, 0.78), vec3(0.1, 0.07, 0.76), [66, 66, 70]);
            }
        }
        M::Arrow => {
            b.on(BODY, OWN).tube(vec3(0.0, 0.0, -0.36), vec3(0.0, 0.0, 0.36), 0.012, 0.01, 4, WOOD, IRON);
            b.fin(&[vec3(0.0, -0.05, -0.36), vec3(0.0, 0.05, -0.36), vec3(0.0, 0.0, -0.18)], WHITE);
        }
        M::Bird => {
            b.on(BODY, C1).blob(Vec3::ZERO, vec3(0.055, 0.05, 0.17), 0.0, 0, 0, NAT, WHITE);
            for (p, s) in [(WING_L, 1.0f32), (WING_R, -1.0)] {
                b.on(p, C1);
                for up in [false, true] {
                    let mut q = [vec3(0.0, 0.02, 0.09), vec3(s * 0.4, 0.02, 0.0), vec3(s * 0.36, 0.02, -0.07), vec3(0.0, 0.02, -0.09)];
                    if up == (s > 0.0) { q.reverse(); }
                    b.poly(&q, NAT);
                }
            }
        }
        M::Pine => pine(b, false),
        M::PineFar => pine(b, true),
        M::Oak => broadleaf(b, false, 0),
        M::OakFar => broadleaf(b, false, 1),
        M::Birch => broadleaf(b, true, 0),
        M::BirchFar => broadleaf(b, true, 1),
        M::Stump => b.on(BODY, OWN).tube(vec3(0.0, -0.2, 0.0), vec3(0.0, 0.3, 0.0), 0.33, 0.26, 8, [92, 70, 50], [206, 170, 120]),
        M::Cottage => {
            b.house(2.2, 1.7, 1.75, 1.75, 4);
            b.door(vec3(-0.6, 0.0, 1.72), 0.36, 1.35);
            b.window(vec3(0.75, 1.05, 1.72), Vec3::Z);
            b.window(vec3(2.22, 1.05, 0.0), Vec3::X);
            b.window(vec3(0.5, 1.05, -1.72), Vec3::NEG_Z);
            b.chimney(vec3(1.35, 0.0, -0.75), 4.3);
        }
        M::Longhouse => {
            b.house(3.2, 1.8, 1.7, 1.8, 6);
            b.door(vec3(0.0, 0.0, 1.82), 0.42, 1.4);
            for x in [-2.1f32, 2.1] {
                b.window(vec3(x, 1.05, 1.82), Vec3::Z);
                b.window(vec3(x * 0.6, 1.05, -1.82), Vec3::NEG_Z);
            }
            b.window(vec3(-3.22, 1.05, 0.0), Vec3::NEG_X);
            b.chimney(vec3(-1.6, 0.0, -0.5), 4.35);
        }
        M::Tall => {
            b.house(2.0, 1.95, 3.1, 1.9, 3);
            b.on(BODY, OWN).bx(vec3(0.0, 1.72, 0.0), vec3(2.08, 0.1, 2.03), DARK);
            b.door(vec3(0.5, 0.0, 1.97), 0.38, 1.35);
            for x in [-0.95f32, 0.95] {
                b.window(vec3(x, 2.45, 1.97), Vec3::Z);
                b.window(vec3(x, 2.45, -1.97), Vec3::NEG_Z);
            }
            b.window(vec3(-0.95, 1.0, 1.97), Vec3::Z);
            b.window(vec3(2.02, 2.45, 0.0), Vec3::X);
            b.window(vec3(-2.02, 1.0, 0.0), Vec3::NEG_X);
            b.chimney(vec3(-1.2, 0.0, 0.7), 5.9);
        }
        M::Hall => {
            // Ridge runs front to back, so build it sideways and turn it.
            let from = b.v.len();
            b.house(5.0, 3.0, 2.5, 3.6, 7);
            for x in [-3.2f32, -1.1, 1.1, 3.2] {
                b.window(vec3(x, 1.5, 3.02), Vec3::Z);
                b.window(vec3(x, 1.5, -3.02), Vec3::NEG_Z);
            }
            for v in &mut b.v[from..] {
                v.p = [-v.p[2], v.p[1], v.p[0]];
                v.n = [v.n[2].saturating_neg(), v.n[1], v.n[0], 0];
            }
            b.door(vec3(0.0, 0.0, 5.02), 0.75, 1.9);
            b.window(vec3(0.0, 3.5, 5.03), Vec3::Z);
            for s in [-1.0f32, 1.0] {
                b.on(BODY, OWN).boxr(vec3(s * 0.45, 6.75, 5.5), vec3(0.09, 0.75, 0.07), rz(-s * 0.7), DARK);
                b.boxr(vec3(s * 0.45, 6.75, -5.5), vec3(0.09, 0.75, 0.07), rz(-s * 0.7), DARK);
                b.bx(vec3(s * 1.35, 1.0, 6.0), vec3(0.1, 1.05, 0.1), DARK);
            }
            b.bx(vec3(0.0, 2.1, 5.75), vec3(1.6, 0.08, 0.6), shade(WOOD, 0.8));
        }
        M::Smithy => {
            b.house(2.3, 1.5, 1.8, 1.4, 3);
            b.chimney(vec3(-1.5, 0.0, 0.0), 4.4);
            b.on(BODY, GLOW).bx(vec3(-0.6, 0.75, 1.52), vec3(0.55, 0.5, 0.05), [255, 130, 50]);
            b.on(BODY, OWN).tube(vec3(0.7, 0.0, 2.2), vec3(0.7, 0.42, 2.2), 0.2, 0.17, 7, DARK, WOOD);
            b.bx(vec3(0.7, 0.52, 2.2), vec3(0.24, 0.09, 0.1), [70, 72, 78]);
            for k in 0..6 {
                let y = 0.14 + (k / 3) as f32 * 0.25;
                b.tube(vec3(2.75, y, -1.1 + (k % 3) as f32 * 0.3), vec3(2.75, y, 0.9 + (k % 3) as f32 * 0.1), 0.13, 0.13, 6, [104, 78, 56], [206, 170, 120]);
            }
        }
        M::Barn => {
            let from = b.v.len();
            b.house(3.5, 2.6, 2.4, 2.9, 5);
            for v in &mut b.v[from..] {
                v.p = [-v.p[2], v.p[1], v.p[0]];
                v.n = [v.n[2].saturating_neg(), v.n[1], v.n[0], 0];
                if v.k[1] == C1 { v.k[1] = OWN; v.c = [138, 92, 60, 255]; }
            }
            b.door(vec3(0.0, 0.0, 3.52), 1.05, 2.2);
            b.on(BODY, OWN).bx(vec3(0.0, 3.4, 3.54), vec3(0.45, 0.5, 0.06), DARK);
            b.blob(vec3(2.2, 0.35, 4.2), vec3(0.8, 0.6, 0.7), 0.1, 1, 4, shade(STRAW, 0.7), STRAW);
        }
        M::Mill => {
            b.on(BODY, OWN).tube(vec3(0.0, -0.6, 0.0), vec3(0.0, 1.0, 0.0), 2.25, 2.05, 12, shade(STONE, 0.8), STONE);
            b.on(BODY, C1).tube(vec3(0.0, 1.0, 0.0), vec3(0.0, 5.4, 0.0), 1.95, 1.3, 12, shade(NAT, 0.9), WHITE);
            b.on(BODY, C2).tube(vec3(0.0, 5.3, 0.0), vec3(0.0, 6.9, 0.0), 1.65, 0.05, 12, shade(NAT, 0.7), NAT);
            b.on(BODY, OWN).tube(vec3(0.0, 5.0, 1.0), vec3(0.0, 5.0, 2.0), 0.13, 0.13, 6, DARK, DARK);
            b.door(vec3(0.0, 0.0, 2.1), 0.42, 1.5);
            b.window(vec3(0.0, 3.2, 1.62), Vec3::Z);
        }
        M::Sails => {
            for k in 0..4 {
                let r = rz(k as f32 * 1.5708 + 0.4);
                let c = vec3(0.0, 5.0, 2.0);
                b.on(SAIL, OWN).boxr(c + r * vec3(0.0, 1.8, 0.0), vec3(0.05, 1.8, 0.04), r, DARK);
                b.on(SAIL, OWN).boxr(c + r * vec3(0.33, 2.1, 0.0), vec3(0.3, 1.4, 0.015), r, [226, 214, 188]);
                for j in 0..5 {
                    b.boxr(c + r * vec3(0.33, 0.9 + j as f32 * 0.6, 0.02), vec3(0.32, 0.025, 0.02), r, WOOD);
                }
            }
        }
        M::Well => {
            b.on(BODY, OWN).tube(vec3(0.0, -0.2, 0.0), vec3(0.0, 0.6, 0.0), 0.62, 0.58, 10, shade(STONE, 0.8), STONE);
            b.tube(vec3(0.0, 0.6, 0.0), vec3(0.0, 0.61, 0.0), 0.42, 0.42, 10, [30, 40, 50], [30, 44, 56]);
            for s in [-1.0f32, 1.0] {
                b.bx(vec3(s * 0.55, 0.95, 0.0), vec3(0.06, 0.8, 0.06), DARK);
            }
            b.tube(vec3(-0.55, 1.4, 0.0), vec3(0.55, 1.4, 0.0), 0.07, 0.07, 6, WOOD, WOOD);
            b.on(BODY, C2).roof(vec3(0.0, 1.7, 0.0), 0.85, 0.7, 0.55, 0.08);
        }
        M::Jetty => {
            b.on(BODY, OWN);
            for k in 0..22 {
                b.bx(vec3((k % 3) as f32 * 0.02, 0.55, -4.4 + k as f32 * 0.42), vec3(0.85, 0.05, 0.19), shade(WOOD, 0.85 + (k * 7 % 5) as f32 * 0.07));
            }
            for k in 0..5 {
                for s in [-1.0f32, 1.0] {
                    b.tube(vec3(s * 0.8, -3.0, -4.0 + k as f32 * 2.1), vec3(s * 0.8, 0.95, -4.0 + k as f32 * 2.1), 0.1, 0.09, 6, DARK, WOOD);
                }
            }
        }
        M::Stall => {
            b.on(BODY, OWN).bx(vec3(0.0, 0.6, 0.0), vec3(1.2, 0.05, 0.5), WOOD);
            for (x, z) in [(-1.15, -0.55), (1.15, -0.55), (-1.15, 0.55), (1.15, 0.55)] {
                b.bx(vec3(x, 0.85, z), vec3(0.05, 0.9, 0.05), DARK);
            }
            for k in 0..6 {
                let x = -1.05 + k as f32 * 0.42;
                b.on(BODY, if k % 2 == 0 { C2 } else { OWN }).boxr(vec3(x, 1.85, 0.0), vec3(0.21, 0.025, 0.85), rx(0.22), [236, 226, 204]);
            }
            b.on(BODY, OWN);
            for (k, c) in [[190, 60, 44], [212, 164, 60], [120, 150, 70], [196, 110, 60]].into_iter().enumerate() {
                b.blob(vec3(-0.8 + k as f32 * 0.53, 0.72, 0.05), vec3(0.2, 0.12, 0.26), 0.2, 1, k as u32, shade(c, 0.7), c);
            }
        }
        M::Scaffold => {
            b.on(BODY, OWN);
            for (x, z) in [(-2.7, -2.4), (2.7, -2.4), (-2.7, 2.4), (2.7, 2.4), (0.0, 2.4), (0.0, -2.4)] {
                b.tube(vec3(x, 0.0, z), vec3(x, 3.8, z), 0.06, 0.05, 5, WOOD, WOOD);
            }
            for y in [1.5f32, 2.9] {
                for z in [-2.4f32, 2.4] {
                    b.bx(vec3(0.0, y, z), vec3(2.9, 0.04, 0.22), shade(WOOD, 1.1));
                }
            }
            for k in 0..5 {
                b.bx(vec3(3.6, 0.08 + k as f32 * 0.1, 0.0), vec3(0.3, 0.045, 1.2), shade(WOOD, 0.9 + (k % 2) as f32 * 0.2));
            }
        }
        M::Bridge => {
            // One unit long; stretched to span the river.
            b.on(BODY, OWN);
            let arch = |z: f32| 0.9 * (1.0 - 4.0 * z * z);
            for k in 0..18 {
                let z = -0.5 + (k as f32 + 0.5) / 18.0;
                b.bx(vec3(0.0, arch(z) - 0.07, z), vec3(1.6, 0.07, 0.026), shade(WOOD, 0.85 + (k * 7 % 5) as f32 * 0.07));
                for s in [-1.0f32, 1.0] {
                    b.bx(vec3(s * 1.55, arch(z) + 0.62, z), vec3(0.06, 0.05, 0.029), DARK);
                    b.bx(vec3(s * 1.4, arch(z) - 0.24, z), vec3(0.12, 0.13, 0.029), DARK);
                    if k % 3 == 1 {
                        b.bx(vec3(s * 1.55, arch(z) + 0.3, z), vec3(0.06, 0.36, 0.006), DARK);
                    }
                    if k == 5 || k == 12 {
                        b.bx(vec3(s * 1.35, arch(z) - 1.9, z), vec3(0.13, 1.8, 0.013), DARK);
                    }
                }
            }
        }
        M::Bonfire => {
            for k in 0..8 {
                let a = k as f32 * 0.785;
                b.on(BODY, OWN).tube(vec3(a.cos() * 0.62, 0.0, a.sin() * 0.62), vec3(a.cos() * 0.06, 0.95, a.sin() * 0.06), 0.085, 0.05, 5, [88, 62, 44], [40, 30, 26]);
                let a = a + 0.39;
                b.blob(vec3(a.cos() * 0.95, 0.06, a.sin() * 0.95), vec3(0.17, 0.12, 0.15), 0.15, 0, k, shade(STONE, 0.6), STONE);
            }
        }
        M::Monument => {
            const PALE: C = [186, 182, 170];
            b.on(BODY, OWN).bx(vec3(0.0, -0.1, 0.0), vec3(1.2, 0.3, 1.2), shade(STONE, 0.92));
            b.bx(vec3(0.0, 0.33, 0.0), vec3(0.92, 0.15, 0.92), STONE);
            b.bx(vec3(0.0, 1.05, 0.0), vec3(0.6, 0.6, 0.6), PALE);
            b.bx(vec3(0.0, 1.7, 0.0), vec3(0.72, 0.09, 0.72), shade(PALE, 0.95));
            b.bx(vec3(0.0, 1.1, 0.605), vec3(0.4, 0.3, 0.012), [92, 82, 66]);
            for y in [0.96f32, 1.1, 1.24] {
                b.bx(vec3(0.0, y, 0.62), vec3(0.3, 0.018, 0.006), [206, 176, 104]);
            }
        }
        M::Statue => {
            // A captain in stone, hands on a sword that points to the ground. Stands on the monument.
            const PALE: C = [186, 182, 170];
            let old = shade(PALE, 0.86);
            b.on(BODY, OWN);
            for s in [-1.0f32, 1.0] {
                b.tube(vec3(s * 0.17, 1.79, 0.0), vec3(s * 0.13, 2.65, 0.0), 0.13, 0.15, 8, old, PALE);
                b.bx(vec3(s * 0.18, 1.84, 0.07), vec3(0.1, 0.07, 0.19), old);
                b.tube(vec3(s * 0.36, 3.26, 0.0), vec3(s * 0.38, 2.86, 0.14), 0.1, 0.085, 7, PALE, old);
                b.tube(vec3(s * 0.38, 2.86, 0.14), vec3(s * 0.05, 2.72, 0.42), 0.085, 0.07, 7, old, PALE);
                b.blob(vec3(s * 0.33, 3.3, 0.0), vec3(0.15, 0.13, 0.15), 0.0, 1, 3, old, PALE);
            }
            b.tube(vec3(0.0, 2.45, 0.0), vec3(0.0, 2.8, 0.0), 0.32, 0.25, 10, old, PALE);
            b.tube(vec3(0.0, 2.8, 0.0), vec3(0.0, 3.36, 0.0), 0.25, 0.3, 10, PALE, PALE);
            b.poly(&[vec3(-0.36, 3.36, -0.2), vec3(0.36, 3.36, -0.2), vec3(0.5, 1.95, -0.42), vec3(-0.5, 1.95, -0.42)], old);
            b.poly(&[vec3(-0.5, 1.95, -0.42), vec3(0.5, 1.95, -0.42), vec3(0.36, 3.36, -0.2), vec3(-0.36, 3.36, -0.2)], old);
            b.blob(vec3(0.0, 3.62, 0.02), vec3(0.17, 0.21, 0.18), 0.0, 2, 5, old, PALE);
            b.tube(vec3(0.0, 3.64, 0.0), vec3(0.0, 3.92, 0.0), 0.215, 0.05, 10, old, shade(PALE, 1.05));
            b.bx(vec3(0.0, 2.24, 0.44), vec3(0.045, 0.46, 0.018), [150, 154, 156]);
            b.bx(vec3(0.0, 2.68, 0.44), vec3(0.2, 0.03, 0.035), old);
            b.tube(vec3(0.0, 2.7, 0.44), vec3(0.0, 2.9, 0.44), 0.03, 0.04, 6, old, PALE);
            // Flowers laid on the step.
            for (k, (x, z, c)) in [(-0.45f32, 0.76f32, [206u8, 62u8, 56u8]), (-0.2, 0.82, [236, 214, 120]), (0.1, 0.78, [226, 226, 232]), (0.36, 0.82, [120, 128, 214]), (0.58, 0.74, [206, 62, 56])].into_iter().enumerate() {
                b.blob(vec3(x, 0.52, z), vec3(0.11, 0.07, 0.09), 0.3, 1, k as u32 + 40, [70, 104, 52], c);
            }
        }
        M::Grave => {
            b.on(BODY, OWN).boxr(vec3(0.0, 0.3, 0.0), vec3(0.22, 0.36, 0.055), rx(0.05), STONE);
            b.blob(vec3(0.0, 0.0, 0.62), vec3(0.26, 0.1, 0.55), 0.08, 1, 2, [96, 84, 60], [118, 126, 78]);
        }
        M::Fence => {
            b.on(BODY, OWN);
            for y in [0.32f32, 0.62] {
                b.bx(vec3(0.0, y, 0.0), vec3(0.8, 0.035, 0.025), shade(WOOD, 1.1));
            }
            b.bx(vec3(-0.78, 0.35, 0.0), vec3(0.045, 0.45, 0.045), WOOD);
        }
        M::Tent => {
            for s in [-1.0f32, 1.0] {
                for up in [false, true] {
                    let mut q = [vec3(s * 0.85, 0.0, -0.9), vec3(s * 0.85, 0.0, 0.9), vec3(0.0, 1.2, 0.8), vec3(0.0, 1.2, -0.8)];
                    if up == (s > 0.0) { q.reverse(); }
                    if up { q = q.map(|p| p * 0.97); }
                    b.on(BODY, C1).poly(&q, if up { shade(NAT, 0.6) } else { NAT });
                }
            }
            for z in [-0.78f32, 0.78] {
                b.on(BODY, OWN).tube(vec3(0.0, 0.0, z), vec3(0.0, 1.32, z), 0.03, 0.03, 5, WOOD, WOOD);
            }
            b.on(BODY, C2).bx(vec3(0.0, 1.22, 0.0), vec3(0.04, 0.03, 0.8), NAT);
        }
        M::Bench => {
            b.on(BODY, OWN).bx(vec3(0.0, 0.3, 0.0), vec3(0.75, 0.04, 0.16), WOOD);
            for s in [-1.0f32, 1.0] {
                b.bx(vec3(s * 0.55, 0.14, 0.0), vec3(0.06, 0.14, 0.13), DARK);
            }
        }
        M::OakTiny => broadleaf(b, false, 2),
        M::BirchTiny => broadleaf(b, true, 2),
        M::Bush => bush(b),
        M::Crop => crop(b),
        M::Stook => {
            for k in 0..4 {
                let a = k as f32 * 1.57 + 0.5;
                b.on(BODY, OWN).tube(vec3(a.cos() * 0.32, 0.0, a.sin() * 0.32), vec3(a.cos() * 0.05, 0.78, a.sin() * 0.05), 0.17, 0.09, 6, shade(STRAW, 0.7), STRAW);
                b.tube(vec3(a.cos() * 0.05, 0.72, a.sin() * 0.05), vec3(-a.cos() * 0.1, 1.05, -a.sin() * 0.1), 0.07, 0.16, 6, STRAW, [236, 208, 132]);
            }
        }
        M::Rock => b.on(BODY, OWN).blob(vec3(0.0, 0.1, 0.0), vec3(0.6, 0.48, 0.52), 0.25, 1, 5, [96, 94, 90], [166, 162, 152]),
        M::Pole => {
            b.on(BODY, OWN).tube(vec3(0.0, 0.0, 0.0), vec3(0.0, 5.2, 0.0), 0.07, 0.05, 6, WOOD, WOOD);
            b.on(FLAG, C2);
            for k in 0..7 {
                let (z0, z1) = (-0.05 - k as f32 * 0.24, -0.05 - (k + 1) as f32 * 0.24);
                for s in [0.0f32, 1.0] {
                    let x = s * 0.012;
                    let mut q = [vec3(x, 4.1, z0), vec3(x, 4.1, z1), vec3(x, 5.05, z1), vec3(x, 5.05, z0)];
                    if s == 0.0 { q.reverse(); }
                    b.poly(&q, WHITE);
                }
            }
        }
    }
    o
}
