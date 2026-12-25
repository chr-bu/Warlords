//! Turns the state of the simulation into a list of things to draw.
use super::mesh::M;
use super::*;
use crate::sim::*;
use crate::util::*;
use glam::{Vec2, vec2, vec4};

fn look_at(eye: Vec3, to: Vec3, up: Vec3) -> Mat4 {
    let f = (to - eye).normalize();
    let r = f.cross(up).normalize();
    let u = r.cross(f);
    Mat4::from_cols(vec4(r.x, u.x, -f.x, 0.0), vec4(r.y, u.y, -f.y, 0.0), vec4(r.z, u.z, -f.z, 0.0), vec4(-r.dot(eye), -u.dot(eye), f.dot(eye), 1.0))
}
/// Infinite far plane with depth 1 at `near` and 0 at infinity, for even precision.
fn perspective(fov: f32, aspect: f32, near: f32) -> Mat4 {
    let k = 1.0 / (fov * 0.5).tan();
    Mat4::from_cols(vec4(k / aspect, 0.0, 0.0, 0.0), vec4(0.0, k, 0.0, 0.0), vec4(0.0, 0.0, 0.0, -1.0), vec4(0.0, 0.0, near, 0.0))
}
fn ortho(l: f32, r: f32, b: f32, t: f32, n: f32, f: f32) -> Mat4 {
    Mat4::from_cols(vec4(2.0 / (r - l), 0.0, 0.0, 0.0), vec4(0.0, 2.0 / (t - b), 0.0, 0.0), vec4(0.0, 0.0, 1.0 / (n - f), 0.0), vec4((l + r) / (l - r), (t + b) / (b - t), n / (n - f), 1.0))
}

#[derive(Clone)]
pub struct Camera {
    pub at: Vec2,
    pub y: f32,
    pub yaw: f32,
    pub dist: f32,
    pub tilt: f32, // extra pitch chosen by the player
}

impl Camera {
    pub fn pitch(&self) -> f32 {
        let far = sstep(12.0, 420.0, self.dist);
        (lerp(0.36, 1.02, far) + self.tilt).clamp(0.08, 1.5)
    }
    pub fn eye(&self, w: &crate::world::World) -> Vec3 {
        let p = self.pitch();
        let back = vec2(self.yaw.sin(), self.yaw.cos());
        let f = vec3(self.at.x, self.y + 1.0, self.at.y);
        let mut e = f + vec3(back.x * p.cos(), p.sin(), back.y * p.cos()) * self.dist;
        let g = w.h(vec2(e.x, e.z)).max(0.0) + 1.6;
        e.y = e.y.max(g);
        e
    }
    pub fn matrix(&self, w: &crate::world::World, aspect: f32) -> (Mat4, Vec3) {
        let e = self.eye(w);
        let f = vec3(self.at.x, self.y + 1.0, self.at.y);
        let v = look_at(e, f, Vec3::Y);
        let fov: f32 = if aspect > 2.4 { 0.50 } else { 0.62 };
        (perspective(fov, aspect, 0.4) * v, e)
    }
}

pub struct Flock {
    pub c: Vec3,
    pub dir: f32,
    pub n: u32,
    pub life: f32,
    pub up: f32,
    pub gull: bool,
}

/// Things that exist only to be looked at.
#[derive(Default)]
pub struct Decor {
    pub flocks: Vec<Flock>,
    pub time: f32,
    pub rng: Option<Rng>,
    pub rocks: Vec<(Vec2, f32)>,
    pub fences: Vec<(Vec2, f32)>,
    pub walk: Vec<f32>, // gait phase by person
    pub beast_walk: Vec<f32>,
    pub bushes: Vec<(Vec2, f32)>,
    pub wind: f32,  // strength: 0.3 a breath, 1 fresh, 1.4 stormy
    pub blown: f32, // how far the air has moved, m
}

fn rgb(c: [u8; 3]) -> [u8; 4] {
    [c[0], c[1], c[2], 255]
}
const SKINS: [[u8; 3]; 5] = [[236, 196, 164], [226, 178, 142], [204, 152, 114], [168, 118, 84], [240, 206, 180]];
const CLOTH: [[u8; 3]; 14] = [
    [150, 72, 56], [92, 112, 74], [186, 150, 92], [96, 92, 124], [178, 104, 62], [120, 86, 64], [84, 122, 128], [196, 178, 140],
    [138, 116, 58], [116, 66, 80], [164, 144, 118], [70, 92, 104], [190, 122, 84], [142, 148, 110],
];
const TROUSER: [[u8; 3]; 5] = [[96, 78, 60], [74, 68, 66], [118, 100, 76], [84, 88, 84], [66, 56, 52]];
const WALL: [[u8; 3]; 6] = [[232, 220, 192], [224, 204, 168], [214, 186, 146], [236, 230, 214], [222, 196, 172], [206, 206, 186]];
const ROOF: [[u8; 3]; 6] = [[172, 138, 84], [158, 118, 74], [186, 152, 96], [142, 100, 72], [150, 128, 92], [164, 96, 66]];

