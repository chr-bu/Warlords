//! The land itself: island generation, erosion, rivers, trees, walking grid.
use crate::isle::*;
use crate::util::*;
use glam::{Vec2, vec2};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::BinaryHeap;

pub const N: usize = 1024;
pub const SIZE: f32 = N as f32;
pub const NAV: usize = 512;
pub const NAVC: f32 = SIZE / NAV as f32;
const TG: usize = 128;
const TGC: f32 = SIZE / TG as f32;

pub const OCC_BUILD: u8 = 1;
pub const OCC_FIELD: u8 = 2;
pub const OCC_ROAD: u8 = 3;
pub const OCC_GREEN: u8 = 4;

#[derive(Clone, Serialize, Deserialize)]
pub struct Tree {
    pub p: Vec2,
    pub kind: u8, // 0 pine 1 oak 2 birch
    pub size: f32,
    pub stump: bool,
    pub t: f32, // day it sprouted, or day it was felled
}

impl Tree {
    pub fn growth(&self, day: f32) -> f32 {
        if self.stump { 0.0 } else { ((day - self.t) / 24.0).clamp(0.15, 1.0) }
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct RiverPt {
    pub p: Vec2,
    pub y: f32,
    pub w: f32,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Bridge {
    pub p: Vec2,
    pub dir: Vec2,
    pub len: f32,
    pub y: f32,
}

#[derive(Serialize, Deserialize)]
pub struct World {
    pub seed: u32,
    pub height: Vec<f32>,
    /// River surface height, or a very low number where there is no river.
    pub river: Vec<f32>,
    pub moist: Vec<f32>,
    pub wear: Vec<f32>,
    pub occ: Vec<u8>,
    pub trees: Vec<Tree>,
    tree_grid: Vec<Vec<u32>>,
    pub rivers: Vec<Vec<RiverPt>>,
    pub bridges: Vec<Bridge>,
    nav: Vec<f32>, // 0 = blocked, else cost
    region: Vec<u16>,
    #[serde(skip)]
    pub dirty_trees: Vec<u32>,
}

#[derive(Default)]
pub struct Search {
    pub brief: bool, // give up early: not worth a long way round
    pub shun: Vec<(Vec2, f32)>, // places to keep away from, and how far, unless the way round is very long
    g: Vec<f32>,
    came: Vec<u32>,
    stamp: Vec<u32>,
    cur: u32,
}

#[derive(PartialEq)]
struct Q(f32, u32);
impl Eq for Q {}
impl PartialOrd for Q {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Q {
    fn cmp(&self, o: &Self) -> Ordering {
        o.0.total_cmp(&self.0)
    }
}

fn idx(x: usize, z: usize) -> usize {
    z * N + x
}

impl World {
    pub fn generate(seed: u32) -> World {
        let mut height = vec![0f32; N * N];
        let isle = Isle::new(seed);
        // Another coast is drawn if the land came out in pieces.
        for go in 0..12u32 {
            let coast = seed ^ (go * 0x5_1f3b);
            height.par_chunks_mut(N).enumerate().for_each(|(z, row)| {
                for (x, h) in row.iter_mut().enumerate() {
                    *h = base_height(x as f32, z as f32, coast, &isle);
                }
            });
            let (main, all) = mainland(&height);
            if main.iter().filter(|m| **m).count() * 100 >= all * 93 {
                break;
            }
        }
        erode(&mut height, seed);
        let mut moist = vec![0f32; N * N];
        moist.par_chunks_mut(N).enumerate().for_each(|(z, row)| {
            for (x, m) in row.iter_mut().enumerate() {
                let (x, z) = (x as f32, z as f32);
                *m = (fbm(x / 170.0, z / 170.0, 4, seed ^ 77) * 0.9 + 0.5).clamp(0.0, 1.0);
            }
        });
        let mut w = World {
            seed,
            height,
            river: vec![-999.0; N * N],
            moist,
            wear: vec![0.0; N * N],
            occ: vec![0; N * N],
            trees: vec![],
            tree_grid: vec![vec![]; TG * TG],
            rivers: vec![],
            bridges: vec![],
            nav: vec![0.0; NAV * NAV],
            region: vec![0; NAV * NAV],
            dirty_trees: vec![],
        };
        w.make_rivers();
        w
    }

    pub fn inside(p: Vec2) -> bool {
        p.x > 4.0 && p.y > 4.0 && p.x < SIZE - 5.0 && p.y < SIZE - 5.0
    }
    fn cell(p: Vec2) -> usize {
        let c = |v: f32| (v.max(0.0) as usize).min(N - 1);
        idx(c(p.x), c(p.y))
    }

    /// Terrain height, matching the two triangles the renderer draws per cell.
    pub fn h(&self, p: Vec2) -> f32 {
        let x = p.x.clamp(0.0, SIZE - 1.01);
        let z = p.y.clamp(0.0, SIZE - 1.01);
        let (xi, zi) = (x as usize, z as usize);
        let (fx, fz) = (x - xi as f32, z - zi as f32);
        let a = self.height[idx(xi, zi)];
        let b = self.height[idx(xi + 1, zi)];
        let c = self.height[idx(xi, zi + 1)];
        let d = self.height[idx(xi + 1, zi + 1)];
        if fx + fz < 1.0 {
            a + (b - a) * fx + (c - a) * fz
        } else {
            d + (c - d) * (1.0 - fx) + (b - d) * (1.0 - fz)
        }
    }
    pub fn slope(&self, p: Vec2) -> f32 {
        let e = 1.5;
        let dx = self.h(p + vec2(e, 0.0)) - self.h(p - vec2(e, 0.0));
        let dz = self.h(p + vec2(0.0, e)) - self.h(p - vec2(0.0, e));
        (dx * dx + dz * dz).sqrt() / (2.0 * e)
    }
    pub fn river_at(&self, p: Vec2) -> f32 {
        self.river[Self::cell(p)]
    }
    pub fn is_water(&self, p: Vec2) -> bool {
        let h = self.h(p);
        h < 0.0 || h < self.river_at(p)
    }
    /// Height people stand at: ground, bridge deck or water surface.
    pub fn stand(&self, p: Vec2) -> f32 {
        let h = self.h(p);
        if h < 2.5 || self.river_at(p) > -900.0 || self.near_river(p) {
            for b in &self.bridges {
                let d = p - b.p;
                let (along, across) = (d.dot(b.dir), d.dot(b.dir.perp()));
                if along.abs() < b.len * 0.5 && across.abs() < 2.2 {
                    let t = along / (b.len * 0.5);
                    return h.max(b.y + 0.9 * (1.0 - t * t));
                }
            }
        }
        h.max(0.0).max(self.river_at(p))
    }
    pub fn near_river(&self, p: Vec2) -> bool {
        [vec2(5., 0.), vec2(-5., 0.), vec2(0., 5.), vec2(0., -5.)]
            .iter()
            .any(|o| self.river_at(p + *o) > -900.0)
    }
    pub fn occ_at(&self, p: Vec2) -> u8 {
        self.occ[Self::cell(p)]
    }
    pub fn wear_at(&self, p: Vec2) -> f32 {
        self.wear[Self::cell(p)]
    }
    pub fn moist_at(&self, p: Vec2) -> f32 {
        self.moist[Self::cell(p)]
    }
    pub fn tread(&mut self, p: Vec2, amount: f32) {
        let i = Self::cell(p);
        if self.occ[i] != OCC_FIELD {
            self.wear[i] = (self.wear[i] + amount * (1.0 - self.wear[i])).min(1.0);
        }
    }
    /// Unused paths slowly grass over.
    pub fn decay_wear(&mut self) {
        for (w, o) in self.wear.iter_mut().zip(&self.occ) {
            let floor = match *o {
                OCC_ROAD => 0.35,
                OCC_GREEN => 0.3,
                _ => 0.0,
            };
            if *w > floor {
                *w = (*w * 0.93 - 0.002).max(floor);
            }
        }
    }

    pub fn stamp(&mut self, c: Vec2, dir: Vec2, half: Vec2, v: u8) {
        let r = half.length().ceil();
        let mut z = -r;
        while z <= r {
            let mut x = -r;
            while x <= r {
                let o = vec2(x, z);
                if o.dot(dir.perp()).abs() <= half.x && o.dot(dir).abs() <= half.y && Self::inside(c + o) {
                    self.occ[Self::cell(c + o)] = v;
                }
                x += 0.7;
            }
            z += 0.7;
        }
    }
    /// Is an oriented rectangle dry, gentle and free?
    pub fn clear(&self, c: Vec2, dir: Vec2, half: Vec2, max_drop: f32) -> bool {
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for i in -4..=4 {
            for j in -4..=4 {
                let p = c + dir.perp() * (half.x * i as f32 / 4.0) + dir * (half.y * j as f32 / 4.0);
                if !Self::inside(p) || self.occ_at(p) != 0 || self.is_water(p) || self.near_river(p) {
                    return false;
                }
                let h = self.h(p);
                lo = lo.min(h);
                hi = hi.max(h);
            }
        }
        lo > 0.7 && hi - lo < max_drop
    }
    /// Level the ground under something, blending outwards.
    pub fn flatten(&mut self, c: Vec2, r: f32, blend: f32, strength: f32) {
        let target = self.h(c);
        let e = (r + blend).ceil() as i32;
        for dz in -e..=e {
            for dx in -e..=e {
                let p = c + vec2(dx as f32, dz as f32);
                if !Self::inside(p) || self.near_river(p) {
                    continue;
                }
                let k = (1.0 - sstep(r, r + blend, (p - c).length())) * strength;
                let i = Self::cell(p);
                if self.river[i] < -900.0 && self.height[i] > 0.4 {
                    self.height[i] = lerp(self.height[i], target.max(1.0), k);
                }
            }
        }
    }

    // ---------------------------------------------------------------- rivers
    fn make_rivers(&mut self) {
        const G: usize = 256;
        let c = N / G;
        let e: Vec<f32> = (0..G * G)
            .map(|i| self.height[idx((i % G) * c + c / 2, (i / G) * c + c / 2)])
            .collect();
        // Flood upwards from the sea so that every cell knows its way down.
        let mut parent = vec![u32::MAX; G * G];
        let mut seen = vec![false; G * G];
        let mut order = Vec::with_capacity(G * G);
        let mut q = BinaryHeap::new();
        for i in 0..G * G {
            let (x, z) = (i % G, i / G);
            if x == 0 || z == 0 || x == G - 1 || z == G - 1 {
                seen[i] = true;
                q.push(Q(e[i], i as u32));
            }
        }
        while let Some(Q(lv, i)) = q.pop() {
            order.push(i);
            let (x, z) = ((i as usize % G) as i32, (i as usize / G) as i32);
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1)] {
                let (a, b) = (x + dx, z + dz);
                if a < 0 || b < 0 || a >= G as i32 || b >= G as i32 {
                    continue;
                }
                let j = b as usize * G + a as usize;
                if !seen[j] {
                    seen[j] = true;
                    parent[j] = i;
                    let jitter = hash2(a, b, self.seed) * 0.3;
                    q.push(Q(e[j].max(lv) + jitter * 0.01, j as u32));
                }
            }
        }
        let mut acc = vec![0f32; G * G];
        for &i in order.iter().rev() {
            let i = i as usize;
            if e[i] > 0.0 {
                acc[i] += 0.4 + self.moist[idx((i % G) * c, (i / G) * c)] + (e[i] / 30.0).min(1.5);
            }
            if parent[i] != u32::MAX {
                let a = acc[i];
                acc[parent[i] as usize] += a;
            }
        }
        let t = 520.0;
        let mut fed = vec![false; G * G];
        for i in 0..G * G {
            if acc[i] > t && e[i] > 0.0 && parent[i] != u32::MAX {
                fed[parent[i] as usize] = true;
            }
        }
        let mut heads: Vec<(f32, usize)> = vec![];
        for i in 0..G * G {
            if acc[i] > t && e[i] > 1.0 && !fed[i] {
                let (mut k, mut n) = (i, 0.0);
                while e[k] > 0.0 && parent[k] != u32::MAX {
                    k = parent[k] as usize;
                    n += 1.0;
                }
                heads.push((n, i));
            }
        }
        heads.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut level = vec![f32::NAN; G * G];
        let mut joinp = vec![Vec2::ZERO; G * G];
        for &(_, head) in heads.iter().take(26) {
            let mut cells = vec![head];
            let mut k = head;
            let mut end = 0.0;
            while parent[k] != u32::MAX {
                k = parent[k] as usize;
                cells.push(k);
                if !level[k].is_nan() {
                    end = level[k];
                    break;
                }
                if e[k] < -1.5 {
                    break;
                }
            }
            if cells.len() < 14 {
                continue;
            }
            let mut p: Vec<Vec2> = cells
                .iter()
                .map(|&i| {
                    if !level[i].is_nan() {
                        return joinp[i];
                    }
                    let (x, z) = ((i % G) as f32, (i / G) as f32);
                    let j = vec2(hash2(x as i32, z as i32, 5) - 0.5, hash2(x as i32, z as i32, 6) - 0.5) * 4.0;
                    (vec2(x, z) + 0.5) * c as f32 + j
                })
                .collect();
            for _ in 0..4 {
                let o = p.clone();
                for i in 1..p.len() - 1 {
                    p[i] = o[i] * 0.5 + (o[i - 1] + o[i + 1]) * 0.25;
                }
            }
            let mut ys = vec![];
            let mut run = f32::MAX;
            for q in &p {
                run = run.min(self.h(*q) - 0.5);
                ys.push(run.max(end));
            }
            for _ in 0..3 {
                let o = ys.clone();
                for i in 1..ys.len() - 1 {
                    ys[i] = (o[i - 1] + 2.0 * o[i] + o[i + 1]) * 0.25;
                }
            }
            let mut pts = vec![];
            for (i, &cell) in cells.iter().enumerate() {
                let w = (1.0 + (acc[cell] / t).sqrt() * 0.75).min(4.2) * (0.35 + 0.65 * sstep(0.0, 10.0, i as f32));
                pts.push(RiverPt { p: p[i], y: ys[i], w });
                if level[cell].is_nan() {
                    level[cell] = ys[i];
                    joinp[cell] = p[i];
                }
            }
            self.rivers.push(pts);
        }
        // Carve beds. Remember the closest bit of river for every cell, then shape once.
        let mut best = vec![(f32::MAX, 0f32, 0f32); N * N];
        for r in &self.rivers {
            for s in r.windows(2) {
                let n = ((s[1].p - s[0].p).length() * 1.5).ceil().max(1.0) as i32;
                for k in 0..n {
                    let f = k as f32 / n as f32;
                    let p = s[0].p.lerp(s[1].p, f);
                    let (y, w) = (lerp(s[0].y, s[1].y, f), lerp(s[0].w, s[1].w, f));
                    let e = (w + 10.0) as i32;
                    for dz in -e..=e {
                        for dx in -e..=e {
                            let (x, z) = (p.x as i32 + dx, p.y as i32 + dz);
                            if x < 0 || z < 0 || x >= N as i32 || z >= N as i32 {
                                continue;
                            }
                            let d = (vec2(x as f32, z as f32) - p).length() - w;
                            let b = &mut best[idx(x as usize, z as usize)];
                            if d < b.0 {
                                *b = (d, y, w);
                            }
                        }
                    }
                }
            }
        }
        for i in 0..N * N {
            let (d, y, w) = best[i];
            if d > 9.0 {
                continue;
            }
            let h = &mut self.height[i];
            if d < 0.0 {
                let t = 1.0 + d / w;
                *h = h.min(y - 0.25 - 1.1 * (1.0 - t * t));
                self.river[i] = y;
            } else {
                if d < 1.5 {
                    self.river[i] = y;
                }
                if y > 0.05 {
                    *h = lerp(y + 0.15 + d * 0.12, *h, sstep(0.0, 9.0, d));
                }
            }
            self.moist[i] = (self.moist[i] + 0.35 * (1.0 - d.max(0.0) / 9.0)).min(1.0);
        }
    }

    // ---------------------------------------------------------------- trees
    pub fn plant_forests(&mut self, villages: &[Vec2]) {
        let mut r = Rng::new(self.seed as u64 + 99);
        let step = 2.6;
        let n = (SIZE / step) as i32;
        for j in 1..n - 1 {
            for i in 1..n - 1 {
                let p = vec2(i as f32 + r.f() * 0.9, j as f32 + r.f() * 0.9) * step;
                if !Self::inside(p) {
                    continue;
                }
                let h = self.h(p);
                if h < 1.0 || h > 40.0 || self.is_water(p) || self.river_at(p) > -900.0 {
                    continue;
                }
                let o = self.occ_at(p);
                let near = villages.iter().map(|v| (*v - p).length()).fold(f32::MAX, f32::min);
                if o != 0 {
                    continue;
                }
                let sl = self.slope(p);
                if sl > 0.95 {
                    continue;
                }
                let m = self.moist_at(p);
                let clump = fbm(p.x / 46.0, p.y / 46.0, 3, self.seed ^ 5) * 0.5 + 0.5;
                let mut d = sstep(0.42, 0.72, m * 0.55 + clump * 0.5 + (h / 40.0) * 0.12);
                d *= 0.12 + 0.88 * sstep(30.0, 80.0, near);
                d *= 1.0 - sstep(28.0, 40.0, h);
                if !r.chance(d * 0.8 + 0.012) {
                    continue;
                }
                let pine = sstep(9.0, 22.0, h + (m - 0.5) * 6.0 + r.range(-6.0, 6.0));
                let kind = if r.chance(pine) { 0 } else if r.chance(0.28) { 2 } else { 1 };
                let t = -r.range(4.0, 60.0);
                self.add_tree(Tree { p, kind, size: r.range(0.75, 1.3), stump: false, t });
            }
        }
    }
    fn tg(p: Vec2) -> usize {
        let c = |v: f32| ((v / TGC).max(0.0) as usize).min(TG - 1);
        c(p.y) * TG + c(p.x)
    }
    pub fn add_tree(&mut self, t: Tree) {
        let i = self.trees.len() as u32;
        self.tree_grid[Self::tg(t.p)].push(i);
        self.dirty_trees.push(i);
        self.trees.push(t);
    }
    /// Nearest grown tree to `from`, no further than `max` from `home`.
    pub fn find_tree(&self, from: Vec2, home: Vec2, max: f32, day: f32, r: &mut Rng) -> Option<u32> {
        let mut best = (f32::MAX, None);
        let reach = (max / TGC) as i32 + 1;
        let (cx, cz) = ((from.x / TGC) as i32, (from.y / TGC) as i32);
        for ring in 0..=reach {
            if best.1.is_some() && ring as f32 * TGC > best.0 + TGC * 2.0 {
                break;
            }
            for z in cz - ring..=cz + ring {
                for x in cx - ring..=cx + ring {
                    if (z - cz).abs().max((x - cx).abs()) != ring || x < 0 || z < 0 || x >= TG as i32 || z >= TG as i32 {
                        continue;
                    }
                    for &t in &self.tree_grid[z as usize * TG + x as usize] {
                        let tr = &self.trees[t as usize];
                        if tr.stump || tr.growth(day) < 0.9 {
                            continue;
                        }
                        let d = (tr.p - from).length() * r.range(0.8, 1.5);
                        if d < best.0 && (tr.p - home).length() < max && (tr.p - home).length() > 24.0 {
                            best = (d, Some(t));
                        }
                    }
                }
            }
        }
        best.1
    }
    /// Clear the trees around a place for good.
    pub fn fell(&mut self, p: Vec2, r: f32) {
        for (i, t) in self.trees.iter_mut().enumerate().filter(|(_, t)| (t.p - p).length_squared() < r * r) {
            (t.stump, t.t) = (true, f32::MAX);
            self.dirty_trees.push(i as u32);
        }
    }
    pub fn regrow(&mut self, day: f32) {
        for i in 0..self.trees.len() {
            let t = &mut self.trees[i];
            if t.stump && day - t.t > 10.0 {
                t.stump = false;
                t.t = day;
                self.dirty_trees.push(i as u32);
            } else if !t.stump && day - t.t < 25.0 && (day as u32 + i as u32) % 2 == 0 {
                self.dirty_trees.push(i as u32);
            }
        }
    }

    // ---------------------------------------------------------------- walking
    pub fn build_nav(&mut self) {
        for z in 0..NAV {
            for x in 0..NAV {
                self.nav[z * NAV + x] = self.nav_cost(x, z);
            }
        }
        self.region.fill(0);
        let mut id = 0u16;
        let mut stack = vec![];
        for s in 0..NAV * NAV {
            if self.nav[s] == 0.0 || self.region[s] != 0 || id == u16::MAX {
                continue;
            }
            id += 1;
            self.region[s] = id;
            stack.push(s);
            let mut cells = vec![s];
            while let Some(i) = stack.pop() {
                let (x, z) = (i % NAV, i / NAV);
                let mut go = |j: usize| {
                    if self.nav[j] > 0.0 && self.region[j] == 0 {
                        self.region[j] = id;
                        stack.push(j);
                        cells.push(j);
                    }
                };
                if x > 0 { go(i - 1) }
                if x + 1 < NAV { go(i + 1) }
                if z > 0 { go(i - NAV) }
                if z + 1 < NAV { go(i + NAV) }
            }
            // Pockets too small to live in are not worth walking into.
            if cells.len() < 80 {
                cells.iter().for_each(|&c| self.nav[c] = 0.0);
            }
        }
    }
    pub fn refresh_nav(&mut self, c: Vec2, r: f32) {
        let a = ((c - r) / NAVC).max(Vec2::ZERO);
        let b = ((c + r) / NAVC).min(Vec2::splat(NAV as f32 - 1.0));
        for z in a.y as usize..=b.y as usize {
            for x in a.x as usize..=b.x as usize {
                self.nav[z * NAV + x] = self.nav_cost(x, z);
            }
        }
    }
    fn nav_cost(&self, x: usize, z: usize) -> f32 {
        let p = (vec2(x as f32, z as f32) + 0.5) * NAVC;
        if !Self::inside(p) {
            return 0.0;
        }
        for b in &self.bridges {
            let d = p - b.p;
            if d.dot(b.dir).abs() < b.len * 0.5 + 1.5 && d.dot(b.dir.perp()).abs() < 1.9 {
                return 1.0;
            }
        }
        if self.h(p) < 0.15 || self.is_water(p) || self.occ_at(p) == OCC_BUILD {
            return 0.0;
        }
        let s = self.slope(p);
        if s > 1.15 {
            return 0.0;
        }
        1.0 + s * 5.0 + if self.occ_at(p) == OCC_FIELD { 0.8 } else { 0.0 }
    }
    fn nav_i(p: Vec2) -> usize {
        let c = |v: f32| ((v / NAVC).max(0.0) as usize).min(NAV - 1);
        c(p.y) * NAV + c(p.x)
    }
    pub fn walkable(&self, p: Vec2) -> bool {
        self.nav[Self::nav_i(p)] > 0.0
    }
    fn snap(&self, i: usize, r: i32) -> Option<usize> {
        if self.nav[i] > 0.0 {
            return Some(i);
        }
        let (x, z) = ((i % NAV) as i32, (i / NAV) as i32);
        for k in 1..=r {
            for b in z - k..=z + k {
                for a in x - k..=x + k {
                    if (a - x).abs().max((b - z).abs()) != k || a < 0 || b < 0 || a >= NAV as i32 || b >= NAV as i32 {
                        continue;
                    }
                    let j = b as usize * NAV + a as usize;
                    if self.nav[j] > 0.0 {
                        return Some(j);
                    }
                }
            }
        }
        None
    }
    pub fn connected(&self, a: Vec2, b: Vec2) -> bool {
        match (self.snap(Self::nav_i(a), 5), self.snap(Self::nav_i(b), 5)) {
            (Some(a), Some(b)) => self.region[a] == self.region[b],
            _ => false,
        }
    }
    /// A* over the walking grid. `ford` lets road builders cross rivers.
    pub fn path(&self, s: &mut Search, a: Vec2, b: Vec2, ford: bool) -> Option<Vec<Vec2>> {
        let start = self.snap(Self::nav_i(a), 6)?;
        let goal = self.snap(Self::nav_i(b), 6)?;
        if !ford && self.region[start] != self.region[goal] && self.region[start] != 0 && self.region[goal] != 0 {
            return None;
        }
        if s.g.is_empty() {
            s.g = vec![0.0; NAV * NAV];
            s.came = vec![0; NAV * NAV];
            s.stamp = vec![0; NAV * NAV];
        }
        s.cur += 1;
        let cur = s.cur;
        let (gx, gz) = ((goal % NAV) as f32, (goal / NAV) as f32);
        let heur = |i: usize| {
            let (dx, dz) = (((i % NAV) as f32 - gx).abs(), ((i / NAV) as f32 - gz).abs());
            (dx.max(dz) + 0.414 * dx.min(dz)) * 0.62
        };
        let mut q = BinaryHeap::new();
        s.g[start] = 0.0;
        s.stamp[start] = cur;
        s.came[start] = start as u32;
        q.push(Q(heur(start), start as u32));
        let mut n = 0;
        while let Some(Q(f, i)) = q.pop() {
            let i = i as usize;
            if i == goal {
                let mut out = vec![b];
                let mut k = goal;
                while k != start {
                    k = s.came[k] as usize;
                    out.push((vec2((k % NAV) as f32, (k / NAV) as f32) + 0.5) * NAVC);
                }
                if out.len() > 1 {
                    out.pop();
                }
                out.reverse();
                if out.len() > 3 {
                    let o = out.clone();
                    for i in 1..out.len() - 1 {
                        out[i] = o[i] * 0.5 + (o[i - 1] + o[i + 1]) * 0.25;
                    }
                }
                return Some(out);
            }
            if f > s.g[i] + heur(i) + 0.001 {
                continue;
            }
            n += 1;
            if n > if s.brief { 5_000 } else { 150_000 } {
                return None;
            }
            let (x, z) = ((i % NAV) as i32, (i / NAV) as i32);
            for (dx, dz) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1)] {
                let (nx, nz) = (x + dx, z + dz);
                if nx < 0 || nz < 0 || nx >= NAV as i32 || nz >= NAV as i32 {
                    continue;
                }
                let j = nz as usize * NAV + nx as usize;
                let mut c = self.nav[j];
                if c == 0.0 {
                    let p = (vec2(nx as f32, nz as f32) + 0.5) * NAVC;
                    if ford && self.river_at(p) > 0.1 { c = 16.0 } else { continue }
                }
                if dx != 0 && dz != 0 && !ford
                    && (self.nav[z as usize * NAV + nx as usize] == 0.0 || self.nav[nz as usize * NAV + x as usize] == 0.0)
                {
                    continue;
                }
                if !s.shun.is_empty() {
                    let p = (vec2(nx as f32, nz as f32) + 0.5) * NAVC;
                    if s.shun.iter().any(|(q, r)| (p - *q).length_squared() < r * r) {
                        c *= 6.0;
                    }
                }
                let w = self.wear[idx(nx as usize * 2 + 1, nz as usize * 2 + 1)];
                let g = s.g[i] + c * (1.0 - 0.38 * w) * if dx != 0 && dz != 0 { 1.414 } else { 1.0 };
                if s.stamp[j] != cur || g < s.g[j] {
                    s.stamp[j] = cur;
                    s.g[j] = g;
                    s.came[j] = i as u32;
                    q.push(Q(g + heur(j), j as u32));
                }
            }
        }
        None
    }
    pub fn line_clear(&self, a: Vec2, b: Vec2) -> bool {
        let n = ((b - a).length() / 1.0).ceil() as i32;
        (0..=n).all(|i| self.walkable(a.lerp(b, i as f32 / n.max(1) as f32)))
    }
    pub fn water_line(&self, a: Vec2, b: Vec2) -> bool {
        let n = ((b - a).length() / 2.0).ceil() as i32;
        (1..=n).all(|i| self.h(a.lerp(b, i as f32 / n as f32)) < -0.25)
    }

