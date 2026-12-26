//! The wild things: herds, packs, shoals and birds, what they eat and what eats them.
use super::*;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[repr(u8)]
pub enum Sp { Deer, Boar, Hare, Fox, Wolf, Bear, Duck, Heron, Eagle, Crow, Gull, Seal, Dolphin, Whale, Dog, Hen }

pub struct Spec {
    pub name: &'static str,
    pub many: &'static str,
    pub young: &'static str,
    pub walk: f32,
    pub run: f32,
    pub shy: f32,   // people closer than this frighten it, m
    pub life: f32,  // years
    pub room: f32,  // how many the island can hold
    pub few: usize, // below this, newcomers arrive from elsewhere
    pub start: usize,
    pub group: usize,
    pub litter: usize,
    pub breed: f32, // chance for a well-fed female in the season
    pub hunger: f32, // food used in a day, of 100
}

macro_rules! spec {
    ($n:literal, $m:literal, $y:literal, $walk:literal, $run:literal, $shy:literal, $life:literal, $room:literal, $few:literal, $start:literal, $group:literal, $litter:literal, $breed:literal, $hunger:literal) => {
        Spec { name: $n, many: $m, young: $y, walk: $walk, run: $run, shy: $shy, life: $life, room: $room, few: $few, start: $start, group: $group, litter: $litter, breed: $breed, hunger: $hunger }
    };
}
const SPECS: [Spec; 16] = [
    spec!("deer", "deer", "fawn", 0.9, 6.4, 13.0, 9.0, 230.0, 16, 130, 9, 1, 0.85, 60.0),
    spec!("boar", "boar", "piglet", 0.9, 5.2, 9.0, 8.0, 90.0, 8, 44, 5, 3, 0.70, 60.0),
    spec!("hare", "hares", "leveret", 0.8, 6.8, 8.0, 4.0, 380.0, 40, 220, 2, 2, 0.62, 60.0),
    spec!("fox", "foxes", "cub", 1.4, 6.9, 12.0, 6.0, 44.0, 8, 24, 1, 3, 0.55, 23.0),
    spec!("wolf", "wolves", "cub", 1.7, 7.7, 20.0, 9.0, 24.0, 4, 14, 5, 3, 0.70, 18.0),
    spec!("bear", "bears", "cub", 1.0, 5.6, 9.0, 18.0, 10.0, 2, 5, 1, 1, 0.45, 18.0),
    spec!("duck", "ducks", "duckling", 0.5, 7.0, 7.0, 5.0, 150.0, 14, 84, 5, 4, 0.60, 50.0),
    spec!("heron", "herons", "young heron", 0.4, 5.5, 12.0, 9.0, 28.0, 4, 16, 1, 1, 0.45, 35.0),
    spec!("eagle", "eagles", "eaglet", 6.0, 13.0, 14.0, 14.0, 14.0, 3, 8, 1, 1, 0.35, 35.0),
    spec!("crow", "crows", "young crow", 0.5, 6.5, 5.5, 7.0, 100.0, 12, 64, 7, 2, 0.45, 40.0),
    spec!("gull", "gulls", "young gull", 0.4, 5.8, 5.0, 8.0, 100.0, 12, 60, 6, 2, 0.45, 40.0),
    spec!("seal", "seals", "pup", 0.5, 2.8, 13.0, 14.0, 50.0, 6, 28, 7, 1, 0.55, 40.0),
    spec!("dolphin", "dolphins", "calf", 3.0, 5.0, 0.0, 18.0, 14.0, 4, 8, 4, 1, 0.35, 40.0),
    spec!("whale", "whales", "calf", 1.5, 2.0, 0.0, 60.0, 2.0, 1, 1, 1, 1, 0.1, 10.0),
    spec!("dog", "dogs", "puppy", 1.7, 7.2, 0.0, 14.0, 200.0, 0, 0, 1, 0, 0.0, 0.0),
    spec!("hen", "hens", "chick", 0.45, 3.2, 1.2, 7.0, 400.0, 0, 0, 6, 0, 0.0, 0.0),
];