fn mix3(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    a.lerp(b, t.clamp(0.0, 1.0))
}

impl Decor {
    pub fn new(s: &Sim) -> Decor {
        let mut r = Rng::new(s.world.seed as u64 + 5);
        let mut d = Decor::default();
        for _ in 0..60000 {
            let p = vec2(r.range(10.0, 1010.0), r.range(10.0, 1010.0));
            let h = s.world.h(p);
            if h < 0.2 || s.world.occ_at(p) != 0 || s.world.is_water(p) {
                continue;
            }
            let sl = s.world.slope(p);
            if r.chance(sstep(0.25, 0.8, sl) * 0.10 + sstep(24.0, 40.0, h) * 0.12 + 0.012) {
                d.rocks.push((p, r.range(0.3, 1.0) * (1.0 + sl)));
            } else if h > 1.2 && h < 26.0 && sl < 0.35 && s.world.wear_at(p) < 0.05 && r.chance(0.09 * sstep(0.45, 0.7, fbm(p.x * 0.03, p.y * 0.03, 3, 77))) {
                d.bushes.push((p, r.range(0.7, 1.35)));
            }
        }
        for v in &s.villages {
            // Hurdles round the sheepfold, with a gap to go in and out.
            for k in 0..30 {
                let a = k as f32 / 32.0 * 6.283;
                let p = v.pasture + Vec2::from_angle(a) * 8.2;
                if !s.world.is_water(p) && s.world.wear_at(p) < 0.4 && v.pasture != v.c {
                    d.fences.push((p, -a));
                }
            }
        }
        d.rng = Some(r);
        d
    }

    pub fn update(&mut self, s: &mut Sim, dt: f32, cam: &Camera) {
        self.time += dt;
        let t = self.time;
        let aim = 0.5 + 0.35 * s.cloud + 0.3 * s.wet + 0.16 * (t * 0.043).sin() + 0.12 * (t * 0.101 + 2.0).sin();
        let aim = if s.sky == Sky::Mist { 0.25 } else { aim.clamp(0.25, 1.35) };
        self.wind = if self.wind == 0.0 { aim } else { self.wind + (aim - self.wind) * (dt * 0.25).min(1.0) };
        self.blown = (self.blown + dt * (1.5 + 6.0 * self.wind)) % 20000.0;
        let r = self.rng.get_or_insert_with(|| Rng::new(1));
        for p in s.startled.drain(..) {
            if (p - cam.at).length() < 160.0 && self.flocks.len() < 9 {
                let y = s.world.h(p) + 4.0;
                self.flocks.push(Flock { c: vec3(p.x, y, p.y), dir: r.f() * 6.28, n: 5 + r.below(8) as u32, life: 16.0, up: 2.6, gull: false });
            }
        }
        let day = (6.0..20.0).contains(&s.hour());
        if day && self.flocks.len() < 7 && r.chance(dt * 0.25) {
            let p = cam.at + Vec2::from_angle(r.f() * 6.28) * (30.0 + r.f() * (60.0 + cam.dist));
            let h = s.world.h(p);
            let gull = h < 1.5;
            self.flocks.push(Flock { c: vec3(p.x, h.max(0.0) + 10.0 + r.f() * 10.0, p.y), dir: r.f() * 6.28, n: if gull { 3 + r.below(6) as u32 } else { 6 + r.below(14) as u32 }, life: 45.0, up: 0.0, gull });
        }
        let t = self.time;
        for f in &mut self.flocks {
            f.life -= dt;
            f.up *= 1.0 - dt * 0.35;
            f.dir += (t * 0.31 + f.n as f32).sin() * dt * if f.gull { 0.5 } else { 0.25 };
            let v = if f.gull { 4.0 } else { 6.5 };
            f.c += vec3(f.dir.sin() * v, f.up, f.dir.cos() * v) * dt;
            let low = s.world.h(vec2(f.c.x, f.c.z)).max(0.0) + 7.5;
            f.c.y += (low - f.c.y).max(0.0) * dt * 2.0;
        }
        self.flocks.retain(|f| f.life > 0.0);
    }
}

/// Sun height and direction for an hour of the day; days are longer in summer.
fn sun_at(day: f32) -> (Vec3, f32) {
    let year = (day % YEAR) / YEAR;
    let len = 0.57 + 0.13 * ((year - 0.125) * 6.2832).sin();
    let h = day.fract();
    let x = (h - 0.5) / len; // -0.5 at sunrise, 0.5 at sunset
    let alt = (x * std::f32::consts::PI).cos();
    let top = 0.82 + 0.22 * ((year - 0.125) * 6.2832).sin();
    let el = alt * top;
    let az = x * 2.9 + 0.35;
    (vec3(-az.sin() * el.cos(), el.sin(), az.cos() * el.cos() * 0.75 + 0.15).normalize(), el)
}