    /// Wear a road into the land and put bridges where it meets a river.
    pub fn lay_road(&mut self, path: &[Vec2]) {
        let mut wet: Option<Vec2> = None;
        let mut last = path[0];
        for s in path.windows(2) {
            let n = ((s[1] - s[0]).length() * 2.0).ceil().max(1.0) as i32;
            for k in 0..n {
                let p = s[0].lerp(s[1], k as f32 / n as f32);
                let water = self.is_water(p);
                if water && wet.is_none() {
                    wet = Some(last);
                } else if !water {
                    if let Some(a) = wet.take() {
                        let c = (a + p) * 0.5;
                        if !self.bridges.iter().any(|b| (b.p - c).length() < 6.0) {
                            let y = self.h(a).max(self.h(p)).max(self.river_at(c) + 0.6);
                            let len = (p - a).length() + 5.0;
                            self.bridges.push(Bridge { p: c, dir: (p - a).normalize_or(Vec2::X), len, y });
                        }
                    }
                }
                last = p;
                for dz in -1..=1 {
                    for dx in -1..=1 {
                        let i = Self::cell(p + vec2(dx as f32, dz as f32));
                        let v = if dx == 0 && dz == 0 { 0.75 } else { 0.4 };
                        self.wear[i] = self.wear[i].max(v);
                        if self.occ[i] == 0 {
                            self.occ[i] = OCC_ROAD;
                        }
                    }
                }
            }
        }
    }
}