impl Sp {
    pub const ALL: [Sp; 16] = [Sp::Deer, Sp::Boar, Sp::Hare, Sp::Fox, Sp::Wolf, Sp::Bear, Sp::Duck, Sp::Heron, Sp::Eagle, Sp::Crow, Sp::Gull, Sp::Seal, Sp::Dolphin, Sp::Whale, Sp::Dog, Sp::Hen];
    pub fn spec(self) -> &'static Spec {
        &SPECS[self as usize]
    }
    pub fn flies(self) -> bool {
        matches!(self, Sp::Duck | Sp::Heron | Sp::Eagle | Sp::Crow | Sp::Gull)
    }
    pub fn at_sea(self) -> bool {
        matches!(self, Sp::Seal | Sp::Dolphin | Sp::Whale)
    }
    pub fn tame(self) -> bool {
        matches!(self, Sp::Dog | Sp::Hen)
    }
    fn hunts(self, o: Sp) -> bool {
        match self {
            Sp::Wolf => matches!(o, Sp::Deer | Sp::Boar | Sp::Hare),
            Sp::Fox => matches!(o, Sp::Hare | Sp::Duck | Sp::Hen),
            Sp::Eagle => matches!(o, Sp::Hare | Sp::Duck),
            Sp::Bear => o == Sp::Deer,
            _ => false,
        }
    }
    /// Whether the mere sight of `o` sends this one running.
    fn fears(self, o: Sp) -> bool {
        o.hunts(self) || (o == Sp::Wolf && matches!(self, Sp::Fox | Sp::Seal | Sp::Crow)) || (o == Sp::Dog && matches!(self, Sp::Fox | Sp::Wolf | Sp::Boar | Sp::Hare | Sp::Deer | Sp::Crow))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Act { Idle, Graze, Walk, Flee, Stalk, Chase, Eat, Sleep, Den, Fly, Soar, Swim, Float, Perch, Follow }

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Prey { None, Beast(u32), Sheep(u32), Shoal(u32) }

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Animal {
    pub id: u32,
    pub sp: Sp,
    pub pos: Vec2,
    pub prev: Vec2,
    pub y: f32, // height over ground or water
    pub py: f32,
    pub yaw: f32,
    pub goal: Vec2,
    pub t: f32,
    pub act: Act,
    pub herd: u32,
    pub born: f32,
    pub female: bool,
    pub food: f32,
    pub gait: f32,
    pub shade: u8,
    pub owner: Option<Pid>, // dogs and hand-reared young follow somebody
}
impl Animal {
    pub fn age(&self, day: f32) -> f32 {
        (day - self.born) / YEAR
    }
    /// Grown to full size after a little over half a year.
    pub fn size(&self, day: f32) -> f32 {
        lerp(0.42, 1.0, (self.age(day) / 0.65).clamp(0.0, 1.0))
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Herd {
    pub id: u32,
    pub sp: Sp,
    pub at: Vec2,   // where the group is heading or feeding
    pub home: Vec2, // den, nest, roost or home range
    pub t: f32,
    pub alarm: f32,
    pub from: Vec2, // where the fright came from
    pub prey: Prey,
    pub chase: f32,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Shoal {
    pub pos: Vec2,
    pub prev: Vec2,
    pub yaw: f32,
    pub goal: Vec2,
    pub t: f32,
    pub n: f32,
    pub room: f32,
    pub river: Option<(u16, f32, f32)>, // which river, how far along it, and which way
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Carcass {
    pub id: u32,
    pub sp: Sp,
    pub pos: Vec2,
    pub yaw: f32,
    pub meat: f32,
    pub day: f32,
    pub size: f32,
    pub claim: Option<Pid>, // a hunter is on the way to fetch it
}

const FG: usize = 64;
const FGC: f32 = SIZE / FG as f32;
const WG: usize = 64;
const WGC: f32 = SIZE / WG as f32;

#[derive(Default, Serialize, Deserialize)]
pub struct Wild {
    pub animals: Vec<Animal>, // always in order of id
    pub herds: Vec<Herd>,     // likewise
    pub shoals: Vec<Shoal>,
    pub carcasses: Vec<Carcass>,
    pub forage: Vec<f32>, // how much there is to graze, by squares of 16 m
    pub past: Vec<Vec<u16>>, // numbers of each kind at every dawn, fish last
    pub next: u32,
    told: Vec<(u8, u16, f32)>,
    #[serde(skip)]
    grid: Vec<Vec<u32>>, // places in `animals`
    #[serde(skip)]
    mean: Vec<(Vec2, f32, f32)>, // middle, average food and size of each herd
    #[serde(skip)]
    dead: Vec<(u32, String)>,
    /// What became of the ones that died lately, for anyone who was watching them.
    #[serde(skip)]
    pub fates: Vec<(u32, String)>,
    /// Arrows in the air and splashes on the water, for the renderer.
    #[serde(skip)]
    pub shots: Vec<(Vec2, Vec2)>,
    #[serde(skip)]
    pub splashes: Vec<Vec2>,
    /// The way round that a dog has found to its master.
    #[serde(skip)]
    routes: HashMap<u32, Route>,
}

#[derive(Clone, Default)]
struct Route {
    to: Vec2,
    way: Vec<Vec2>, // next point last
    wait: f32, // before looking again
}

impl Wild {
    pub fn get(&self, id: u32) -> Option<&Animal> {
        self.animals.binary_search_by_key(&id, |a| a.id).ok().map(|i| &self.animals[i])
    }
    fn get_mut(&mut self, id: u32) -> Option<&mut Animal> {
        self.animals.binary_search_by_key(&id, |a| a.id).ok().map(|i| &mut self.animals[i])
    }
    fn herd_i(&self, id: u32) -> Option<usize> {
        self.herds.binary_search_by_key(&id, |h| h.id).ok()
    }
    pub fn count(&self, sp: Sp) -> usize {
        self.animals.iter().filter(|a| a.sp == sp).count()
    }
    pub fn fish(&self) -> f32 {
        self.shoals.iter().map(|s| s.n).sum()
    }
    fn regrid(&mut self) {
        self.grid.resize(WG * WG, vec![]);
        self.grid.iter_mut().for_each(|c| c.clear());
        let c = |v: f32| ((v / WGC).max(0.0) as usize).min(WG - 1);
        for (i, a) in self.animals.iter().enumerate() {
            self.grid[c(a.pos.y) * WG + c(a.pos.x)].push(i as u32);
        }
        self.mean.clear();
        self.mean.resize(self.herds.len(), (Vec2::ZERO, 0.0, 0.0));
        for i in 0..self.animals.len() {
            let a = self.animals[i];
            if let Some(h) = self.herd_i(a.herd) {
                let m = &mut self.mean[h];
                *m = (m.0 + a.pos, m.1 + a.food, m.2 + 1.0);
            }
        }
        for (m, h) in self.mean.iter_mut().zip(&self.herds) {
            *m = if m.2 > 0.0 { (m.0 / m.2, m.1 / m.2, m.2) } else { (h.at, 0.0, 0.0) };
        }
    }
    pub fn near(&self, p: Vec2, r: f32, mut f: impl FnMut(&Animal, f32)) {
        if self.grid.is_empty() {
            return;
        }
        let c = |v: f32| ((v / WGC).max(0.0) as usize).min(WG - 1);
        for z in c(p.y - r)..=c(p.y + r) {
            for x in c(p.x - r)..=c(p.x + r) {
                for &i in &self.grid[z * WG + x] {
                    let Some(a) = self.animals.get(i as usize) else { continue };
                    let d = (a.pos - p).length();
                    if d < r {
                        f(a, d);
                    }
                }
            }
        }
    }
    pub fn shoal_near(&self, p: Vec2, r: f32) -> Option<usize> {
        let d = |i: &usize| (self.shoals[*i].pos - p).length();
        (0..self.shoals.len()).filter(|i| self.shoals[*i].n > 3.0 && d(i) < r).min_by(|a, b| d(a).total_cmp(&d(b)))
    }
    fn forage_i(p: Vec2) -> usize {
        let c = |v: f32| ((v / FGC).max(0.0) as usize).min(FG - 1);
        c(p.y) * FG + c(p.x)
    }
    fn new_herd(&mut self, sp: Sp, at: Vec2) -> u32 {
        self.next += 1;
        let id = self.next;
        self.herds.push(Herd { id, sp, at, home: at, t: 0.0, alarm: 0.0, from: at, prey: Prey::None, chase: 0.0 });
        id
    }
    fn put(&mut self, r: &mut Rng, sp: Sp, pos: Vec2, herd: u32, born: f32) -> u32 {
        self.next += 1;
        let id = self.next;
        self.animals.push(Animal {
            id, sp, pos, prev: pos, y: 0.0, py: 0.0, yaw: r.f() * 6.28, goal: pos, t: r.f() * 6.0, act: Act::Idle, herd, born,
            female: r.chance(0.5), food: r.range(55.0, 95.0), gait: r.f() * 6.0, shade: r.below(256) as u8, owner: None,
        });
        id
    }
    /// Quarry that can be struck: where it is, or nothing if it is gone.
    fn prey_at(&self, s: &Sim, p: Prey) -> Option<(Vec2, f32)> {
        match p {
            Prey::None => None,
            Prey::Beast(id) => self.get(id).filter(|a| a.act != Act::Den && !self.dead.iter().any(|d| d.0 == id)).map(|a| (a.pos, a.y)),
            Prey::Sheep(i) => s.sheep.get(i as usize).map(|b| (b.pos, 0.0)),
            Prey::Shoal(i) => self.shoals.get(i as usize).filter(|h| h.n > 4.0).map(|h| (h.pos, 0.0)),
        }
    }
}

// ---------------------------------------------------------------- moving about

fn can_walk(w: &World, p: Vec2) -> bool {
    World::inside(p) && w.occ_at(p) != OCC_BUILD && w.h(p) > 0.2 && w.slope(p) < 1.25
}
/// Those who go with people use bridges as well.
fn on_foot(w: &World, p: Vec2) -> bool {
    w.walkable(p) || can_walk(w, p)
}
/// Nothing in the way, and no water but under a bridge. The last steps do not count: people stand in doorways.
fn clear_run(w: &World, a: Vec2, b: Vec2) -> bool {
    let (n, dir) = (((b - a).length() - 2.0).max(0.0).ceil() as i32, (b - a).normalize_or_zero());
    (1..=n).map(|k| a + dir * k as f32).all(|p| w.walkable(p) || can_walk(w, p) && !w.is_water(p))
}
fn can_swim(w: &World, p: Vec2) -> bool {
    if !World::inside(p) {
        return false;
    }
    let h = w.h(p);
    h < -0.45 || w.river_at(p) - h > 0.22
}

/// Move towards the goal over land or through water, sliding round obstacles. True once there.
fn travel(w: &World, a: &mut Animal, speed: f32, ok: fn(&World, Vec2) -> bool) -> bool {
    let d = a.goal - a.pos;
    let dist = d.length();
    if dist < 0.35 {
        return true;
    }
    let want = d.x.atan2(d.y);
    a.yaw = turn(a.yaw, want, DT * if speed > 3.0 { 6.5 } else { 3.5 });
    let wading = !a.sp.at_sea() && !a.sp.flies() && w.river_at(a.pos) > w.h(a.pos);
    let s = speed * DT * if wading { 0.55 } else { 1.0 };
    let fwd = |y: f32| vec2(y.sin(), y.cos());
    if ok(w, a.pos + fwd(a.yaw) * (s + 0.25)) {
        a.pos += fwd(a.yaw) * s.min(dist);
    } else {
        let side = if a.id % 2 == 0 { 1.0 } else { -1.0 };
        let Some(y) = [0.7, -0.7, 1.4, -1.4, 2.2, -2.2, 3.1].iter().map(|k| want + k * side).find(|&y| ok(w, a.pos + fwd(y) * (s + 0.5))) else {
            a.goal = a.pos;
            return true;
        };
        a.yaw = turn(a.yaw, y, 0.6);
        a.pos += fwd(y) * s;
        if speed < 3.0 {
            a.goal = a.pos + fwd(y) * dist.min(5.0);
        }
    }
    a.gait += s * 3.4 / a.sp.spec().walk.clamp(0.7, 1.2).sqrt();
    false
}

/// Fly towards the goal at a height, coming down gently if it means to land.
fn fly(a: &mut Animal, speed: f32, alt: f32, land: bool) -> bool {
    let d = a.goal - a.pos;
    let dist = d.length();
    a.yaw = turn(a.yaw, d.x.atan2(d.y), DT * if dist < 12.0 { 4.5 } else { 2.2 });
    let slow = if land { (dist / 6.0).clamp(0.25, 1.0) } else { 1.0 };
    a.pos = (a.pos + vec2(a.yaw.sin(), a.yaw.cos()) * speed * slow * DT).clamp(Vec2::splat(6.0), Vec2::splat(SIZE - 7.0));
    let y = if land { alt.min(dist * 0.55) } else { alt };
    a.y += (y - a.y).clamp(-DT * 5.0, DT * 3.4);
    a.gait += DT;
    dist < if land { 0.9 } else { 3.0 } && (!land || a.y < 0.7)
}

impl Sim {
    // ------------------------------------------------------------ settling the land

    fn spot(&mut self, tries: usize, mut ok: impl FnMut(&Sim, Vec2) -> bool) -> Option<Vec2> {
        for _ in 0..tries {
            let p = vec2(self.rng.range(12.0, SIZE - 12.0), self.rng.range(12.0, SIZE - 12.0));
            if ok(self, p) {
                return Some(p);
            }
        }
        None
    }
    fn from_villages(&self, p: Vec2) -> f32 {
        self.villages.iter().map(|v| (v.c - p).length()).fold(f32::MAX, f32::min)
    }
    /// Somewhere a kind of animal would want to live.
    fn haunt(&mut self, sp: Sp) -> Option<Vec2> {
        let land = |s: &Sim, p: Vec2, d: f32, lo: f32, hi: f32| {
            let h = s.world.h(p);
            h > lo && h < hi && can_walk(&s.world, p) && !s.world.is_water(p) && s.from_villages(p) > d
        };
        let shore = |s: &Sim, p: Vec2| (0..8).any(|k| s.world.h(p + Vec2::from_angle(k as f32 * 0.785) * 6.0) < -0.5);
        match sp {
            Sp::Deer => self.spot(400, |s, p| land(s, p, 70.0, 1.5, 28.0)),
            Sp::Boar => self.spot(400, |s, p| land(s, p, 75.0, 1.5, 24.0) && s.world.moist_at(p) > 0.5),
            Sp::Hare => self.spot(400, |s, p| land(s, p, 40.0, 1.2, 26.0)),
            Sp::Fox => self.spot(400, |s, p| land(s, p, 55.0, 1.5, 28.0)),
            Sp::Wolf => self.spot(600, |s, p| land(s, p, 130.0, 6.0, 36.0)).or_else(|| self.spot(600, |s, p| land(s, p, 90.0, 3.0, 40.0))),
            Sp::Bear => self.spot(600, |s, p| land(s, p, 110.0, 5.0, 36.0)),
            Sp::Eagle => self.spot(600, |s, p| land(s, p, 70.0, 12.0, 46.0)),
            Sp::Crow => self.spot(400, |s, p| land(s, p, 26.0, 1.5, 26.0)),
            Sp::Duck | Sp::Heron => {
                if self.rng.chance(0.75) && !self.world.rivers.is_empty() {
                    self.river_spot()
                } else {
                    self.spot(1500, |s, p| { let h = s.world.h(p); h < -0.5 && h > -1.4 })
                }
            }
            Sp::Gull => self.spot(1500, |s, p| land(s, p, 0.0, 0.3, 1.6) && shore(s, p)),
            Sp::Seal => self.spot(3000, |s, p| land(s, p, 90.0, 0.25, 0.9) && shore(s, p)),
            Sp::Dolphin => self.spot(1500, |s, p| s.world.h(p) < -4.0),
            Sp::Whale => self.spot(1500, |s, p| s.world.h(p) < -8.0),
            Sp::Dog | Sp::Hen => None,
        }
    }
    fn river_spot(&mut self) -> Option<Vec2> {
        for _ in 0..60 {
            let r = &self.world.rivers[self.rng.below(self.world.rivers.len())];
            let p = r[self.rng.below(r.len())].p;
            if can_swim(&self.world, p) {
                return Some(p);
            }
        }
        None
    }

    /// Bring a group of newcomers to the island.
    fn settle(&mut self, w: &mut Wild, sp: Sp, n: usize) -> Option<Vec2> {
        let c = self.haunt(sp)?;
        let h = w.new_herd(sp, c);
        for k in 0..n {
            let p = c + Vec2::from_angle(self.rng.f() * 6.28) * self.rng.range(0.0, 3.5);
            let fit = if sp.at_sea() && sp != Sp::Seal || sp == Sp::Duck { can_swim(&self.world, p) } else { can_walk(&self.world, p) };
            let born = self.day - self.rng.range(1.0, sp.spec().life * 0.7) * YEAR;
            let id = w.put(&mut self.rng, sp, if fit || sp.flies() { p } else { c }, h, born);
            // Every group can breed.
            w.get_mut(id).unwrap().female = k % 2 == 0 || (n > 4 && k % 3 != 1);
        }
        Some(c)
    }

    /// Fill the island with animals. Deer from lands saved before there was wildlife keep their places.
    pub fn release_wild(&mut self) {
        let mut w = Wild::default();
        w.forage = (0..FG * FG).map(|i| if self.world.h((vec2((i % FG) as f32, (i / FG) as f32) + 0.5) * FGC) > 0.8 { 1.0 } else { 0.0 }).collect();
        let old = std::mem::take(&mut self.deer);
        for d in old {
            let h = w.herds.iter().filter(|h| (h.at - d.pos).length() < 26.0).map(|h| h.id).next();
            let h = h.unwrap_or_else(|| w.new_herd(Sp::Deer, d.pos));
            let born = self.day - self.rng.range(1.0, 7.0) * YEAR;
            w.put(&mut self.rng, Sp::Deer, d.pos, h, born);
        }
        for sp in Sp::ALL {
            let s = sp.spec();
            while w.count(sp) < s.start {
                let n = s.group.min(s.start - w.count(sp)).max(1);
                if self.settle(&mut w, sp, n).is_none() {
                    break;
                }
            }
        }
        for _ in 0..80 {
            if let Some(p) = self.spot(400, |s, p| { let h = s.world.h(p); h < -1.4 && h > -9.0 }) {
                let room = self.rng.range(45.0, 90.0);
                w.shoals.push(Shoal { pos: p, prev: p, yaw: 0.0, goal: p, t: 0.0, n: room * 0.85, room, river: None });
            }
        }
        for r in 0..self.world.rivers.len() {
            let len = self.world.rivers[r].len();
            for _ in 0..(len / 22).max(1) {
                let k = self.rng.below(len);
                let p = self.world.rivers[r][k].p;
                if can_swim(&self.world, p) {
                    let room = self.rng.range(20.0, 40.0);
                    w.shoals.push(Shoal { pos: p, prev: p, yaw: 0.0, goal: p, t: 0.0, n: room * 0.85, room, river: Some((r as u16, k as f32, 1.0)) });
                }
            }
        }
        self.wild = w;
        self.farm_animals();
    }

    /// Every shepherd has a dog, and every village keeps hens.
    fn farm_animals(&mut self) {
        let mut w = std::mem::take(&mut self.wild);
        let day = self.day;
        w.animals.retain(|a| a.sp != Sp::Dog || a.owner.is_some_and(|o| self.p(o).dead.is_none()));
        for k in 0..self.live.len() {
            let id = self.live[k];
            if self.p(id).job == Job::Shepherd && !w.animals.iter().any(|a| a.sp == Sp::Dog && a.owner == Some(id)) {
                let at = self.villages[self.p(id).village as usize].pasture;
                let h = w.new_herd(Sp::Dog, at);
                let born = day - self.rng.range(0.7, 6.0) * YEAR;
                let d = w.put(&mut self.rng, Sp::Dog, at, h, born);
                w.get_mut(d).unwrap().owner = Some(id);
            }
        }
        for v in 0..self.villages.len() {
            let at = self.building_of(v, BKind::Barn).map_or(self.villages[v].c, |b| self.buildings[b as usize].door());
            let h = w.herds.iter().find(|h| h.sp == Sp::Hen && (h.home - at).length() < 1.0).map(|h| h.id);
            let h = h.unwrap_or_else(|| w.new_herd(Sp::Hen, at));
            let n = w.animals.iter().filter(|a| a.herd == h).count();
            let fresh = n == 0;
            for _ in n..if fresh { 7 } else { 7.min(n + 1) } {
                let born = if fresh { day - self.rng.range(0.7, 3.0) * YEAR } else { day };
                w.put(&mut self.rng, Sp::Hen, at, h, born);
            }
            self.villages[v].food += n as f32 * 0.25; // eggs
        }
        self.wild = w;
    }
    fn building_of(&self, v: usize, k: BKind) -> Option<u32> {
        self.villages[v].buildings.iter().copied().find(|&b| self.buildings[b as usize].kind == k)
    }

    /// Tell a village something about the wild, but not the same thing over and over.
    fn wild_news(&mut self, w: &mut Wild, topic: u8, at: Vec2, gap: f32, who: Option<Pid>, text: impl Fn(&str) -> String) {
        let Some(v) = (0..self.villages.len()).min_by(|&a, &b| (self.villages[a].c - at).length().total_cmp(&(self.villages[b].c - at).length())) else { return };
        let day = self.day;
        w.told.retain(|t| day - t.2 < 8.0);
        if w.told.iter().any(|t| t.0 == topic && t.1 == v as u16 && day - t.2 < gap) {
            return;
        }
        w.told.push((topic, v as u16, day));
        let (n, r) = (self.villages[v].name.clone(), self.villages[v].realm);
        self.tell(What::Wild, at, who, r, text(&n));
    }

    // ------------------------------------------------------------ every tick

    pub fn tick_wild(&mut self) {
        let mut w = std::mem::take(&mut self.wild);
        // Nobody may be drawing them.
        if w.splashes.len() > 200 { w.splashes.clear() }
        if w.shots.len() > 50 { w.shots.clear() }
        if self.ticks % 10 == 1 || w.grid.is_empty() || w.mean.len() != w.herds.len() {
            w.regrid();
        }
        self.tick_shoals(&mut w);
        for i in 0..w.herds.len() {
            let mut h = w.herds[i];
            h.t -= DT;
            h.alarm = (h.alarm - DT).max(0.0);
            if h.chase > 0.0 {
                h.chase += DT;
                if h.chase > 14.0 {
                    (h.chase, h.prey, h.t) = (0.0, Prey::None, 30.0); // out of breath
                }
            }
            if h.t <= 0.0 {
                self.herd_choose(&w, i, &mut h);
            }
            w.herds[i] = h;
        }
        for i in 0..w.animals.len() {
            let mut a = w.animals[i];
            let Some(hi) = w.herd_i(a.herd) else { continue };
            let mut h = w.herds[hi];
            a.prev = a.pos;
            a.py = a.y;
            a.t -= DT;
            a.food = (a.food - a.sp.spec().hunger * DT / DAY).max(0.0);
            self.tick_animal(&mut w, &mut a, &mut h);
            w.herds[hi] = h;
            w.animals[i] = a;
        }
        for c in &mut w.carcasses {
            if c.claim.is_none() {
                c.meat -= DT * 0.12;
            }
        }
        let day = self.day;
        w.carcasses.retain(|c| c.meat > 0.0 && day - c.day < 1.5);
        self.bury(&mut w);
        self.wild = w;
    }

    fn bury(&mut self, w: &mut Wild) {
        if w.dead.is_empty() {
            return;
        }
        let dead = std::mem::take(&mut w.dead);
        w.animals.retain(|a| !dead.iter().any(|d| d.0 == a.id));
        w.fates.extend(dead);
        let n = w.fates.len().saturating_sub(40);
        w.fates.drain(..n);
        w.regrid();
    }

    fn tick_shoals(&mut self, w: &mut Wild) {
        let run = self.season() == Season::Autumn; // the salmon run
        for i in 0..w.shoals.len() {
            let mut s = w.shoals[i];
            s.prev = s.pos;
            s.t -= DT;
            if let Some((r, k, way)) = s.river {
                let l = &self.world.rivers[r as usize];
                if s.t <= 0.0 {
                    // Hang in the current for a while, then move up or down.
                    let up = self.rng.chance(if run { 0.75 } else { 0.5 });
                    s.t = self.rng.range(4.0, 16.0);
                    s.river = Some((r, k, if self.rng.chance(0.35) { 0.0 } else if up { -1.0 } else { 1.0 }));
                }
                let nk = (k + way * DT * 0.35).clamp(0.0, l.len() as f32 - 1.001);
                let j = nk as usize;
                let to = l[j].p.lerp(l[(j + 1).min(l.len() - 1)].p, nk.fract());
                if can_swim(&self.world, to) {
                    let d = to - s.pos;
                    s.pos = to;
                    if d.length() > 0.001 {
                        s.yaw = turn(s.yaw, d.x.atan2(d.y), DT * 3.0);
                    }
                    s.river = Some((r, nk, s.river.unwrap().2));
                } else {
                    s.river = Some((r, k, -way));
                }
            } else {
                if s.t <= 0.0 || (s.goal - s.pos).length() < 1.0 {
                    let g = s.pos + Vec2::from_angle(self.rng.f() * 6.283) * self.rng.range(10.0, 40.0);
                    let h = if World::inside(g) { self.world.h(g) } else { 0.0 };
                    if h < -1.2 && h > -11.0 {
                        s.goal = g;
                    }
                    s.t = self.rng.range(6.0, 26.0);
                }
                let d = s.goal - s.pos;
                if d.length() > 1.0 {
                    s.yaw = turn(s.yaw, d.x.atan2(d.y), DT * 1.2);
                    let n = s.pos + vec2(s.yaw.sin(), s.yaw.cos()) * DT * 1.1;
                    if World::inside(n) && self.world.h(n) < -0.9 {
                        s.pos = n;
                    } else {
                        s.goal = s.pos;
                        s.yaw += 0.3;
                    }
                }
            }
            w.shoals[i] = s;
        }
    }

    /// Where the group goes next, or what it hunts.
    fn herd_choose(&mut self, w: &Wild, i: usize, h: &mut Herd) {
        let (mid, food, n) = w.mean.get(i).copied().unwrap_or((h.at, 50.0, 0.0));
        if n == 0.0 {
            h.t = 60.0;
            return;
        }
        let hour = self.hour();
        let dark = !(7.0..18.5).contains(&hour);
        let season = self.season();
        h.prey = Prey::None;
        h.chase = 0.0;
        match h.sp {
            Sp::Deer | Sp::Boar | Sp::Hare => {
                h.t = self.rng.range(25.0, 60.0);
                let reach = if h.sp == Sp::Hare { 22.0 } else { 70.0 };
                let mut best = (f32::MIN, mid);
                for _ in 0..9 {
                    let p = mid + Vec2::from_angle(self.rng.f() * 6.283) * self.rng.range(4.0, reach);
                    if !can_walk(&self.world, p) || self.world.is_water(p) {
                        continue;
                    }
                    let mut k = w.forage[Wild::forage_i(p)] + self.rng.f() * 0.5;
                    let v = self.from_villages(p);
                    // Hunger and darkness make them bold; ripe corn is worth a risk.
                    let bold = if dark { 0.5 } else { 0.0 } + if food < 45.0 { 0.5 } else { 0.0 };
                    k -= (1.4 - bold) * (1.0 - sstep(40.0, 95.0, v));
                    if self.world.occ_at(p) == OCC_FIELD && matches!(season, Season::Summer | Season::Autumn) && dark {
                        k += 0.8;
                    }
                    if self.world.h(p) > 30.0 { k -= 0.5 }
                    k -= (p - h.home).length() * 0.0016;
                    w.near(p, 30.0, |o, _| if o.sp == Sp::Wolf { k -= 1.0 });
                    if k > best.0 {
                        best = (k, p);
                    }
                }
                h.at = best.1;
            }
            Sp::Wolf | Sp::Fox | Sp::Bear => {
                if h.sp == Sp::Bear && season == Season::Winter {
                    (h.at, h.t) = (h.home, 60.0);
                    return;
                }
                let up = match h.sp { Sp::Bear => (5.0..21.0).contains(&hour), _ => dark || season == Season::Winter || food < 30.0 };
                let hungry = food < match h.sp { Sp::Wolf => 66.0, Sp::Fox => 72.0, _ => 60.0 };
                if up && hungry {
                    if let Some(p) = self.look_for_prey(w, h, mid, food) {
                        h.prey = p;
                        h.t = 45.0;
                        return;
                    }
                }
                let range = match h.sp { Sp::Wolf => 190.0, Sp::Fox => 75.0, _ => 140.0 };
                h.t = self.rng.range(14.0, 34.0);
                if !up {
                    h.at = h.home;
                    return;
                }
                for _ in 0..10 {
                    let far = if h.sp == Sp::Wolf { 85.0 } else { 45.0 };
                    let p = mid + Vec2::from_angle(self.rng.f() * 6.283) * self.rng.range(12.0, far);
                    let shy = match h.sp { Sp::Wolf => 62.0, Sp::Bear => 60.0, _ => 34.0 };
                    if (p - h.home).length() < range && can_walk(&self.world, p) && !self.world.is_water(p) && self.from_villages(p) > if food < 25.0 { shy * 0.6 } else { shy } {
                        h.at = p;
                        return;
                    }
                }
                h.at = h.home;
            }
            Sp::Crow => {
                h.t = self.rng.range(20.0, 50.0);
                if dark {
                    h.at = h.home;
                    return;
                }
                if let Some(c) = w.carcasses.iter().filter(|c| c.claim.is_none() && (c.pos - mid).length() < 190.0).min_by(|a, b| (a.pos - mid).length().total_cmp(&(b.pos - mid).length())) {
                    h.at = c.pos;
                    return;
                }
                // Seed in spring, ripe corn in autumn.
                let ripe = matches!(self.doy(), 0 | 1 | 4 | 5);
                let f: Vec<Vec2> = if ripe { self.fields.iter().filter(|f| (f.p - mid).length() < 150.0 && (f.sown > 0.05 || f.crop > 0.05)).map(|f| f.p).collect() } else { vec![] };
                h.at = if !f.is_empty() && self.rng.chance(0.7) {
                    f[self.rng.below(f.len())]
                } else {
                    h.home + Vec2::from_angle(self.rng.f() * 6.283) * self.rng.range(10.0, 80.0)
                };
            }
            Sp::Gull => {
                h.t = self.rng.range(14.0, 34.0);
                if dark {
                    h.at = h.home;
                    return;
                }
                // Boats mean fish.
                let boats: Vec<Vec2> = self.live.iter().map(|&p| self.p(p)).filter(|p| p.afloat && p.task.kind == Kind::Boat && (p.pos - mid).length() < 170.0).map(|p| p.pos).collect();
                h.at = if !boats.is_empty() && self.rng.chance(0.7) {
                    boats[self.rng.below(boats.len())]
                } else {
                    h.home + Vec2::from_angle(self.rng.f() * 6.283) * self.rng.range(0.0, 50.0)
                };
            }
            Sp::Eagle => {
                h.t = self.rng.range(10.0, 24.0);
                h.at = h.home;
                if !dark && food < 70.0 {
                    if let Some(p) = self.look_for_prey(w, h, mid, food) {
                        h.prey = p;
                        h.t = 26.0;
                    }
                } else if !dark {
                    h.at = h.home + Vec2::from_angle(self.rng.f() * 6.283) * self.rng.range(0.0, 60.0);
                }
            }
            Sp::Duck | Sp::Heron => {
                h.t = self.rng.range(40.0, 120.0);
                if h.alarm <= 0.0 {
                    let p = h.home + Vec2::from_angle(self.rng.f() * 6.283) * self.rng.range(0.0, 16.0);
                    if can_swim(&self.world, p) {
                        h.at = p;
                    }
                }
            }
            Sp::Seal => {
                h.t = self.rng.range(35.0, 80.0);
                let basking = (9.0..17.0).contains(&hour) && food > 45.0 && self.wet < 0.6;
                h.at = h.home;
                if !basking {
                    let s = w.shoals.iter().filter(|s| s.river.is_none() && s.n > 8.0 && (s.pos - h.home).length() < 130.0).min_by(|a, b| (a.pos - mid).length().total_cmp(&(b.pos - mid).length()));
                    if let Some(s) = s {
                        h.at = s.pos;
                    }
                }
            }
            Sp::Dolphin | Sp::Whale => {
                h.t = self.rng.range(12.0, 40.0);
                let deep = if h.sp == Sp::Whale { -7.0 } else { -2.6 };
                for _ in 0..12 {
                    let p = mid + Vec2::from_angle(self.rng.f() * 6.283) * self.rng.range(25.0, 110.0);
                    if World::inside(p) && self.world.h(p) < deep && self.world.h(mid.lerp(p, 0.5)) < deep {
                        h.at = p;
                        return;
                    }
                }
            }
            Sp::Dog | Sp::Hen => h.t = 60.0,
        }
    }

    fn look_for_prey(&mut self, w: &Wild, h: &Herd, mid: Vec2, food: f32) -> Option<Prey> {
        let day = self.day;
        let r = match h.sp { Sp::Wolf => 120.0, Sp::Eagle => 95.0, Sp::Bear => 26.0, _ => 42.0 };
        let mut best = (f32::MAX, Prey::None);
        w.near(mid, r, |o, d| {
            if !h.sp.hunts(o.sp) || matches!(o.act, Act::Den) || o.owner.is_some() || (o.sp.flies() && o.y > 1.0) {
                return;
            }
            if h.sp == Sp::Hare || (o.sp == Sp::Hare && h.sp == Sp::Wolf && food > 30.0) {
                return;
            }
            // The young, the old and the starving are easier to catch; grown boar fight back.
            let age = o.age(day);
            let mut k = d;
            if age < 0.7 || age > o.sp.spec().life * 0.8 || o.food < 20.0 { k *= 0.55 }
            if o.sp == Sp::Boar && age > 0.8 { k *= 3.0 }
            if h.sp == Sp::Bear && age > 0.5 { return }
            if self.from_villages(o.pos) < 45.0 && o.sp != Sp::Hen { k *= 2.0 }
            if k < best.0 {
                best = (k, Prey::Beast(o.id));
            }
        });
        // Sheep are easy meat when the shepherd is away.
        if h.sp == Sp::Wolf && (food < 42.0 || (self.season() == Season::Winter && food < 60.0)) {
            for (i, s) in self.sheep.iter().enumerate() {
                let d = (s.pos - mid).length() * if food < 25.0 { 0.8 } else { 1.4 };
                if d < best.0 && d < 150.0 {
                    best = (d, Prey::Sheep(i as u32));
                }
            }
        }
        if matches!(h.sp, Sp::Eagle | Sp::Bear) {
            let reach = if h.sp == Sp::Eagle { 110.0 } else { 70.0 };
            for (i, s) in w.shoals.iter().enumerate() {
                let d = (s.pos - mid).length();
                if d < reach && d * 0.9 < best.0 && s.n > 8.0 && (h.sp == Sp::Eagle || s.river.is_some()) {
                    best = (d * 0.9, Prey::Shoal(i as u32));
                }
            }
        }
        (best.1 != Prey::None).then_some(best.1)
    }

    /// The nearest thing worth running from.
    fn threat(&self, w: &Wild, a: &Animal) -> Option<Vec2> {
        let s = a.sp.spec();
        let drowsy = if a.act == Act::Sleep { 0.6 } else { 1.0 };
        let mut best: Option<(f32, Vec2)> = None;
        if s.shy > 0.0 {
            self.near(a.pos, s.shy, |p| {
                let q = self.p(p);
                if a.owner == Some(p) {
                    return;
                }
                let quiet = match q.task.kind {
                    Kind::Hunt | Kind::Fetch => 0.5,
                    Kind::Watch | Kind::Feed | Kind::Angle => 0.22,
                    Kind::Boat => 0.6,
                    _ if q.job == Job::Hunter => 0.7,
                    _ => 1.0,
                };
                let d = (q.pos - a.pos).length() / (quiet * drowsy);
                if d < s.shy && best.is_none_or(|b| d < b.0) {
                    best = Some((d, q.pos));
                }
            });
        }
        w.near(a.pos, 17.0, |o, d| {
            if !a.sp.fears(o.sp) || o.act == Act::Den || (o.sp == Sp::Eagle && o.y > 7.0) {
                return;
            }
            let see = match o.act { Act::Stalk => 9.0, Act::Chase | Act::Flee => 17.0, Act::Sleep => 4.0, _ => 13.0 } * drowsy;
            if d < see && best.is_none_or(|b| d < b.0) {
                best = Some((d, o.pos));
            }
        });
        best.map(|b| b.1)
    }

    fn tick_animal(&mut self, w: &mut Wild, a: &mut Animal, h: &mut Herd) {
        if a.act == Act::Den {
            return self.in_den(a, h);
        }
        let look = (self.ticks + a.id as u64) % 10 == 0;
        let fright = if look { self.threat(w, a) } else { None };
        match a.sp {
            _ if a.owner.is_some() => self.companion(w, a, fright),
            Sp::Deer | Sp::Boar | Sp::Hare => self.grazer(w, a, h, fright),
            Sp::Fox | Sp::Wolf | Sp::Bear => self.hunter(w, a, h, fright),
            Sp::Duck | Sp::Heron => self.waterfowl(w, a, h, fright),
            Sp::Eagle => self.eagle(w, a, h),
            Sp::Crow | Sp::Gull => self.flock_bird(w, a, h, fright),
            Sp::Seal | Sp::Dolphin | Sp::Whale => self.sea_beast(w, a, h, fright),
            Sp::Hen => self.hen(a, h, fright),
            Sp::Dog => a.act = Act::Idle,
        }
    }

    fn in_den(&mut self, a: &mut Animal, h: &Herd) {
        a.y = 0.0;
        let up = match a.sp {
            Sp::Bear => {
                a.food = a.food.max(35.0);
                self.season() != Season::Winter
            }
            _ => (5.6..20.0).contains(&self.hour()),
        };
        if up && (self.ticks + a.id as u64) % 40 == 0 {
            a.act = Act::Idle;
            a.pos = h.home;
            a.prev = a.pos;
            a.t = self.rng.range(0.0, 4.0);
        }
    }

    // ------------------------------------------------------------ on land

    fn grazer(&mut self, w: &mut Wild, a: &mut Animal, h: &mut Herd, fright: Option<Vec2>) {
        let s = a.sp.spec();
        let age = a.age(self.day);
        if let Some(p) = fright {
            // One bolts, and the rest of the herd goes with it.
            h.from = p;
            h.alarm = if a.sp == Sp::Hare { 2.5 } else { 5.0 };
        }
        if h.alarm > 0.0 && (h.from - a.pos).length() < 42.0 {
            if a.act != Act::Flee || a.t <= 0.0 || fright.is_some() {
                let away = (a.pos - h.from).normalize_or(Vec2::X);
                let jink = if a.sp == Sp::Hare { self.rng.range(-1.1, 1.1) } else { self.rng.range(-0.35, 0.35) };
                a.goal = a.pos + Vec2::from_angle(jink).rotate(away) * 26.0;
                a.act = Act::Flee;
                a.t = if a.sp == Sp::Hare { 0.9 } else { 2.5 };
            }
        } else if a.act == Act::Flee && a.t <= 0.0 {
            a.act = Act::Idle;
            h.at = h.at.lerp(a.pos, 0.5);
            h.t = h.t.min(12.0);
        }
        if a.act == Act::Flee {
            let fit = if age < 0.6 { 0.86 } else if age > s.life * 0.8 { 0.88 } else { 1.0 } * if a.food < 20.0 { 0.88 } else { 1.0 };
            if travel(&self.world, a, s.run * fit, can_walk) {
                a.t = 0.0;
            }
            return;
        }
        let hour = self.hour();
        let night = !(4.5..21.5).contains(&hour);
        let far = (a.pos - h.at).length();
        let spread = match a.sp { Sp::Deer => 8.5, Sp::Boar => 5.0, _ => 7.0 };
        if far > spread + 8.0 && matches!(a.act, Act::Idle | Act::Sleep) {
            a.t = a.t.min(1.5);
        }
        if a.t <= 0.0 {
            if night && a.sp != Sp::Hare && far < spread + 4.0 && a.food > 35.0 && self.rng.chance(0.7) {
                a.act = Act::Sleep;
                a.t = self.rng.range(15.0, 40.0);
            } else if (far > spread && self.rng.chance(0.6)) || self.rng.chance(0.35) {
                a.goal = h.at + Vec2::from_angle(self.rng.f() * 6.283) * self.rng.f().sqrt() * spread;
                a.act = Act::Walk;
                a.t = 30.0;
            } else {
                a.act = if self.rng.chance(0.82) { Act::Graze } else { Act::Idle };
                a.t = self.rng.range(3.0, 11.0);
            }
        }
        match a.act {
            Act::Walk => {
                let sp = if far > spread + 14.0 { s.walk * 2.4 } else { s.walk };
                if travel(&self.world, a, sp, can_walk) {
                    a.t = 0.0;
                }
            }
            Act::Graze => {
                let f = &mut w.forage[Wild::forage_i(a.pos)];
                if *f > 0.02 {
                    a.food = (a.food + 3.2 * DT * (0.45 + 0.55 * *f)).min(100.0);
                    *f -= DT * if a.sp == Sp::Hare { 0.0002 } else { 0.0012 };
                }
                // Browsing in somebody's field.
                if a.sp != Sp::Hare && look_at(self.ticks, a.id) && self.world.occ_at(a.pos) == OCC_FIELD {
                    self.raid(w, a);
                }
            }
            _ => {}
        }
    }

    /// Deer, boar and crows spoil a little of a standing crop.
    fn raid(&mut self, w: &mut Wild, a: &mut Animal) {
        let Some(f) = self.fields.iter_mut().find(|f| (f.p - a.pos).length() < f.half.length() + 1.0 && f.sown > 0.05) else { return };
        let k = if a.sp == Sp::Crow { 0.0012 } else { 0.004 };
        if f.crop > 0.0 {
            f.crop = (f.crop - k).max(0.0);
        } else {
            f.tended = (f.tended - k).max(0.0);
        }
        a.food = (a.food + 4.0).min(100.0);
        let (at, many) = (a.pos, a.sp.spec().many);
        if a.sp != Sp::Crow && self.rng.chance(0.03) {
            self.wild_news(w, 1, at, 3.0, None, |v| format!("{}{} have been at the crops in {v}.", many[..1].to_uppercase(), &many[1..]));
        }
    }

    fn hunter(&mut self, w: &mut Wild, a: &mut Animal, h: &mut Herd, fright: Option<Vec2>) {
        let s = a.sp.spec();
        let hour = self.hour();
        if let Some(p) = fright {
            // Desperate hunters hold their nerve a little longer.
            let near = (p - a.pos).length();
            if a.act != Act::Chase || near < 5.0 || a.food > 25.0 {
                if a.act == Act::Chase || a.act == Act::Stalk {
                    (h.prey, h.chase, h.t) = (Prey::None, 0.0, 22.0);
                }
                a.goal = a.pos + (a.pos - p).normalize_or(Vec2::Y) * 34.0;
                a.act = Act::Flee;
                a.t = 4.5;
            }
        }
        if a.act == Act::Flee {
            if travel(&self.world, a, s.run * 0.92, can_walk) || a.t <= 0.0 {
                a.act = Act::Idle;
                a.t = 1.0;
            }
            return;
        }
        if a.act == Act::Eat {
            if let Some(c) = w.carcasses.iter_mut().find(|c| (c.pos - a.pos).length() < 2.2 && c.claim.is_none()) {
                a.food = (a.food + 8.0 * DT).min(100.0);
                c.meat -= 5.0 * DT;
            }
            if a.t <= 0.0 || a.food >= 99.0 {
                a.act = Act::Idle;
                a.t = 3.0;
            }
            return;
        }
        // Something dead is easier than something alive.
        if look_at(self.ticks, a.id) && a.food < 82.0 {
            let shy = |p: Vec2| a.sp == Sp::Fox && { let mut o = false; w.near(p, 9.0, |q, _| o |= matches!(q.sp, Sp::Wolf | Sp::Bear)); o };
            if let Some(c) = w.carcasses.iter().filter(|c| c.claim.is_none() && (c.pos - a.pos).length() < 60.0 && !shy(c.pos)).min_by(|x, y| (x.pos - a.pos).length().total_cmp(&(y.pos - a.pos).length())) {
                let side = Vec2::from_angle(a.id as f32 * 2.4) * 1.0;
                if (c.pos - a.pos).length() < 1.7 {
                    a.act = Act::Eat;
                    a.t = 9.0;
                    let d = c.pos - a.pos;
                    a.yaw = d.x.atan2(d.y);
                    return;
                }
                a.goal = c.pos + side;
                a.act = Act::Walk;
                a.t = 20.0;
                (h.prey, h.chase) = (Prey::None, 0.0);
                h.at = c.pos;
                h.t = h.t.max(20.0);
            }
        }
        let grown = a.age(self.day) > 0.5;
        if h.prey != Prey::None && grown {
            let Some((p, _)) = w.prey_at(self, h.prey) else {
                (h.prey, h.chase, h.t) = (Prey::None, 0.0, 4.0);
                return;
            };
            let d = (p - a.pos).length();
            if let Prey::Shoal(i) = h.prey {
                // A bear stands in the shallows and swipes.
                a.goal = p;
                a.act = Act::Stalk;
                if d < 2.6 {
                    if self.rng.chance(DT * 0.25) {
                        w.shoals[i as usize].n -= 1.0;
                        w.splashes.push(p);
                        a.food = (a.food + 26.0).min(100.0);
                        a.act = Act::Eat;
                        a.t = 5.0;
                    }
                } else if d > 160.0 || travel(&self.world, a, s.walk * 1.4, can_walk) {
                    h.prey = Prey::None;
                }
                return;
            }
            let strike = if a.sp == Sp::Wolf { 16.0 } else { 9.0 };
            if d < strike && h.chase == 0.0 {
                h.chase = DT;
            }
            if h.chase > 0.0 && d < 60.0 {
                a.act = Act::Chase;
                // Packs fan out to cut the quarry off.
                a.goal = p + if a.sp == Sp::Wolf && d > 5.0 { Vec2::from_angle(a.id as f32 * 2.4) * (d * 0.25) } else { Vec2::ZERO };
                travel(&self.world, a, s.run, can_walk);
                if d < 1.25 {
                    self.catch(w, a, h);
                }
            } else {
                a.act = Act::Stalk;
                a.goal = p;
                travel(&self.world, a, if d > 40.0 { s.walk * 2.0 } else { s.walk * 1.25 }, can_walk);
            }
            return;
        }
        let far = (a.pos - h.at).length();
        let rest = match a.sp {
            Sp::Bear => !(5.0..21.0).contains(&hour),
            _ => (8.0..17.0).contains(&hour) && self.season() != Season::Winter,
        };
        if a.sp == Sp::Bear && self.season() == Season::Winter && (a.pos - h.home).length() < 4.0 {
            a.act = Act::Den;
            return;
        }
        if a.t <= 0.0 {
            if far > 6.0 || (!rest && self.rng.chance(0.4)) {
                a.goal = h.at + Vec2::from_angle(self.rng.f() * 6.283) * self.rng.range(0.5, 4.5);
                a.act = Act::Walk;
                a.t = 40.0;
            } else if rest {
                a.act = Act::Sleep;
                a.t = self.rng.range(12.0, 30.0);
            } else {
                // Foxes pounce on mice; bears turn over logs and strip berries.
                a.act = if matches!(a.sp, Sp::Fox | Sp::Bear) { Act::Graze } else { Act::Idle };
                a.t = self.rng.range(3.0, 8.0);
            }
        }
        match a.act {
            Act::Walk => {
                if travel(&self.world, a, if far > 25.0 { s.walk * 1.7 } else { s.walk }, can_walk) {
                    a.t = 0.0;
                }
            }
            Act::Graze => {
                let k = match (a.sp, self.season()) { (Sp::Bear, Season::Winter) => 0.0, (Sp::Bear, _) => 1.6, (_, Season::Winter) => 0.4, _ => 0.9 };
                a.food = (a.food + k * DT).min(if a.sp == Sp::Fox { 75.0 } else { 100.0 });
            }
            _ => {}
        }
    }

    /// The hunt ends well for one of them.
    fn catch(&mut self, w: &mut Wild, a: &mut Animal, h: &mut Herd) {
        let prey = std::mem::replace(&mut h.prey, Prey::None);
        (h.chase, h.t) = (0.0, 30.0);
        let day = self.day;
        match prey {
            Prey::Beast(id) => {
                let Some(&q) = w.get(id) else { return };
                // A grown boar may turn and stand its ground.
                if q.sp == Sp::Boar && q.age(day) > 0.8 && self.rng.chance(0.5) {
                    a.act = Act::Flee;
                    a.goal = a.pos + (a.pos - q.pos).normalize_or(Vec2::X) * 24.0;
                    a.t = 4.0;
                    return;
                }
                let one = if a.sp == Sp::Wolf { "wolves" } else { a.sp.spec().name };
                w.dead.push((id, format!("The {} was caught by {}{one}.", if q.age(day) < 0.6 { q.sp.spec().young } else { q.sp.spec().name }, if a.sp == Sp::Wolf { "" } else { "a " })));
                let v = self.from_villages(q.pos);
                if matches!(q.sp, Sp::Deer | Sp::Boar) {
                    w.next += 1;
                    let c = Carcass { id: w.next, sp: q.sp, pos: q.pos, yaw: q.yaw, meat: 100.0 * q.size(day), day, size: q.size(day), claim: None };
                    w.carcasses.push(c);
                    h.at = q.pos;
                    a.act = Act::Eat;
                    a.t = 9.0;
                    if v < 150.0 {
                        self.wild_news(w, 2, q.pos, 5.0, None, |n| format!("Wolves pulled down a deer in the woods near {n}."));
                    }
                } else {
                    a.food = (a.food + if q.sp == Sp::Hare { 48.0 } else { 40.0 }).min(100.0);
                    a.act = Act::Eat;
                    a.t = 7.0;
                    if q.sp == Sp::Hen {
                        self.wild_news(w, 3, q.pos, 2.0, None, |n| format!("A fox got among the hens in {n}."));
                    }
                }
            }
            Prey::Sheep(i) if (i as usize) < self.sheep.len() => {
                let b = self.sheep.swap_remove(i as usize);
                for o in &mut w.herds {
                    if matches!(o.prey, Prey::Sheep(_)) {
                        o.prey = Prey::None;
                    }
                }
                w.next += 1;
                w.carcasses.push(Carcass { id: w.next, sp: Sp::Hen, pos: b.pos, yaw: b.yaw, meat: 70.0, day, size: 1.0, claim: None });
                h.at = b.pos;
                a.act = Act::Eat;
                a.t = 9.0;
                let o = b.owner;
                if self.p(o).dead.is_none() {
                    let p = self.pm(o);
                    p.mood = (p.mood - 6.0).max(5.0);
                    if !p.log.iter().rev().take(4).any(|l| l.1.contains("wolves")) {
                        p.remember(day, "Lost a sheep to the wolves.");
                    }
                }
                self.wild_news(w, 4, b.pos, 0.6, Some(o), |n| format!("Wolves took a sheep from the fold in {n}."));
            }
            _ => {}
        }
    }

    /// Come to somebody: straight there if nothing is in the way, and otherwise by a path, over bridges too.
    fn come_to(&mut self, w: &mut Wild, a: &mut Animal, at: Vec2, speed: f32) -> bool {
        if clear_run(&self.world, a.pos, at) {
            w.routes.remove(&a.id);
            return travel(&self.world, a, speed, on_foot);
        }
        let r = w.routes.entry(a.id).or_default();
        r.wait -= DT;
        if r.wait <= 0.0 && (r.way.is_empty() || (r.to - at).length() > 5.0) {
            r.way = self.world.path(&mut self.search, a.pos, at, false).unwrap_or_default();
            r.way.reverse();
            (r.to, r.wait) = (at, 1.5);
        }
        while r.way.last().is_some_and(|p| (*p - a.pos).length() < 1.4) {
            r.way.pop();
        }
        match r.way.last() {
            Some(&p) => {
                a.goal = p;
                travel(&self.world, a, speed, on_foot);
                false
            }
            // No way at all: wait for them to come back.
            None => (at - a.pos).length() > 6.0 || travel(&self.world, a, speed, on_foot),
        }
    }

    /// Dogs at their master's heel, and wild young that somebody has reared by hand.
    fn companion(&mut self, w: &mut Wild, a: &mut Animal, _fright: Option<Vec2>) {
        let o = self.p(a.owner.unwrap());
        let (at, indoors, afloat) = (o.pos, o.inside, o.afloat);
        let s = a.sp.spec();
        a.food = 90.0;
        if a.sp == Sp::Dog && look_at(self.ticks, a.id) {
            // See off whatever comes near the flock.
            let mut foe: Option<(f32, Vec2)> = None;
            w.near(a.pos, 26.0, |q, d| {
                if matches!(q.sp, Sp::Wolf | Sp::Fox) && q.act != Act::Den && foe.is_none_or(|f| d < f.0) {
                    foe = Some((d, q.pos));
                }
            });
            if let Some((_, p)) = foe.filter(|f| ((f.1 - at).length() < 45.0 || indoors) && clear_run(&self.world, a.pos, f.1)) {
                a.act = Act::Chase;
                a.goal = p;
                a.t = 1.2;
            }
        }
        if a.act == Act::Chase {
            travel(&self.world, a, s.run, on_foot);
            if a.t <= 0.0 {
                a.act = Act::Follow;
            }
            return;
        }
        let d = (at - a.pos).length();
        if indoors || afloat {
            // Wait by the door, or on the shore.
            if d > 3.5 && !afloat {
                a.goal = at;
                a.act = Act::Follow;
                self.come_to(w, a, at, s.walk * 1.6);
            } else {
                a.act = Act::Sleep;
            }
            return;
        }
        if d > 90.0 {
            a.pos = at + vec2(1.2, 0.6);
            a.prev = a.pos;
        }
        if a.t <= 0.0 {
            a.goal = at + Vec2::from_angle(self.rng.f() * 6.283) * self.rng.range(0.9, 3.0);
            a.t = self.rng.range(1.0, 4.0);
        } else if (a.goal - at).length() > 3.6 {
            a.goal = at + (a.pos - at).normalize_or(Vec2::X) * 1.2;
        }
        let speed = if d > 6.0 { 5.0f32.min(s.run) } else if d > 3.0 { 2.7 } else { s.walk };
        let there = if d > 3.0 { self.come_to(w, a, at, speed) } else { travel(&self.world, a, speed, on_foot) };
        a.act = if there { Act::Idle } else { Act::Follow };
    }

    fn hen(&mut self, a: &mut Animal, h: &Herd, fright: Option<Vec2>) {
        if !(5.6..20.0).contains(&self.hour()) && (a.pos - h.home).length() < 1.5 {
            a.act = Act::Den;
            return;
        }
        if let Some(p) = fright {
            a.goal = a.pos + (a.pos - p).normalize_or(Vec2::X) * 4.0;
            a.act = Act::Flee;
            a.t = 1.5;
        }
        if a.t <= 0.0 {
            let late = !(5.6..19.6).contains(&self.hour());
            if late || self.rng.chance(0.4) {
                a.goal = h.home + if late { Vec2::ZERO } else { Vec2::from_angle(self.rng.f() * 6.283) * self.rng.range(1.0, 8.5) };
                a.act = Act::Walk;
                a.t = 14.0;
            } else {
                a.act = Act::Graze;
                a.t = self.rng.range(1.5, 6.0);
            }
        }
        let sp = match a.act { Act::Flee => 3.0, Act::Walk => 0.55, _ => return };
        if travel(&self.world, a, sp, can_walk) {
            a.t = 0.0;
        }
    }

    // ------------------------------------------------------------ on the water

    fn waterfowl(&mut self, w: &mut Wild, a: &mut Animal, h: &mut Herd, fright: Option<Vec2>) {
        let s = a.sp.spec();
        let young = a.age(self.day) < 0.5;
        if let Some(p) = fright {
            if a.act != Act::Fly {
                h.from = p;
                h.alarm = 3.0;
                // The whole party takes off for another stretch of water.
                let away = (a.pos - p).normalize_or(Vec2::X);
                let mut best = (f32::MIN, h.home);
                for _ in 0..14 {
                    let Some(q) = self.river_spot() else { break };
                    let d = (q - a.pos).length();
                    let k = (q - a.pos).normalize_or(Vec2::X).dot(away) * 30.0 - (d - 55.0).abs() * 0.5;
                    if k > best.0 && d > 22.0 {
                        best = (k, q);
                    }
                }
                h.at = best.1;
                if self.rng.chance(0.3) {
                    h.home = best.1;
                }
                h.t = 60.0;
            }
        }
        if h.alarm > 0.0 && a.act != Act::Fly && !young && (h.from - a.pos).length() < 24.0 {
            a.act = Act::Fly;
            w.splashes.push(a.pos);
        }
        if a.act == Act::Fly {
            a.goal = h.at + Vec2::from_angle(a.id as f32 * 2.4) * 1.6;
            if fly(a, s.run, if a.sp == Sp::Heron { 6.0 } else { 7.5 }, true) {
                a.act = Act::Float;
                a.y = 0.0;
                a.t = 2.0;
                w.splashes.push(a.pos);
            }
            return;
        }
        a.y = 0.0;
        a.food = (a.food + DT * 0.6).min(100.0);
        if a.sp == Sp::Heron {
            // Stands like a post, then stabs.
            if a.t <= 0.0 {
                a.act = if self.rng.chance(0.3) { Act::Graze } else { Act::Idle };
                a.t = if a.act == Act::Graze { 1.2 } else { self.rng.range(5.0, 18.0) };
                if a.act == Act::Graze {
                    if let Some(i) = w.shoal_near(a.pos, 7.0) {
                        w.shoals[i].n -= 0.5;
                        a.food = (a.food + 30.0).min(100.0);
                        w.splashes.push(a.pos);
                    }
                } else if self.rng.chance(0.3) {
                    a.goal = h.at + Vec2::from_angle(self.rng.f() * 6.283) * self.rng.range(1.0, 6.0);
                }
            }
            travel(&self.world, a, s.walk, |w, p| World::inside(p) && w.occ_at(p) != OCC_BUILD && w.h(p) > -0.9);
            return;
        }
        if a.t <= 0.0 {
            a.goal = if young {
                // Ducklings keep up with their mother.
                w.mean.get(w.herd_i(a.herd).unwrap_or(0)).map_or(h.at, |m| m.0) + Vec2::from_angle(self.rng.f() * 6.283) * self.rng.range(0.3, 1.5)
            } else {
                h.at + Vec2::from_angle(self.rng.f() * 6.283) * self.rng.range(0.4, 4.0)
            };
            a.t = self.rng.range(2.0, 9.0);
            a.act = Act::Float;
        }
        if (a.goal - a.pos).length() > 0.5 && travel(&self.world, a, s.walk * if young { 1.5 } else { 1.0 }, can_swim) {
            a.goal = a.pos;
        }
        if !young && (a.pos - h.at).length() > 45.0 {
            a.act = Act::Fly;
        }
    }

    fn sea_beast(&mut self, w: &mut Wild, a: &mut Animal, h: &mut Herd, fright: Option<Vec2>) {
        let s = a.sp.spec();
        let ashore = !can_swim(&self.world, a.pos);
        let wet_ok: fn(&World, Vec2) -> bool = if a.sp == Sp::Seal { |w, p| World::inside(p) && w.h(p) < 1.1 } else { |w, p| World::inside(p) && w.h(p) < -1.5 };
        if a.sp == Sp::Seal {
            if fright.is_some() && ashore {
                // Back into the sea, all of them.
                h.alarm = 4.0;
                h.t = 30.0;
                if let Some(p) = (0..12).map(|k| h.home + Vec2::from_angle(k as f32 * 0.5236) * 16.0).filter(|&p| World::inside(p)).min_by(|a, b| self.world.h(*a).total_cmp(&self.world.h(*b))) {
                    h.at = p;
                }
            }
            if a.t <= 0.0 || (h.alarm > 0.0 && (a.goal - h.at).length() > 6.0) {
                a.goal = h.at + Vec2::from_angle(self.rng.f() * 6.283) * self.rng.range(0.5, 5.5);
                a.t = self.rng.range(8.0, 24.0);
            }
            let speed = if ashore { if h.alarm > 0.0 { 1.3 } else { s.walk } } else { s.run * 0.7 };
            let there = travel(&self.world, a, speed, wet_ok);
            a.act = if !ashore { Act::Swim } else if there { Act::Sleep } else { Act::Walk };
            a.y = 0.0;
        } else {
            if a.t <= 0.0 {
                a.goal = h.at + Vec2::from_angle(a.id as f32 * 2.4) * if a.sp == Sp::Whale { 0.0 } else { 3.5 };
                a.t = 3.0;
            }
            a.act = Act::Swim;
            travel(&self.world, a, s.walk, wet_ok);
            // Rolling up through the surface for air, half of the pod at a time.
            let k = if a.sp == Sp::Whale { 0.22 } else { 0.85 };
            let ph = self.ticks as f32 * DT * k + a.id as f32 * 1.9;
            let up = ph.sin();
            a.y = if a.sp == Sp::Whale { up * 1.3 - 1.0 } else { up * 1.5 - 0.75 };
            if a.py < -0.1 && a.y >= -0.1 || a.py > -0.1 && a.y <= -0.1 {
                w.splashes.push(a.pos);
            }
        }
        if !ashore {
            a.food = (a.food + DT * 0.08).min(100.0); // there is always something further out
        }
        if !ashore && look_at(self.ticks, a.id) && a.food < 85.0 {
            if let Some(i) = w.shoal_near(a.pos, 7.0) {
                w.shoals[i].n = (w.shoals[i].n - 0.35).max(0.0);
                a.food = (a.food + 9.0).min(100.0);
            }
        }
    }

    // ------------------------------------------------------------ in the air

    fn eagle(&mut self, w: &mut Wild, a: &mut Animal, h: &mut Herd) {
        let s = a.sp.spec();
        let night = !(5.5..20.0).contains(&self.hour());
        if a.act == Act::Eat || (night && (a.pos - h.home).length() < 2.0) {
            if a.act != Act::Eat { a.act = Act::Perch }
            a.y = 0.0;
            if a.t <= 0.0 && !night {
                a.act = Act::Soar;
            } else if a.t <= 0.0 {
                a.act = Act::Perch;
            }
            return;
        }
        if h.prey != Prey::None && !night {
            let Some((p, _)) = w.prey_at(self, h.prey) else {
                h.prey = Prey::None;
                return;
            };
            let d = (p - a.pos).length();
            a.goal = p;
            a.act = if d < 30.0 { Act::Chase } else { Act::Soar };
            let alt = if d < 24.0 { d * 0.6 } else { 17.0 };
            fly(a, if d < 30.0 { s.run } else { s.walk * 1.2 }, alt, false);
            if d < 1.6 && a.y < 2.6 {
                let q = std::mem::replace(&mut h.prey, Prey::None);
                h.t = 20.0;
                let got = match q {
                    Prey::Beast(id) if self.rng.chance(0.55) => {
                        let Some(b) = w.get(id).copied() else { return };
                        w.dead.push((id, format!("The {} was taken by an eagle.", b.sp.spec().name)));
                        true
                    }
                    Prey::Shoal(i) => {
                        w.splashes.push(a.pos);
                        let hit = self.rng.chance(0.6);
                        if hit { w.shoals[i as usize].n -= 1.0 }
                        hit
                    }
                    _ => false,
                };
                if got {
                    a.food = (a.food + 45.0).min(100.0);
                    let me = a.pos;
                    let mut saw = None;
                    self.near(me, 30.0, |p| if saw.is_none() { saw = Some(p) });
                    if let Some(p) = saw {
                        self.first_sight(p, "Saw an eagle strike.");
                    }
                }
            }
            return;
        }
        // Wide lazy circles over the home range, or straight back to the crag at dusk.
        a.act = if night { Act::Fly } else { Act::Soar };
        if night {
            a.goal = h.home;
            if fly(a, s.walk, 14.0, true) {
                a.act = Act::Perch;
            }
            return;
        }
        let r = 15.0 + (a.id % 5) as f32 * 3.0;
        let o = a.pos - h.at;
        let way = if a.id % 2 == 0 { 0.7 } else { -0.7 };
        a.goal = h.at + Vec2::from_angle(o.to_angle() + way) * r;
        fly(a, s.walk, 18.0 + (self.ticks as f32 * DT * 0.13 + a.id as f32).sin() * 5.0, false);
    }

    fn flock_bird(&mut self, w: &mut Wild, a: &mut Animal, h: &mut Herd, fright: Option<Vec2>) {
        let s = a.sp.spec();
        let aloft = matches!(a.act, Act::Fly | Act::Soar);
        if fright.is_some() && !aloft {
            h.alarm = 4.0;
            h.from = a.pos;
            h.at = h.at + (a.pos - fright.unwrap()).normalize_or(Vec2::X) * 30.0;
            h.t = 18.0;
            // Children love doing this.
            a.act = Act::Fly;
        }
        if !aloft && (h.alarm > 0.0 || (h.at - a.pos).length() > 15.0) && self.rng.chance(DT * 1.6) {
            a.act = Act::Fly;
            a.t = 0.0;
        }
        if matches!(a.act, Act::Fly | Act::Soar) {
            if a.t <= 0.0 {
                a.goal = h.at + Vec2::from_angle(self.rng.f() * 6.283) * self.rng.range(1.0, 6.5);
                a.t = 40.0;
            }
            let over_boat = a.sp == Sp::Gull && self.world.h(h.at) < -0.5 && h.t > 0.0;
            if over_boat && (a.pos - h.at).length() < 22.0 {
                // Wheeling and screaming over the nets.
                a.act = Act::Soar;
                let o = a.pos - h.at;
                let r = 4.0 + (a.id % 5) as f32 * 1.6;
                a.goal = h.at + Vec2::from_angle(o.to_angle() + if a.id % 2 == 0 { 0.8 } else { -0.8 }) * r;
                fly(a, 4.6, 4.0 + (a.id % 4) as f32 + (self.ticks as f32 * DT * 0.9 + a.id as f32).sin() * 1.6, false);
                a.food = (a.food + DT * 1.5).min(100.0);
                return;
            }
            a.act = Act::Fly;
            if (a.goal - h.at).length() > 14.0 {
                a.t = 0.0;
            }
            let k = h.alarm > 0.0;
            if fly(a, s.run, if a.sp == Sp::Gull { 9.0 } else { 7.0 } + (a.id % 3) as f32, !k) {
                if k { return }
                if self.world.occ_at(a.pos) == OCC_BUILD {
                    a.t = 0.0;
                    return;
                }
                a.act = Act::Idle;
                a.y = 0.0;
                a.t = self.rng.range(1.0, 5.0);
            }
            return;
        }
        a.y = 0.0;
        let afloat = self.world.is_water(a.pos);
        if a.t <= 0.0 {
            a.act = if self.rng.chance(0.7) { Act::Graze } else { Act::Idle };
            a.t = self.rng.range(1.0, 5.0);
            if !afloat && self.rng.chance(0.4) {
                a.goal = a.pos + Vec2::from_angle(self.rng.f() * 6.283) * self.rng.range(0.5, 2.0);
            }
        }
        if afloat { a.act = Act::Float } else { travel(&self.world, a, s.walk, can_walk); }
        if a.act == Act::Graze {
            a.food = (a.food + DT * 1.0).min(100.0);
            if a.sp == Sp::Crow && look_at(self.ticks, a.id) {
                if self.world.occ_at(a.pos) == OCC_FIELD {
                    self.raid(w, a);
                } else if let Some(c) = w.carcasses.iter_mut().find(|c| (c.pos - a.pos).length() < 8.0) {
                    c.meat -= 0.4;
                    a.food = (a.food + 4.0).min(100.0);
                }
            }
        }
    }

    // ------------------------------------------------------------ once a day

    pub fn wild_day(&mut self) {
        let mut w = std::mem::take(&mut self.wild);
        let (day, doy, season) = (self.day, self.doy(), self.season());
        let grow = match season { Season::Spring => 0.30, Season::Summer => 0.22, Season::Autumn => 0.08, Season::Winter => -0.05 };
        for (i, f) in w.forage.iter_mut().enumerate() {
            let p = (vec2((i % FG) as f32, (i / FG) as f32) + 0.5) * FGC;
            if self.world.h(p) > 0.8 {
                *f = (*f + grow).clamp(0.12, 1.0);
            }
        }
        for s in &mut w.shoals {
            // Shoals fill up again, faster when they are neither crowded nor nearly gone.
            let k = (s.n / s.room).clamp(0.0, 1.0);
            s.n = (s.n + 1.2 + s.n * 0.30 * (1.0 - k)).min(s.room);
        }
        let mut n = [0f32; 16];
        w.animals.iter().for_each(|a| n[a.sp as usize] += 1.0);
        // Deaths from age and hunger.
        for i in 0..w.animals.len() {
            let a = w.animals[i];
            let s = a.sp.spec();
            let age = a.age(day);
            let old = if age > s.life * 0.75 { 0.10 * ((age / s.life - 0.75) / 0.25).min(2.0) } else { 0.0 };
            let starved = a.food <= 0.5 && !a.sp.tame() && a.owner.is_none();
            let thin = if a.sp == Sp::Hare { 0.012 } else { 0.0 }; // stoats, owls and bad luck
            let name = if age < 0.6 { s.young } else { s.name };
            if starved && self.rng.chance(0.4) {
                w.dead.push((a.id, format!("The {name} starved.")));
            } else if self.rng.chance(old + thin) {
                w.dead.push((a.id, format!("The {name} died of old age.")));
            }
        }
        // Young ones.
        let mut born = vec![];
        for i in 0..w.animals.len() {
            let a = w.animals[i];
            let s = a.sp.spec();
            let time = match a.sp { Sp::Hare => doy < 6, Sp::Dog | Sp::Hen => false, Sp::Duck | Sp::Heron | Sp::Eagle | Sp::Crow | Sp::Gull => doy == 1, _ => doy == 0 };
            if !time || !a.female || a.age(day) < 0.9 || a.food < 30.0 || a.owner.is_some() {
                continue;
            }
            let space = (1.0 - n[a.sp as usize] / s.room).clamp(0.0, 1.0);
            let packs = if a.sp == Sp::Wolf { born.iter().any(|b: &(Sp, Vec2, u32)| b.2 == a.herd) } else { false };
            if packs || !self.rng.chance(s.breed * (0.25 + 0.75 * space) * sstep(0.0, 0.12, space) * sstep(25.0, 60.0, a.food)) {
                continue;
            }
            for _ in 0..1 + self.rng.below(s.litter) {
                born.push((a.sp, a.pos, a.herd));
            }
        }
        for (sp, p, h) in born {
            let id = w.put(&mut self.rng, sp, p, h, day);
            if let Some(a) = w.get_mut(id) { a.act = Act::Idle }
        }
        self.bury(&mut w);
        // Groups that grow too large split up, and new pairs look for a range of their own.
        for i in 0..w.herds.len() {
            let h = w.herds[i];
            let most = match h.sp { Sp::Deer => 15, Sp::Boar => 9, Sp::Hare => 4, Sp::Fox => 1, Sp::Wolf => 8, Sp::Bear => 1, Sp::Duck => 9, Sp::Heron | Sp::Eagle => 1, Sp::Crow | Sp::Gull => 12, Sp::Seal => 14, _ => 99 };
            let grown: Vec<u32> = w.animals.iter().filter(|a| a.herd == h.id && a.owner.is_none() && a.age(day) > 0.8).map(|a| a.id).collect();
            if grown.len() <= most {
                continue;
            }
            let Some(at) = self.haunt(h.sp) else { continue };
            let near = if h.sp.flies() || h.sp.at_sea() { at } else { h.at };
            let nh = w.new_herd(h.sp, near);
            if let Some(k) = w.herd_i(nh) { w.herds[k].home = at }
            for id in &grown[most.div_ceil(2)..] {
                if let Some(a) = w.get_mut(*id) { a.herd = nh }
            }
        }
        // Newcomers when a kind has nearly died out.
        for sp in Sp::ALL {
            let s = sp.spec();
            if s.few > 0 && w.count(sp) < s.few {
                if let Some(p) = self.settle(&mut w, sp, s.group.max(2)) {
                    let many = s.many;
                    self.wild_news(&mut w, 10 + sp as u8, p, 8.0, None, |v| format!("{}{many} have been seen again near {v}.", if sp == Sp::Whale { "The " } else { "New " }));
                }
            }
        }
        // Strays join whoever is nearest, or make do on their own.
        for i in 0..w.animals.len() {
            let a = w.animals[i];
            if !matches!(a.sp, Sp::Deer | Sp::Boar | Sp::Hare | Sp::Wolf | Sp::Crow | Sp::Gull) || a.owner.is_some() {
                continue;
            }
            let Some(h) = w.herd_i(a.herd) else { continue };
            if (w.herds[h].at - a.pos).length() < 90.0 {
                continue;
            }
            let near = w.herds.iter().filter(|h| h.sp == a.sp).min_by(|x, y| (x.at - a.pos).length().total_cmp(&(y.at - a.pos).length())).filter(|h| (h.at - a.pos).length() < 60.0).map(|h| h.id);
            let to = near.unwrap_or_else(|| w.new_herd(a.sp, a.pos));
            w.animals[i].herd = to;
        }
        let used: std::collections::HashSet<u32> = w.animals.iter().map(|a| a.herd).collect();
        w.herds.retain(|h| used.contains(&h.id) || h.sp == Sp::Hen);
        // Lambs, so that a flock can recover from the wolves.
        if doy <= 1 {
            for k in 0..self.live.len() {
                let id = self.live[k];
                if self.p(id).job != Job::Shepherd { continue }
                let have = self.sheep.iter().filter(|s| s.owner == id).count();
                for _ in have..8.min(have + 3) {
                    let c = self.villages[self.p(id).village as usize].pasture;
                    let p = c + Vec2::from_angle(self.rng.f() * 6.28) * self.rng.range(0.0, 5.0);
                    let shade = self.rng.below(256) as u8;
                    self.sheep.push(Beast { pos: p, prev: p, yaw: 0.0, goal: p, t: 0.0, owner: id, shade });
                }
            }
        }
        if doy == 1 { self.adopt(&mut w) }
        if doy == 4 { self.let_go(&mut w) }
        if doy == 6 && w.count(Sp::Wolf) > 0 {
            if let Some(h) = w.herds.iter().find(|h| h.sp == Sp::Wolf).map(|h| h.home) {
                self.wild_news(&mut w, 5, h, 6.0, None, |v| format!("Wolves can be heard at night from {v}."));
            }
        }
        let mut row: Vec<u16> = Sp::ALL.iter().map(|&s| w.count(s) as u16).collect();
        row.push(w.fish() as u16);
        w.past.push(row);
        if w.past.len() > 64 {
            w.past.remove(0);
        }
        w.regrid();
        self.wild = w;
        self.farm_animals();
    }

    /// Some children bring home a lost fawn or leveret in spring and rear it.
    fn adopt(&mut self, w: &mut Wild) {
        let kids: Vec<Pid> = self.live.iter().copied().filter(|&p| {
            let q = self.p(p);
            (6.0..13.0).contains(&q.age(self.day)) && (q.is(Trait::Kind) || q.is(Trait::Curious))
        }).collect();
        for _ in 0..5.min(kids.len()) {
            let id = kids[self.rng.below(kids.len())];
            if w.animals.iter().any(|a| a.owner == Some(id)) {
                continue;
            }
            let sp = *self.rng.pick(&[Sp::Deer, Sp::Hare, Sp::Fox]);
            let at = self.villages[self.p(id).village as usize].c;
            let h = w.new_herd(sp, at);
            let a = w.put(&mut self.rng, sp, at, h, self.day - 0.3);
            w.get_mut(a).unwrap().owner = Some(id);
            let (day, young, name) = (self.day, sp.spec().young, self.p(id).name.clone());
            let what = if sp == Sp::Fox { "fox cub" } else { young };
            self.pm(id).mood = (self.p(id).mood + 15.0).min(100.0);
            self.pm(id).remember(day, format!("Found a lost {what} and brought it home."));
            self.wild_news(w, 6, at, 1.0, Some(id), |v| format!("{name} of {v} is rearing a lost {what}."));
        }
    }
    fn let_go(&mut self, w: &mut Wild) {
        let day = self.day;
        for i in 0..w.animals.len() {
            let a = w.animals[i];
            let Some(o) = a.owner.filter(|_| a.sp != Sp::Dog) else { continue };
            w.animals[i].owner = None;
            let Some(home) = self.haunt(a.sp) else { continue };
            if let Some(h) = w.herd_i(a.herd) {
                w.herds[h].home = home;
                w.herds[h].at = a.pos;
            }
            if self.p(o).dead.is_none() {
                self.pm(o).remember(day, format!("Let the {} go back to the wild.", a.sp.spec().name));
            }
        }
    }

    // ------------------------------------------------------------ people and animals

    /// Remember seeing something, but only the first time.
    pub fn first_sight(&mut self, id: Pid, s: &str) {
        let day = self.day;
        let p = self.pm(id);
        p.mood = (p.mood + 1.5).min(100.0);
        if !p.log.iter().any(|l| l.1 == s) {
            p.remember(day, s);
        }
    }

    /// What a hunter should go after, if there is enough of it to spare.
    pub fn quarry(&mut self, id: Pid, c: Vec2) -> Option<(u32, Vec2)> {
        let w = &self.wild;
        let day = self.day;
        let n = |s| w.count(s);
        let (deer, boar, hare, duck, wolf) = (n(Sp::Deer), n(Sp::Boar), n(Sp::Hare), n(Sp::Duck), n(Sp::Wolf));
        let me = self.p(id).pos;
        let spring = self.season() == Season::Spring;
        let mut best = (f32::MAX, None);
        w.near(c, 150.0, |a, d| {
            if a.act == Act::Den || a.owner.is_some() || a.y > 1.0 {
                return;
            }
            let age = a.age(day);
            let k = match a.sp {
                // Wolves close to the houses come first, whoever is hungry.
                Sp::Wolf if d < 75.0 && wolf > 3 => 0.2,
                Sp::Deer if deer > 115 && age > 0.8 && !(spring && a.female) => 0.9,
                Sp::Boar if boar > 28 && age > 0.8 => 1.2,
                Sp::Hare if hare > 130 => 1.5,
                Sp::Duck if duck > 62 && age > 0.6 && !spring => 1.8,
                _ => return,
            } * ((a.pos - me).length() + d * 0.4 + 20.0) * (0.8 + 0.4 * hash2(a.id as i32, id as i32 + (self.ticks / 160) as i32, 3));
            if k < best.0 {
                best = (k, Some((a.id, a.pos)));
            }
        });
        best.1.filter(|q| self.world.connected(c, q.1))
    }

    /// Loose an arrow. Returns the carcass to fetch, if it hit.
    pub fn shoot(&mut self, id: Pid, at: u32) -> Option<(u32, Vec2)> {
        let q = *self.wild.get(at)?;
        let me = self.p(id).pos;
        let day = self.day;
        self.wild.shots.push((me, q.pos));
        let skill = self.p(id).skill;
        let hit = (0.35 + skill * 0.4) * if matches!(q.act, Act::Flee | Act::Fly) { 0.45 } else { 1.0 } * if q.sp == Sp::Hare { 0.75 } else { 1.0 };
        let name = q.sp.spec().name;
        if !self.rng.chance(hit) {
            if matches!(q.sp, Sp::Boar | Sp::Wolf) && self.rng.chance(0.14) {
                let p = self.pm(id);
                p.health = (p.health - 30.0).max(20.0);
                p.remember(day, format!("Came off worse against a {name}."));
            }
            return None;
        }
        let who = self.p(id).name.clone();
        let mut w = std::mem::take(&mut self.wild);
        w.dead.push((at, format!("The {name} fell to {who}'s arrow.")));
        w.next += 1;
        let c = Carcass { id: w.next, sp: q.sp, pos: q.pos, yaw: q.yaw, meat: 100.0, day, size: q.size(day), claim: Some(id) };
        w.carcasses.push(c);
        if q.sp == Sp::Wolf {
            self.pm(id).remember(day, "Shot a wolf that came too near the houses.");
            self.wild_news(&mut w, 7, q.pos, 1.0, Some(id), |v| format!("{who} shot a wolf near {v}."));
        }
        self.bury(&mut w);
        self.wild = w;
        let p = self.pm(id);
        p.skill = (p.skill + 0.004).min(1.0);
        Some((c.id, c.pos))
    }

    /// Something worth going to look at near the village.
    pub fn sight(&mut self, c: Vec2, r: f32) -> Option<(u32, Vec2, Sp)> {
        let mut l = vec![];
        self.wild.near(c, r, |a, _| {
            if a.y < 1.0 && a.act != Act::Den && a.owner.is_none() && matches!(a.sp, Sp::Deer | Sp::Duck | Sp::Heron | Sp::Seal | Sp::Hen | Sp::Hare | Sp::Dolphin) {
                l.push((a.id, a.pos, a.sp));
            }
        });
        if l.is_empty() { None } else { Some(l[self.rng.below(l.len())]) }
    }
    /// Bread for the ducks: they come over to whoever is feeding them.
    pub fn feed(&mut self, id: Pid, at: u32) {
        let me = self.p(id).pos;
        let Some(h) = self.wild.get(at).map(|a| a.herd) else { return };
        for a in self.wild.animals.iter_mut().filter(|a| a.herd == h && (a.pos - me).length() < 22.0 && a.y < 0.5) {
            a.goal = me + (a.pos - me).normalize_or(Vec2::X) * 1.4;
            a.t = 9.0;
            a.act = if a.sp == Sp::Hen { Act::Walk } else { Act::Float };
            a.food = (a.food + 10.0).min(100.0);
        }
    }

    // ------------------------------------------------------------ words

    pub fn animal_title(&self, a: &Animal) -> String {
        let s = a.sp.spec();
        let age = a.age(self.day);
        if age < 0.6 {
            return format!("{} {}", if a.sp == Sp::Eagle { "An" } else { "A" }, if matches!(a.sp, Sp::Fox | Sp::Wolf | Sp::Bear) { format!("{} cub", s.name) } else { s.young.into() });
        }
        let old = age > s.life * 0.75;
        if a.sp == Sp::Dog {
            return format!("{}, {} dog", ["Bran", "Tass", "Garm", "Snute", "Fenn", "Moss", "Ulla", "Pike", "Bracken", "Trygg", "Nell", "Skip"][a.id as usize % 12], if old { "an old" } else { "a" });
        }
        let n = match (a.sp, a.female) {
            (Sp::Deer, true) => "hind",
            (Sp::Deer, false) => "stag",
            (Sp::Boar, true) => "wild sow",
            (Sp::Boar, false) => "wild boar",
            (Sp::Fox, true) => "vixen",
            (Sp::Fox, false) => "dog fox",
            (Sp::Wolf, true) => "she-wolf",
            (Sp::Bear, true) => "she-bear",
            (Sp::Duck, false) => "drake",
            _ => s.name,
        };
        let a = if old { "An old" } else if n.starts_with(['a', 'e', 'i', 'o', 'u']) { "An" } else { "A" };
        format!("{a} {n}")
    }

    pub fn animal_doing(&self, a: &Animal) -> String {
        let h = self.wild.herd_i(a.herd).map(|i| self.wild.herds[i]);
        if let Some(o) = a.owner {
            let n = &self.p(o).name;
            return match (a.sp, a.act) {
                (Sp::Dog, Act::Chase) => "Seeing off an intruder.".into(),
                (_, Act::Sleep) => format!("Waiting for {n}."),
                (Sp::Dog, _) => format!("Minding the flock with {n}."),
                _ => format!("Following {n}, who reared it by hand."),
            };
        }
        let what = h.and_then(|h| match h.prey {
            Prey::Beast(id) => self.wild.get(id).map(|q| format!("a {}", if q.age(self.day) < 0.6 { q.sp.spec().young } else { q.sp.spec().name })),
            Prey::Sheep(_) => Some("a sheep".into()),
            Prey::Shoal(_) => Some("fish".into()),
            Prey::None => None,
        });
        match (a.act, a.sp) {
            (Act::Flee, _) => "Running for its life.".into(),
            (Act::Stalk, _) => what.map_or("On the prowl.".into(), |w| format!("Stalking {w}.")),
            (Act::Chase, _) => what.map_or("Giving chase.".into(), |w| format!("Hunting {w}.")),
            (Act::Eat, _) => "Eating its kill.".into(),
            (Act::Sleep, Sp::Seal) => "Basking on the shore.".into(),
            (Act::Sleep, _) => "Lying up, half asleep.".into(),
            (Act::Den, Sp::Bear) => "Asleep for the winter.".into(),
            (Act::Den, _) => "In for the night.".into(),
            (Act::Graze, Sp::Fox) => "Listening for mice.".into(),
            (Act::Graze, Sp::Bear) => "Rooting for berries and grubs.".into(),
            (Act::Graze, Sp::Boar) => "Rooting about.".into(),
            (Act::Graze, Sp::Crow | Sp::Gull | Sp::Hen) => "Pecking about.".into(),
            (Act::Graze, Sp::Heron) => "Striking at a fish.".into(),
            (Act::Graze, _) if self.world.occ_at(a.pos) == OCC_FIELD => "Helping itself to somebody's field.".into(),
            (Act::Graze, _) => "Grazing.".into(),
            (Act::Idle, Sp::Heron) => "Standing still, watching the water.".into(),
            (Act::Idle, _) => "Looking about.".into(),
            (Act::Walk, Sp::Wolf) => "Roaming with the pack.".into(),
            (Act::Walk | Act::Follow, _) => "Moving on.".into(),
            (Act::Fly, _) => "On the wing.".into(),
            (Act::Soar, Sp::Gull) => "Wheeling over the nets.".into(),
            (Act::Soar, _) => "Circling high up.".into(),
            (Act::Swim, Sp::Whale) => "Passing slowly by.".into(),
            (Act::Swim, _) => "Swimming.".into(),
            (Act::Float, _) => "Paddling.".into(),
            (Act::Perch, _) => "Roosting.".into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wild_keeps_its_balance_for_two_years() {
        let mut s = Sim::new(5, Rivals::None);
        let start: Vec<usize> = Sp::ALL.iter().map(|&a| s.wild.count(a)).collect();
        let (mut caught, mut shot) = (0, 0);
        while s.day < 2.0 * YEAR {
            s.tick();
            for (_, how) in s.wild.fates.drain(..) {
                caught += how.contains("caught by") as u32;
                shot += how.contains("arrow") as u32;
            }
        }
        for sp in Sp::ALL.into_iter().filter(|s| !s.tame()) {
            let n = s.wild.count(sp);
            println!("{}: {} -> {n}", sp.spec().many, start[sp as usize]);
            assert!(n > 0 && n as f32 <= sp.spec().room * 1.3, "{} {}", n, sp.spec().many);
        }
        println!("{caught} caught, {shot} shot");
        assert!(caught > 5 && shot > 5);
        assert!(s.wild.animals.iter().all(|a| a.pos.is_finite() && World::inside(a.pos)));
        assert!(s.wild.animals.windows(2).all(|w| w[0].id < w[1].id) && s.wild.herds.windows(2).all(|w| w[0].id < w[1].id));
        assert!(s.villages.iter().all(|v| v.food > 0.0));
        let met = |w: &str| s.people.iter().filter(|p| p.log.iter().any(|l| l.1.contains(w))).count();
        println!("fish {}, seals {}, deer {}, ducklings {}, reared {}", met("Caught a fish"), met("seal"), met("the deer"), met("duckling"), met("Found a lost"));
        assert!(met("Caught a fish") > 0 && met("Found a lost") > 0);
    }
}

fn look_at(ticks: u64, id: u32) -> bool {
    (ticks + id as u64) % 10 == 5
}