/// The same gusts as `wind` in shader.wgsl.
fn gust(p: Vec2, blown: f32, strength: f32) -> f32 {
    let fr = |x: f32| x - x.floor();
    let h1 = |x: f32, y: f32| {
        let q = vec3(fr(x * 0.1031), fr(y * 0.1031), fr(x * 0.1031));
        let q = q + q.dot(vec3(q.y, q.z, q.x) + 33.33);
        fr((q.x + q.y) * q.z)
    };
    let vn = |x: f32, y: f32| {
        let (i, j) = (x.floor(), y.floor());
        let s = |f: f32| f * f * (3.0 - 2.0 * f);
        let (u, v) = (s(x - i), s(y - j));
        lerp(lerp(h1(i, j), h1(i + 1.0, j), u), lerp(h1(i, j + 1.0), h1(i + 1.0, j + 1.0), u), v)
    };
    let wd = vec2(0.894, 0.447);
    let q = p - wd * blown;
    let front = vn(q.dot(wd) * 0.055, q.dot(vec2(-wd.y, wd.x)) * 0.02);
    strength * (0.22 + 1.15 * front * front + 0.3 * vn(q.x * 0.17, q.y * 0.17))
}

pub struct Extra {
    pub borders: f32,
    pub alpha: f32,
}