/// The largest piece of land on a coarse grid, rivers and all, and how many cells of land there are.
const COARSE: usize = 256;
pub fn mainland(h: &[f32]) -> (Vec<bool>, usize) {
    const G: usize = COARSE;
    let land = |i: usize| h[idx((i % G) * (N / G) + 2, (i / G) * (N / G) + 2)] > 0.0;
    let mut mark = vec![0u32; G * G];
    let (mut best, mut all, mut id) = ((0, 0), 0, 0);
    for s in 0..G * G {
        if mark[s] != 0 || !land(s) {
            continue;
        }
        id += 1;
        mark[s] = id;
        let (mut todo, mut n) = (vec![s], 0);
        while let Some(i) = todo.pop() {
            n += 1;
            let (x, z) = (i % G, i / G);
            let next = [(x > 0).then(|| i - 1), (x + 1 < G).then_some(i + 1), (z > 0).then(|| i - G), (z + 1 < G).then_some(i + G)];
            for j in next.into_iter().flatten() {
                if mark[j] == 0 && land(j) {
                    mark[j] = id;
                    todo.push(j);
                }
            }
        }
        all += n;
        best = best.max((n, id));
    }
    (mark.into_iter().map(|m| m == best.1 && m != 0).collect(), all)
}
pub fn on_mainland(main: &[bool], p: Vec2) -> bool {
    let c = |v: f32| ((v / SIZE * COARSE as f32).max(0.0) as usize).min(COARSE - 1);
    main[c(p.y) * COARSE + c(p.x)]
}

fn base_height(x: f32, z: f32, seed: u32, isle: &Isle) -> f32 {
    let (nx, nz) = (x / SIZE * 2.0 - 1.0, z / SIZE * 2.0 - 1.0);
    let wx = nx + 0.16 * fbm(nx * 2.1 + 3.0, nz * 2.1, 4, seed ^ 11);
    let wz = nz + 0.16 * fbm(nx * 2.1, nz * 2.1 + 7.0, 4, seed ^ 12);
    let c = (isle.inland(vec2(wx, wz)) + 0.42 * fbm(nx * 2.6, nz * 2.6, 5, seed ^ 13)).max(isle.neck(vec2(wx, wz)));
    // Always sea at the rim.
    let c = c.min(isle.channel(vec2(wx, wz))) - 1.5 * sstep(0.74, 1.0, nx.abs().max(nz.abs()) + 0.22 * fbm(nx * 4.0, nz * 4.0 + 3.0, 4, seed ^ 14));
    let high = isle.shape == Shape::Highlands;
    if c < 0.0 {
        return (c * 55.0).max(-16.0);
    }
    let land = sstep(0.0, 0.42, c);
    let hills = (fbm(nx * 6.0, nz * 6.0, 5, seed ^ 21) * 0.5 + 0.5).max(0.0);
    let ridge = 1.0 - fbm(wx * 3.4, wz * 3.4, 5, seed ^ 31).abs() * 2.0;
    let where_m = sstep(0.05, 0.45, fbm(nx * 1.7 + 5.0, nz * 1.7, 3, seed ^ 41) + if high { 0.42 } else { 0.12 });
    c.min(0.05) * 20.0 + land * (1.5 + hills * hills * 15.0) + sstep(0.35, 1.0, land) * where_m * ridge.max(0.0).powf(1.7) * if high { 64.0 } else { 52.0 }
}