pub fn build(s: &Sim, d: &mut Decor, cam: &Camera, size: (u32, u32), dt: f32, x: &Extra) -> Scene {
    let aspect = size.0 as f32 / size.1 as f32;
    let (vp, eye) = cam.matrix(&s.world, aspect);
    let fr = Frustum::new(&vp);
    let f = |v: Vec3, w: f32| vec4(v.x, v.y, v.z, w);
    let t = d.time;

    // ------------------------------------------------ light and season
    let (sd, el) = sun_at(s.day);
    let dayl = sstep(-0.10, 0.22, el);
    let golden = sstep(-0.12, 0.02, el) * (1.0 - sstep(0.10, 0.50, el));
    let gloom = s.cloud * 0.75;
    let night = 1.0 - sstep(-0.12, 0.14, el);
    let sunny = mix3(vec3(1.0, 0.93, 0.80), vec3(1.0, 0.56, 0.26), golden) * dayl * (1.0 - gloom * 0.72) * 1.85;
    let moon = vec3(0.34, 0.46, 0.78) * night * 0.56 * (1.0 - gloom * 0.5);
    let day_sky = mix3(vec3(0.20, 0.40, 0.74), vec3(0.50, 0.55, 0.60), gloom);
    let zen = mix3(vec3(0.034, 0.054, 0.115), day_sky, dayl) + vec3(0.05, 0.02, 0.025) * golden;
    let day_hor = mix3(vec3(0.62, 0.74, 0.86), vec3(0.66, 0.69, 0.72), gloom);
    let hor = mix3(vec3(0.045, 0.065, 0.13), day_hor, dayl) + vec3(0.42, 0.18, 0.06) * golden * (1.0 - gloom * 0.7);
    let dir = if el > -0.03 { sd } else { vec3(-0.45, 0.72, 0.5).normalize() };
    let dir = vec3(dir.x, dir.y.max(0.10), dir.z).normalize();
    let lightc = if el > -0.03 { sunny + moon * 0.3 } else { moon };
    let fade = if el > -0.03 { sstep(-0.03, 0.05, el).max(0.05) } else { sstep(-0.03, -0.09, el) };

    // Season colours, blended through the eight days of the year.
    let y = s.day % YEAR;
    let ring = |c: [Vec3; 8]| {
        let k = y - 0.5;
        let i = k.floor();
        let a = c[i.rem_euclid(8.0) as usize];
        a.lerp(c[(i + 1.0).rem_euclid(8.0) as usize], sstep(0.0, 1.0, k - i))
    };
    let c = |r: f32, g: f32, b: f32| vec3(r, g, b);
    let g1 = ring([c(0.17, 0.25, 0.07), c(0.15, 0.28, 0.065), c(0.16, 0.27, 0.06), c(0.20, 0.26, 0.07), c(0.25, 0.24, 0.075), c(0.25, 0.21, 0.085), c(0.21, 0.19, 0.10), c(0.17, 0.18, 0.09)]);
    let g2 = ring([c(0.24, 0.30, 0.10), c(0.22, 0.34, 0.08), c(0.26, 0.33, 0.085), c(0.33, 0.33, 0.11), c(0.36, 0.30, 0.12), c(0.33, 0.27, 0.14), c(0.27, 0.23, 0.14), c(0.22, 0.22, 0.12)]);
    let l1 = ring([c(0.17, 0.28, 0.07), c(0.12, 0.25, 0.055), c(0.085, 0.19, 0.045), c(0.09, 0.18, 0.045), c(0.42, 0.24, 0.05), c(0.42, 0.13, 0.035), c(0.25, 0.12, 0.05), c(0.20, 0.16, 0.06)]);
    let l2 = ring([c(0.25, 0.36, 0.10), c(0.17, 0.32, 0.07), c(0.13, 0.25, 0.06), c(0.15, 0.24, 0.06), c(0.58, 0.40, 0.07), c(0.60, 0.26, 0.05), c(0.30, 0.17, 0.07), c(0.24, 0.22, 0.08)]);
    let cr = ring([c(0.22, 0.34, 0.08), c(0.20, 0.38, 0.08), c(0.30, 0.42, 0.10), c(0.62, 0.50, 0.16), c(0.76, 0.56, 0.18), c(0.70, 0.50, 0.17), c(0.45, 0.36, 0.18), c(0.3, 0.3, 0.12)]);
    // Leaves on the trees, flowers in the grass.
    let leaf = ring([c(0.93, 0.75, 0.), c(1.2, 1.0, 0.), c(1.2, 1.0, 0.), c(1.15, 0.8, 0.), c(1.0, 0.25, 0.), c(0.62, 0., 0.), c(0.03, 0., 0.), c(0.08, 0., 0.)]);

    let mist = if s.sky == Sky::Mist { 1.0 } else { 0.0 } * sstep(0.02, 0.1, s.wet);
    // Thinner from high up, so that the whole land stays readable.
    let fog = (0.00055 + 0.0009 * s.wet + 0.006 * mist + 0.0004 * golden + 0.0004 * night) * lerp(1.0, 0.35, sstep(120.0, 420.0, cam.dist));
    let focus = vec3(cam.at.x, cam.y, cam.at.y);
    let r0 = (cam.dist * 0.62).clamp(16.0, 300.0) * (aspect / 1.78).clamp(1.0, 1.5);
    let radii = [r0, r0 * 2.7, (r0 * 7.5).min(900.0)];
    let sh = radii.map(|r| {
        let v = look_at(Vec3::ZERO, -dir, if dir.y > 0.98 { Vec3::X } else { Vec3::Y });
        let mut q = v.transform_point3(focus);
        let texel = 2.0 * r / SHADOW as f32;
        q = (q / texel).floor() * texel;
        let deep = r * 1.5 + 160.0;
        ortho(q.x - r, q.x + r, q.y - r, q.y + r, -q.z - deep, -q.z + deep) * v
    });
    let mut g = Globals {
        vp,
        ivp: vp.inverse(),
        sh,
        cam: f(eye, t % 7200.0),
        focus: f(focus, cam.dist),
        sun: f(dir, fade),
        sunc: f(lightc, night),
        skyc: f(zen * 0.66, s.snow),
        horc: f(hor * 0.66, s.wet),
        ambg: f(mix3(vec3(0.03, 0.035, 0.05), vec3(0.20, 0.19, 0.14), dayl), s.cloud),
        fog: vec4(fog, 0.035, leaf.x, d.wind),
        grass1: f(g1, x.borders),
        grass2: f(g2, 0.0),
        leaf1: f(l1, 0.0),
        leaf2: f(l2, leaf.y),
        crop: f(cr, d.blown),
        misc: vec4(radii[0], radii[1], radii[2], if s.sky == Sky::Snow { 2.0 } else if s.sky == Sky::Rain { 1.0 } else { 0.0 }),
        screen: vec4(size.0 as f32, size.1 as f32, 0.0, el),
        realms: REALM_RGB.map(|c| vec4(c[0] as f32, c[1] as f32, c[2] as f32, 255.0) / 255.0).map(|c| vec4(c.x.powf(2.2), c.y.powf(2.2), c.z.powf(2.2), 1.0)),
        lights: [[Vec4::ZERO; 2]; 32],
    };

    // ------------------------------------------------ things
    let mut b: Vec<Vec<Inst>> = vec![vec![]; M::ALL.len()];
    let mut puffs: Vec<[f32; 8]> = vec![];
    let mut lights: Vec<(f32, [Vec4; 2])> = vec![];
    let plain = |p: Vec3, yaw: f32, sc: Vec3, an: u32| Inst { p, yaw, s: sc, ph: 0.0, c1: [255; 4], c2: [255; 4], c3: [255; 4], an };
    let ground = |p: Vec2| vec3(p.x, s.world.h(p), p.y);
    // Shadows of things just outside the picture still fall into it.
    let sees = |p: Vec3, r: f32| fr.sees(p, r + 14.0);
    let day = s.day;

    let bloom = (1.0 - sstep(0.9, 1.7, y)) * sstep(0.0, 0.2, y);
    let fall = sstep(4.0, 4.6, y) * (1.0 - sstep(6.2, 6.8, y));
    let mut drift = 0;
    for tr in &s.world.trees {
        let p = ground(tr.p);
        let q = (p - eye).length();
        if q > 1500.0 || !sees(p + Vec3::Y * 3.0, 4.0) {
            continue;
        }
        let yaw = tr.size * 40.0;
        if tr.stump {
            if q < 260.0 {
                b[M::Stump as usize].push(plain(p, yaw, Vec3::splat(tr.size), 30));
            }
            continue;
        }
        let k = tr.size * tr.growth(day);
        let lod = if q < 75.0 { 0 } else if q < 240.0 { 1 } else { 2 };
        let m = match tr.kind {
            0 => [M::Pine, M::PineFar, M::PineFar][lod],
            1 => [M::Oak, M::OakFar, M::OakTiny][lod],
            _ => [M::Birch, M::BirchFar, M::BirchTiny][lod],
        };
        let mut i = plain(p, yaw, vec3(k, k * (0.9 + (tr.size * 13.0).fract() * 0.25), k), 30);
        i.ph = gust(tr.p, d.blown, d.wind).max(0.001);
        // Now and then a wild cherry, white or pink in spring.
        let odd = (tr.size * 977.0).fract();
        let cherry = tr.kind == 1 && odd < 0.14;
        if cherry && bloom > 0.0 {
            i.c1 = if odd < 0.07 { [250, 206, 218, 0] } else { [250, 244, 236, 0] };
            i.c1[3] = (255.0 * (1.0 - bloom)) as u8;
        }
        // Leaves, or petals, on the wind.
        let shed = if cherry && bloom > 0.0 { 0.8 } else if tr.kind > 0 { fall * 0.7 } else { 0.0 };
        if q < 110.0 && k > 0.5 && drift < 260 && (tr.size * 311.0).fract() < shed {
            drift += 1;
            puffs.push([p.x, p.y, p.z, if cherry && bloom > 0.0 { 4.0 } else { 3.0 }, 1.0, odd * 50.0, k * 5.0, 0.0]);
        }
        b[m as usize].push(i);
    }
    for (p, k) in &d.rocks {
        let q = ground(*p);
        if (q - eye).length() < 260.0 && sees(q, 1.5) {
            b[M::Rock as usize].push(plain(q - Vec3::Y * 0.25 * *k, k * 37.0, vec3(*k, k * 0.8, k * 1.1), 30));
        }
    }
    for (p, k) in &d.bushes {
        let q = ground(*p);
        if (q - eye).length() < 240.0 && sees(q, 1.5) {
            b[M::Bush as usize].push(plain(q, k * 71.0, vec3(*k, k * (0.8 + (k * 19.0).fract() * 0.4), *k), 30));
        }
    }
    for (p, yaw) in &d.fences {
        let q = ground(*p);
        if (q - eye).length() < 320.0 && sees(q, 1.0) {
            b[M::Fence as usize].push(plain(q, yaw + 1.5708, Vec3::ONE, 30));
        }
    }
    for br in &s.world.bridges {
        let q = vec3(br.p.x, br.y, br.p.y);
        if sees(q, br.len) {
            b[M::Bridge as usize].push(plain(q, br.dir.x.atan2(br.dir.y), vec3(1.0, 1.0, br.len), 41));
        }
    }
    let hour = s.hour();
    for bd in &s.buildings {
        let mut p = ground(bd.p);
        if (p - eye).length() > 1300.0 || !sees(p, 9.0) {
            continue;
        }
        let near = (p - eye).length() < 420.0;
        let yaw = bd.dir.x.atan2(bd.dir.y);
        let realm = rgb(REALM_RGB[s.villages[bd.village as usize].realm as usize]);
        let m = match bd.kind {
            BKind::Cottage => M::Cottage,
            BKind::Longhouse => M::Longhouse,
            BKind::Tall => M::Tall,
            BKind::Hall => M::Hall,
            BKind::Smithy => M::Smithy,
            BKind::Barn => M::Barn,
            BKind::Mill => M::Mill,
            BKind::Well => M::Well,
            BKind::Jetty => M::Jetty,
            BKind::Stall => M::Stall,
        };
        if bd.kind == BKind::Jetty {
            p.y = 0.0;
        }
        let mut i = plain(p, yaw, Vec3::ONE, 40);
        i.c1 = rgb(WALL[bd.hue as usize % 6]);
        i.c2 = if bd.kind == BKind::Stall { realm } else { rgb(ROOF[bd.hue as usize / 7 % 6]) };
        if bd.built < 1.0 {
            b[M::Scaffold as usize].push(plain(p, yaw, Vec3::ONE, 41));
            i.s = vec3(1.0, bd.built.max(0.04), 1.0);
        }
        b[m as usize].push(i);
        if bd.kind == BKind::Mill {
            i.ph = bd.hue as f32;
            b[M::Sails as usize].push(i);
        }
        if bd.kind == BKind::Hall {
            let q = bd.p + bd.dir * 6.6 + bd.dir.perp() * 3.2;
            let mut i = plain(ground(q), -2.034, Vec3::ONE, 41); // the flag flies downwind
            i.c2 = realm;
            b[M::Pole as usize].push(i);
        }
        let side = bd.dir.perp();
        let chim = match bd.kind {
            BKind::Cottage => Some((-side * 1.35 - bd.dir * 0.75, 4.5, 1.0)),
            BKind::Longhouse => Some((side * 1.6 - bd.dir * 0.5, 4.5, 1.0)),
            BKind::Tall => Some((side * 1.2 + bd.dir * 0.7, 6.0, 1.0)),
            BKind::Smithy => Some((side * 1.5, 4.6, 1.7)),
            _ => None,
        };
        if let Some((o, h, k)) = chim.filter(|_| near && bd.built >= 1.0) {
            let cook = sstep(5.0, 6.5, hour) * (1.0 - sstep(8.0, 10.0, hour)) + sstep(11.0, 12.0, hour) * (1.0 - sstep(13.0, 14.0, hour)) + sstep(16.0, 18.0, hour);
            let cold = if s.season() == Season::Winter { 0.8 } else { 0.25 };
            let k = k * (cold + cook).min(1.2) * if bd.folk.is_empty() && bd.kind != BKind::Smithy { 0.0 } else { 1.0 };
            if k > 0.1 {
                puffs.push([p.x + o.x, p.y + h, p.z + o.y, 0.0, k, bd.hue as f32 * 0.37, 0.8, 0.0]);
            }
        }
        if near && night > 0.3 && bd.kind.is_home() && !bd.folk.is_empty() {
            let q = bd.door();
            lights.push(((p - focus).length(), [vec4(q.x, p.y + 1.6, q.y, 6.5), vec4(1.5, 0.75, 0.28, 0.0) * night]));
        }
    }
    for v in &s.villages {
        let p = ground(v.c);
        if (p - eye).length() > 700.0 || !sees(p, 40.0) {
            continue;
        }
        b[M::Bonfire as usize].push(plain(p, 0.3, Vec3::splat(0.9), 41));
        for k in 0..5 {
            let a = k as f32 * 1.2566 + v.c.x;
            let q = v.c + Vec2::from_angle(a) * 6.6;
            b[M::Bench as usize].push(plain(ground(q), -a + 1.5708, Vec3::ONE, 41));
        }
        let feast = v.feast.is_some_and(|f| f.0 == day as u32) && hour > 16.0 && hour < 23.0;
        let evening = (17.5..22.5).contains(&hour);
        if (feast || evening) && s.wet < 0.75 {
            let k = if feast { 1.7 } else { 0.75 };
            fire(&mut puffs, &mut lights, p + Vec3::Y * 0.4, k, t, (p - focus).length());
        }
        for (i, (gp, _)) in v.graves.iter().enumerate().take(35) {
            b[M::Grave as usize].push(plain(ground(*gp), 0.1 * ((i * 7 % 5) as f32 - 2.0), vec3(1.0, 0.85 + (i % 3) as f32 * 0.15, 1.0), 41));
        }
    }
    // Crops stand in rows and vanish from one end as they are cut.
    let grown = match y {
        y if y < 1.0 => 0.0,
        y if y < 4.0 => sstep(1.0, 3.6, y),
        _ => 1.0,
    };
    for fl in &s.fields {
        let p = ground(fl.p);
        let q = (p - eye).length();
        if q > 620.0 || !sees(p, 14.0) || fl.sown < 0.02 {
            continue;
        }
        let autumn = (4.0..7.0).contains(&y);
        let left = if autumn { fl.crop } else { 1.0 };
        let (st, wide) = if q < 170.0 { (0.62, 1.0) } else { (1.25, 2.0) };
        let (nx, nz) = ((fl.half.x * 2.0 / (st * 1.25)) as i32, (fl.half.y * 2.0 / st) as i32);
        let yaw = fl.dir.x.atan2(fl.dir.y);
        for j in 0..nz {
            let fz = j as f32 / nz as f32;
            let cut = fz >= left / (0.65 + 0.35 * fl.tended).max(0.1) * 1.0 && autumn;
            for i in 0..nx {
                let r = hash2(i, j, fl.p.x as u32);
                if r > fl.sown * 1.1 {
                    continue;
                }
                let o = fl.dir.perp() * ((i as f32 + 0.5) / nx as f32 * 2.0 - 1.0) * (fl.half.x - 0.4) + fl.dir * (fz * 2.0 - 0.97) * (fl.half.y - 0.3);
                let q = ground(fl.p + o);
                if cut {
                    if i % 7 == 3 && j % 7 == 2 && wide == 1.0 && y < 6.0 {
                        b[M::Stook as usize].push(plain(q, r * 6.0, Vec3::splat(0.95), 41));
                    }
                    continue;
                }
                let h = (0.12 + grown * [0.95, 0.75, 0.6][fl.kind as usize]) * (0.85 + r * 0.3);
                b[M::Crop as usize].push(plain(q, yaw + r * 0.8, vec3(wide * 1.15, h, wide * 1.15), 30));
            }
        }
    }

    // ------------------------------------------------ animals
    d.beast_walk.resize(s.sheep.len() + s.deer.len(), 0.0);
    for (k, a) in s.sheep.iter().chain(&s.deer).enumerate() {
        let sheep = k < s.sheep.len();
        let pos = a.prev.lerp(a.pos, x.alpha);
        let v = (a.pos - a.prev).length() / DT;
        d.beast_walk[k] += v * dt * if sheep { 5.5 } else { 3.4 };
        let p = vec3(pos.x, s.world.stand(pos), pos.y);
        if (p - eye).length() > 380.0 || !sees(p, 1.0) {
            continue;
        }
        let mut i = plain(p, a.yaw, Vec3::splat(0.92 + a.shade as f32 / 1500.0), if v < 0.05 { 20 } else if v > 3.0 { 22 } else { 21 });
        i.ph = d.beast_walk[k] + if v < 0.05 { a.shade as f32 } else { 0.0 };
        let sh = a.shade as f32 / 255.0;
        i.c1 = if !sheep { [(150.0 + sh * 24.0) as u8, (104.0 + sh * 16.0) as u8, 66, 255] } else if a.shade > 235 { [70, 60, 54, 255] } else { [(226.0 + sh * 24.0) as u8, (218.0 + sh * 22.0) as u8, (200.0 + sh * 16.0) as u8, 255] };
        b[if sheep { M::Sheep } else { M::Deer } as usize].push(i);
    }
    for fk in &d.flocks {
        let k = if fk.life < 2.0 { fk.life * 0.5 } else { 1.0 };
        for i in 0..fk.n {
            let a = i as f32 * 2.4;
            let r = 0.8 + (i as f32).sqrt() * if fk.gull { 1.8 } else { 0.9 };
            let w = t * 0.7 + i as f32;
            let p = fk.c + vec3(a.cos() * r + w.sin() * 0.6, (w * 1.3).sin() * 0.7 + (i % 3) as f32 * 0.5, a.sin() * r + w.cos() * 0.6);
            if sees(p, 1.0) && (p - eye).length() > 9.0 {
                let sz = if fk.gull { 1.25 } else { 0.8 };
                let mut q = plain(p, fk.dir + (w * 0.8).sin() * 0.25, Vec3::splat(sz * k), 23);
                q.ph = i as f32 * 1.7;
                q.c1 = if fk.gull { [240, 240, 238, 255] } else { [56, 50, 48, 255] };
                b[M::Bird as usize].push(q);
            }
        }
    }

    // ------------------------------------------------ people
    d.walk.resize(s.people.len(), 0.0);
    for &id in &s.live {
        let p = s.p(id);
        if p.inside {
            continue;
        }
        let pos = p.prev.lerp(p.pos, x.alpha);
        let v = (p.pos - p.prev).length() / DT;
        d.walk[id as usize] += v * dt * 4.6;
        let mut at = vec3(pos.x, s.world.stand(pos), pos.y);
        let q = (at - eye).length();
        if q > 620.0 || !sees(at, 1.5) {
            continue;
        }
        let age = p.age(day);
        let size = if age < 16.0 { lerp(0.42, 0.98, (age / 16.0).powf(0.8)) } else { 0.97 + (id % 9) as f32 * 0.012 };
        // People are drawn a little larger from far away so that they can still be seen.
        let size = size * lerp(1.0, 1.75, sstep(90.0, 420.0, q));
        let host = p.host.and_then(|h| s.host(h));
        let walking = v > 0.15;
        let mounted = p.captain;
        let an = if p.afloat {
            if walking { 11 } else { 6 }
        } else if mounted && host.is_some_and(|h| !h.fighting) {
            13
        } else if walking && p.task.kind != Kind::Feast {
            match p.carry {
                Item::Log | Item::Sheaf => 10,
                Item::Cart => 12,
                _ => 2,
            }
        } else {
            match p.task.kind {
                Kind::Sow | Kind::Tend | Kind::Harvest | Kind::Herbs => 3,
                Kind::Chop | Kind::Smith | Kind::Build => 4,
                Kind::Mend if p.job != Job::Child => 4,
                Kind::Fish => 6,
                Kind::Feast if p.task.r == 1 => 7,
                Kind::Feast => if id % 2 == 0 { 9 } else { 5 },
                Kind::Fight => 8,
                Kind::Talk if p.task.r > 0 => 9,
                Kind::Tale if p.task.r == 1 => 9,
                Kind::Tale | Kind::Sit => 5,
                Kind::Trade | Kind::Keep => 9,
                Kind::March if host.is_some_and(|h| h.path.is_empty()) => if id % 3 == 0 { 9 } else { 5 },
                Kind::Play => 7,
                _ => 1,
            }
        };
        let cloth = CLOTH[p.cloth as usize % 14];
        let old = age > 58.0;
        let mut c1 = rgb(cloth);
        c1[3] = if old { 6 } else { p.hair };
        let realm = rgb(REALM_RGB[host.map_or(s.villages[p.village as usize].realm, |h| h.realm) as usize]);
        let under = if p.female { rgb(CLOTH[(p.cloth as usize / 14 + 3) % 14]) } else { rgb(TROUSER[p.cloth as usize / 20 % 5]) };
        let mut i = Inst {
            p: at,
            yaw: p.yaw,
            s: Vec3::splat(size),
            ph: if walking && an != 11 { d.walk[id as usize] } else { id as f32 * 1.37 % 40.0 },
            c1,
            c2: under,
            c3: rgb(SKINS[p.skin as usize]),
            an,
        };
        if p.afloat {
            let bob = (t * 1.1 + id as f32).sin() * 0.05;
            let mut bt = plain(vec3(at.x, bob - 0.02, at.z), p.yaw, Vec3::ONE, 41);
            bt.ph = 0.0;
            b[M::Boat as usize].push(bt);
            at.y = bob - 0.02;
            i.p.y = at.y - if an == 6 { 0.0 } else { 0.02 };
        }
        if mounted && an == 13 {
            let mut h = plain(at, p.yaw, Vec3::splat(size), if walking { 21 } else { 20 });
            h.ph = d.walk[id as usize] * 0.8;
            h.c1 = [[122, 82, 54, 255], [206, 196, 180, 255], [74, 56, 46, 255], [158, 116, 74, 255]][id as usize % 4];
            h.c2 = realm;
            b[M::Horse as usize].push(h);
            i.p.y += 0.70 * size;
        }
        if q > 260.0 {
            b[if p.female { M::Woman } else { M::Man } as usize].push(i);
            if p.captain {
                let mut j = i;
                j.c2 = realm;
                b[M::Banner as usize].push(j);
            } else if host.is_some() {
                let mut j = i;
                j.c2 = realm;
                b[M::Tabard as usize].push(j);
            }
            continue;
        }
        b[if p.female { M::Woman } else { M::Man } as usize].push(i);
        let mut add = |m: M, c2: [u8; 4]| {
            let mut j = i;
            j.c2 = c2;
            b[m as usize].push(j);
        };
        if !p.female && age > 24.0 && id % 5 < 3 {
            add(M::Beard, under);
        }
        if host.is_some() {
            add(M::Tabard, realm);
            if p.captain {
                add(M::Cape, realm);
                add(M::Helmet, realm);
                add(M::Banner, realm);
            } else {
                if id % 2 == 0 {
                    add(M::Helmet, realm);
                }
                add(M::Spear, realm);
                add(M::Shield, realm);
            }
            continue;
        }
        let cold = s.snow > 0.4 || s.wet > 0.6;
        if cold && age > 3.0 {
            add(M::Hood, rgb(CLOTH[(p.cloth as usize / 9) % 14]));
        } else if matches!(p.job, Job::Farmer | Job::Fisher | Job::Shepherd) && id % 4 != 0 && (6.0..19.0).contains(&hour) {
            add(M::StrawHat, under);
        } else if p.job == Job::Keeper || p.job == Job::Healer {
            add(M::Hood, if p.job == Job::Keeper { [90, 84, 110, 255] } else { [104, 128, 96, 255] });
        }
        match p.task.kind {
            Kind::Sow | Kind::Tend | Kind::Harvest => add(M::Hoe, under),
            Kind::Chop => add(M::Axe, under),
            Kind::Fish => add(M::Rod, under),
            Kind::Herd => add(M::Crook, under),
            Kind::Hunt => add(M::Bow, under),
            Kind::Smith | Kind::Build | Kind::Mend if p.job != Job::Child => add(M::Hammer, under),
            _ => {}
        }
        match p.carry {
            Item::Sheaf => add(M::Sheaf, under),
            Item::Log => add(M::LogLoad, under),
            Item::FishBasket => add(M::Basket, under),
            Item::Sack | Item::Game => add(M::Sack, under),
            Item::Cart => {
                let mut j = i;
                j.an = 0;
                j.c2 = realm;
                b[M::Cart as usize].push(j);
            }
            _ => {}
        }
    }
    // Camps of halted hosts away from any village.
    for h in &s.hosts {
        let p = ground(h.pos);
        if !h.path.is_empty() || h.fighting || h.halted < 3.0 || s.villages.iter().any(|v| (v.c - h.pos).length() < 16.0) || !sees(p, 10.0) {
            continue;
        }
        b[M::Bonfire as usize].push(plain(p, 0.0, Vec3::splat(0.6), 41));
        fire(&mut puffs, &mut lights, p + Vec3::Y * 0.25, 0.55, t, (p - focus).length());
        for k in 0..(2 + h.size() / 5).min(8) {
            let a = k as f32 * 0.9 + 0.4;
            let q = h.pos + Vec2::from_angle(a) * (6.6 + (k % 2) as f32 * 1.4);
            let mut i = plain(ground(q), -a + 1.5708, Vec3::ONE * 1.15, 41);
            i.c1 = [226, 214, 188, 255];
            i.c2 = rgb(REALM_RGB[h.realm as usize]);
            b[M::Tent as usize].push(i);
        }
    }
    lights.sort_by(|a, b| a.0.total_cmp(&b.0));
    lights.truncate(32);
    for (k, l) in lights.iter().enumerate() {
        g.lights[k] = l.1;
    }
    g.grass2.w = lights.len() as f32;
    Scene { g, batches: b, puffs, grass: cam.dist < 270.0 }
}

fn fire(puffs: &mut Vec<[f32; 8]>, lights: &mut Vec<(f32, [Vec4; 2])>, p: Vec3, k: f32, t: f32, d: f32) {
    for kind in [1.0, 2.0, 0.0] {
        puffs.push([p.x, p.y + if kind == 0.0 { 1.2 * k } else { 0.0 }, p.z, kind, if kind == 0.0 { 0.5 } else { 1.0 }, p.x * 0.1, k.sqrt() * 1.1, 0.0]);
    }
    let fl = 1.0 + (t * 11.0).sin() * 0.06 + (t * 17.3).sin() * 0.05;
    lights.push((d * 0.5, [vec4(p.x, p.y + 1.2, p.z, 13.0 + 11.0 * k), vec4(2.5, 1.2, 0.42, 0.0) * fl * k.sqrt()]));
}