/// Rain droplets rolling downhill, carving and depositing.
fn erode(h: &mut [f32], seed: u32) {
    let mut r = Rng::new(seed as u64 ^ 0xE0);
    let mut brush = vec![];
    let mut sum = 0.0;
    for dz in -2i32..=2 {
        for dx in -2i32..=2 {
            let w = (2.6 - ((dx * dx + dz * dz) as f32).sqrt()).max(0.0);
            sum += w;
            brush.push((dx as isize + dz as isize * N as isize, w));
        }
    }
    brush.iter_mut().for_each(|b| b.1 /= sum);
    let sample = |h: &[f32], p: Vec2| {
        let (xi, zi) = (p.x as usize, p.y as usize);
        let (fx, fz) = (p.x - xi as f32, p.y - zi as f32);
        let i = idx(xi, zi);
        let (a, b, c, d) = (h[i], h[i + 1], h[i + N], h[i + N + 1]);
        let g = vec2(lerp(b - a, d - c, fz), lerp(c - a, d - b, fx));
        (lerp(lerp(a, b, fx), lerp(c, d, fx), fz), g)
    };
    for _ in 0..190_000 {
        let mut p = vec2(r.range(8.0, SIZE - 9.0), r.range(8.0, SIZE - 9.0));
        let (mut dir, mut vel, mut water, mut sed) = (Vec2::ZERO, 1.0f32, 1.0f32, 0.0f32);
        for _ in 0..48 {
            let (h0, g) = sample(h, p);
            if h0 < -0.5 {
                break;
            }
            dir = (dir * 0.1 - g * 0.9).normalize_or_zero();
            if dir == Vec2::ZERO {
                break;
            }
            let i = idx(p.x as usize, p.y as usize);
            let np = p + dir;
            if np.x < 5.0 || np.y < 5.0 || np.x > SIZE - 6.0 || np.y > SIZE - 6.0 {
                break;
            }
            let dh = sample(h, np).0 - h0;
            let cap = (-dh * vel * water * 3.0).max(0.01);
            if sed > cap || dh > 0.0 {
                let a = if dh > 0.0 { dh.min(sed) } else { (sed - cap) * 0.3 };
                sed -= a;
                for &(o, w) in &brush {
                    h[(i as isize + o) as usize] += a * w;
                }
            } else {
                let a = ((cap - sed) * 0.25).min(-dh);
                for &(o, w) in &brush {
                    h[(i as isize + o) as usize] -= a * w;
                }
                sed += a;
            }
            vel = (vel * vel - dh * 4.0).max(0.0).sqrt().min(4.0);
            water *= 0.985;
            p = np;
        }
    }
}
