//! What the player is doing: camera, selection, orders, saving.
use crate::gfx::scene::{Camera, Decor};
use crate::sim::*;
use crate::util::*;
use glam::{Mat4, Vec2, Vec3, vec2, vec3, vec4};
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sel {
    None,
    Person(Pid),
    House(u32),
    Village(usize),
    Host(u32),
    Animal(u32),
    Shoal(usize),
    Wildlife,
    Retinue,
    Trade,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Voyage {
    pub seed: u32,
    pub tack: u32, // how many other lands were looked at
    pub rivals: Rivals,
    pub lead: Option<Pid>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Title,
    Play,
    Menu,
}

pub struct Game {
    pub sim: Sim,
    pub decor: Decor,
    pub cam: Camera,
    pub goal: Camera,
    pub vp: Mat4,
    pub eye: Vec3,
    pub size: Vec2,
    pub sel: Sel,
    pub active: Option<u32>,
    pub follow: bool,
    pub speed: f32,
    pub paused: bool,
    pub acc: f32,
    pub mode: Mode,
    pub all_news: bool,
    pub news: bool,
    pub help: bool,
    pub borders: bool,
    pub ask: Option<(usize, Vec2)>, // village the player right-clicked, and where
    pub toast: Option<(String, f32)>,
    pub ping: Option<(Vec2, f32)>,
    pub won_seen: bool,
    /// The plan for a voyage while the player makes up their mind: which land, how the lords there behave, and who leads.
    pub voyage: Option<Voyage>,
    pub names: Vec<(Vec2, Vec2, usize)>, // where village names are on the screen, to be clicked
    pub fresh_land: bool, // the renderer must reload the ground
    pub splat_age: f32,
    pub since_save: f32,
    pub new_seed: u32,
    pub new_rivals: Rivals,
    pub mini: Option<egui::TextureHandle>,
    pub quit: bool,
    pub music: bool,
    pub sound: bool,
    pub scale: f32,
    pub seen: usize,
    /// Scenery resolution as a share of the screen's, and what it has been lowered to for now.
    pub sharp: f32,
    pub sharp_now: f32,
    /// Lower the resolution by itself when the game is slow.
    pub ease: bool,
    /// Thinner grass and coarser shadows.
    pub light: bool,
    /// Height the Chronicle was dragged to, or 0 to fit what is in it.
    pub log: f32,
}

pub const MAC: bool = cfg!(target_os = "macos");

const MAGIC: &[u8; 8] = b"WARLRD07";
const BEFORE_FOG: &[u8; 8] = b"WARLRD06";
const BEFORE_TRADE: &[u8; 8] = b"WARLRD05";
const BEFORE_SAGA: &[u8; 8] = b"WARLRD04";
const BEFORE_SKILLS: &[u8; 8] = b"WARLRD03";
const BEFORE_CRAFTS: &[u8; 8] = b"WARLRD02";
const BEFORE_WILDLIFE: &[u8; 8] = b"WARLRD01";

pub fn save_path() -> PathBuf {
    #[cfg(windows)]
    if let Ok(d) = std::env::var("APPDATA") {
        return PathBuf::from(d).join("Warlords").join("land.save");
    }
    let base = std::env::var("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from(std::env::var("HOME").unwrap_or(".".into())).join(".local/share"));
    base.join("warlords/land.save")
}

pub fn encode(s: &Sim) -> Result<Vec<u8>, String> {
    let mut v = MAGIC.to_vec();
    v.extend(postcard::to_stdvec(s).map_err(|e| e.to_string())?);
    Ok(v)
}
pub fn decode(b: &[u8]) -> Result<Sim, String> {
    // Older saves have the same layout with the last parts missing: add those empty, then fill them.
    let missing = match b.get(..8) {
        Some(m) if m == MAGIC => 0,
        Some(m) if m == BEFORE_FOG => 1,
        Some(m) if m == BEFORE_TRADE => 2,
        Some(m) if m == BEFORE_SAGA => 3,
        Some(m) if m == BEFORE_SKILLS => 4,
        Some(m) if m == BEFORE_CRAFTS => 5,
        Some(m) if m == BEFORE_WILDLIFE => 6,
        _ => return Err("this save is from another version of the game".into()),
    };
    let mut v = b[8..].to_vec();
    if missing > 5 {
        v.extend(postcard::to_stdvec(&Wild::default()).map_err(|e| e.to_string())?);
    }
    if missing > 4 {
        v.extend(postcard::to_stdvec(&Craft::default()).map_err(|e| e.to_string())?);
    }
    if missing > 3 {
        v.push(0); // nobody has learned anything
    }
    if missing > 2 {
        v.extend(postcard::to_stdvec(&Saga::default()).map_err(|e| e.to_string())?);
    }
    if missing > 1 {
        v.extend(postcard::to_stdvec(&Market::default()).map_err(|e| e.to_string())?);
    }
    if missing > 0 {
        v.extend(postcard::to_stdvec(&Watch::default()).map_err(|e| e.to_string())?);
    }
    let mut s: Sim = postcard::from_bytes(&v).map_err(|e| e.to_string())?;
    if s.wild.animals.is_empty() {
        s.release_wild();
    }
    if s.craft.towns.is_empty() {
        s.open_mines();
    }
    if s.market.stalls.is_empty() {
        s.open_market();
    }
    s.buildings_dirty = true;
    s.craft.stale = true;
    Ok(s)
}

impl Game {
    pub fn new(sim: Sim) -> Game {
        let v = sim.villages.iter().find(|v| v.realm == PLAYER).unwrap_or(&sim.villages[0]);
        let at = v.c;
        let cam = Camera { at, y: sim.world.h(at), yaw: 0.7, dist: 75.0, tilt: 0.0 };
        let decor = Decor::new(&sim);
        let active = sim.hosts.iter().find(|h| h.realm == PLAYER).map(|h| h.id);
        let won_seen = sim.won;
        let seen = sim.events.len();
        Game {
            sim, decor, goal: cam.clone(), cam, vp: Mat4::IDENTITY, eye: Vec3::ZERO, size: vec2(1.0, 1.0), sel: Sel::None, active, follow: false, speed: 1.0, paused: false,
            acc: 0.0, mode: Mode::Title, all_news: false, news: true, help: false, borders: true, ask: None, toast: None, ping: None, won_seen, voyage: None, names: vec![], fresh_land: true,
            splat_age: 0.0, since_save: 0.0, new_seed: 0, new_rivals: Rivals::Neighbourly, mini: None, quit: false, music: true, sound: true, scale: if MAC { 1.0 } else { 1.1 }, seen,
            sharp: if MAC { 0.7 } else { 1.0 }, sharp_now: 1.0, ease: MAC, light: MAC, log: 0.0,
        }
    }

    /// Swap in another land but keep the player's settings.
    pub fn enter(&mut self, sim: Sim) {
        let mut g = Game::new(sim);
        (g.music, g.sound, g.scale, g.size, g.news, g.borders) = (self.music, self.sound, self.scale, self.size, self.news, self.borders);
        (g.sharp, g.sharp_now, g.ease, g.light, g.log) = (self.sharp, self.sharp_now, self.ease, self.light, self.log);
        g.mode = Mode::Play;
        *self = g;
    }

    /// Open the choice between sailing on and staying.
    pub fn plan_voyage(&mut self) {
        let (go, _) = self.sim.retinue();
        let lead = self.active.and_then(|a| self.sim.host(a)).map(|h| h.captain).filter(|c| go.contains(c)).or(go.first().copied());
        self.voyage = Some(Voyage { seed: self.sim.course(0), tack: 0, rivals: self.sim.rivals, lead });
        self.won_seen = true;
    }
    pub fn stay(&mut self) {
        self.sim.make_peace();
        self.voyage = None;
    }
    pub fn sail(&mut self) {
        let Some(v) = self.voyage.take() else { return };
        let s = self.sim.set_sail(v.seed, v.rivals, v.lead);
        self.enter(s);
        self.new_seed = v.seed;
        self.new_rivals = v.rivals;
    }

    /// The player's settings, one to a line. They are kept beside the save.
    pub fn settings(&self) -> String {
        format!("music {}\nsound {}\nborders {}\ntext {:.2}\nsharpness {:.2}\nease {}\nlight {}\nchronicle {:.0}\n", self.music, self.sound, self.borders, self.scale, self.sharp, self.ease, self.light, self.log)
    }
    /// Anything missing or unreadable keeps the value it has.
    pub fn use_settings(&mut self, s: &str) {
        for (k, v) in s.lines().filter_map(|l| l.split_once(' ')) {
            let yes = |b: &mut bool| *b = v.parse().unwrap_or(*b);
            let num = |f: &mut f32, lo: f32, hi: f32| *f = v.parse().ok().filter(|x: &f32| x.is_finite()).map_or(*f, |x| x.clamp(lo, hi));
            match k {
                "music" => yes(&mut self.music),
                "sound" => yes(&mut self.sound),
                "borders" => yes(&mut self.borders),
                "text" => num(&mut self.scale, 0.6, 2.5),
                "sharpness" => num(&mut self.sharp, 0.4, 1.0),
                "ease" => yes(&mut self.ease),
                "light" => yes(&mut self.light),
                "chronicle" => num(&mut self.log, 0.0, 3000.0),
                _ => {}
            }
        }
    }

    pub fn save(&mut self, wait: bool) {
        self.since_save = 0.0;
        let data = match encode(&self.sim) {
            Ok(d) => d,
            Err(e) => return self.say(format!("Could not save: {e}")),
        };
        let job = move || -> std::io::Result<()> {
            let p = save_path();
            std::fs::create_dir_all(p.parent().unwrap())?;
            let tmp = p.with_extension("tmp");
            std::fs::write(&tmp, data)?;
            std::fs::rename(tmp, p)
        };
        if wait {
            match job() {
                Ok(()) => self.say("Saved."),
                Err(e) => self.say(format!("Could not save: {e}")),
            }
        } else {
            std::thread::spawn(move || {
                if let Err(e) = job() {
                    eprintln!("autosave failed: {e}");
                }
            });
        }
    }
    pub fn load() -> Result<Sim, String> {
        decode(&std::fs::read(save_path()).map_err(|e| e.to_string())?)
    }
    /// Before a new land replaces the saved one, keep the old one beside it.
    pub fn keep_old_save() {
        let p = save_path();
        if p.exists() {
            let _ = std::fs::rename(&p, p.with_extension("previous"));
        }
    }

    pub fn say(&mut self, s: impl Into<String>) {
        self.toast = Some((s.into(), 4.0));
    }

    pub fn update(&mut self, dt: f32) {
        let run = if self.paused || self.mode == Mode::Menu || self.voyage.is_some() { 0.0 } else { self.speed };
        self.acc += dt.min(0.1) * run;
        let t = std::time::Instant::now();
        while self.acc >= DT {
            self.sim.tick();
            self.acc -= DT;
            if t.elapsed().as_millis() > 14 {
                self.acc = self.acc.min(DT);
            }
        }
        let c = self.cam.clone();
        self.decor.update(&mut self.sim, dt * if run > 0.0 { run.min(2.0) } else { 0.0 }, &c);
        if self.mode == Mode::Title {
            self.goal.yaw += dt * 0.035;
            self.goal.dist = 95.0;
        } else {
            self.since_save += dt;
            if self.since_save > 300.0 {
                self.save(false);
            }
        }
        if let Sel::Person(p) = self.sel {
            if self.follow && self.sim.out_of_sight(p) {
                self.follow = false;
                self.say(format!("{} is out of sight.", self.sim.p(p).name));
            }
        }
        if self.follow {
            match self.sel {
                Sel::Person(p) => self.goal.at = self.sim.p(p).pos,
                Sel::Host(h) => {
                    if let Some(h) = self.sim.host(h) {
                        self.goal.at = h.pos;
                    }
                }
                Sel::Animal(a) => {
                    if let Some(a) = self.sim.wild.get(a) {
                        self.goal.at = a.pos;
                    }
                }
                Sel::Shoal(k) => self.goal.at = self.sim.wild.shoals[k].pos,
                _ => self.follow = false,
            }
        }
        if let Sel::Animal(a) = self.sel {
            if self.sim.wild.get(a).is_none() {
                let how = self.sim.wild.fates.iter().rev().find(|f| f.0 == a).map(|f| f.1.clone());
                self.say(how.unwrap_or("It is gone.".into()));
                (self.sel, self.follow) = (Sel::None, false);
            }
        }
        if self.active.is_none_or(|a| self.sim.host(a).is_none_or(|h| h.realm != PLAYER)) {
            self.active = self.sim.hosts.iter().find(|h| h.realm == PLAYER && h.militia.is_none()).map(|h| h.id);
        }
        if let Sel::Host(h) = self.sel {
            if self.sim.host(h).is_none_or(|h| !self.sim.sees_host(h)) {
                self.sel = Sel::None;
            }
        }
        if self.sim.won && !self.won_seen && self.mode == Mode::Play {
            self.plan_voyage();
        }
        if let Some(t) = &mut self.toast {
            t.1 -= dt;
            if t.1 < 0.0 {
                self.toast = None;
            }
        }
        if let Some(p) = &mut self.ping {
            p.1 -= dt;
            if p.1 < 0.0 {
                self.ping = None;
            }
        }
        // Ease the camera, up in the air if it follows a bird.
        let lift = match self.sel {
            Sel::Animal(a) if self.follow => self.sim.wild.get(a).map_or(0.0, |a| a.y.max(0.0)),
            _ => 0.0,
        };
        let g = &mut self.goal;
        g.at = g.at.clamp(Vec2::splat(20.0), Vec2::splat(1004.0));
        g.dist = g.dist.clamp(5.0, 900.0);
        g.tilt = g.tilt.clamp(-0.7, 0.7);
        g.y = self.sim.world.h(g.at).max(0.0) + lift;
        let k = 1.0 - (-dt * 9.0).exp();
        let c = &mut self.cam;
        c.at = c.at.lerp(g.at, k);
        c.y = lerp(c.y, g.y, 1.0 - (-dt * 4.0).exp());
        c.yaw = lerp(c.yaw, g.yaw, k);
        c.dist = lerp(c.dist, g.dist, k);
        c.tilt = lerp(c.tilt, g.tilt, k);
        let (vp, eye) = c.matrix(&self.sim.world, self.size.x / self.size.y);
        self.vp = vp;
        self.eye = eye;
    }

    pub fn pan(&mut self, d: Vec2) {
        let (s, c) = self.goal.yaw.sin_cos();
        self.goal.at += vec2(c, -s) * d.x + vec2(-s, -c) * d.y;
        self.follow = false;
    }

    /// World position to pixels.
    pub fn project(&self, p: Vec3) -> Option<Vec2> {
        let q = self.vp * vec4(p.x, p.y, p.z, 1.0);
        (q.w > 0.3).then(|| vec2(q.x / q.w * 0.5 + 0.5, 0.5 - q.y / q.w * 0.5) * self.size)
    }
    pub fn on_ground(&self, p: Vec2) -> Vec3 {
        vec3(p.x, self.sim.world.stand(p), p.y)
    }
    pub fn ground_at(&self, px: Vec2) -> Option<Vec2> {
        let n = px / self.size * vec2(2.0, -2.0) + vec2(-1.0, 1.0);
        let q = self.vp.inverse() * vec4(n.x, n.y, 0.5, 1.0);
        let d = (q.truncate() / q.w - self.eye).normalize();
        let mut t = 0.5;
        let mut p = self.eye;
        while t < 4000.0 {
            p = self.eye + d * t;
            let h = self.sim.world.h(vec2(p.x, p.z)).max(0.0);
            if p.y < h {
                // Refine between the last two steps.
                let (mut a, mut b) = (t * 0.96 - 0.3, t);
                for _ in 0..12 {
                    let m = (a + b) * 0.5;
                    let q = self.eye + d * m;
                    if q.y < self.sim.world.h(vec2(q.x, q.z)).max(0.0) { b = m } else { a = m }
                }
                p = self.eye + d * b;
                let p = vec2(p.x, p.z);
                return crate::world::World::inside(p).then_some(p);
            }
            t = t * 1.02 + 0.2;
        }
        let _ = p;
        None
    }

    /// The village whose name is under the pointer.
    pub fn name_at(&self, px: Vec2) -> Option<usize> {
        self.names.iter().rev().find(|(a, b, _)| px.cmpge(*a).all() && px.cmple(*b).all()).map(|n| n.2)
    }
    pub fn pick(&self, px: Vec2) -> Sel {
        if let Some(v) = self.name_at(px) {
            return Sel::Village(v);
        }
        let mut best: (f32, Sel) = (f32::MAX, Sel::None);
        let k = self.size.y / 1440.0;
        let unseen = self.sim.unseen();
        for &id in &self.sim.live {
            let p = self.sim.p(id);
            if p.inside || p.host.is_some_and(|h| unseen.contains(&h)) {
                continue;
            }
            let w = self.on_ground(p.pos) + Vec3::Y * if p.captain { 1.2 } else { 0.6 };
            let Some(s) = self.project(w) else { continue };
            let dist = (w - self.eye).length();
            let r = (1500.0 * k / dist).clamp(16.0 * k, 90.0 * k);
            let d = (s - px).length();
            if d < r && d + dist * 0.05 < best.0 {
                best = (d + dist * 0.05, Sel::Person(id));
            }
        }
        for a in self.sim.wild.animals.iter().filter(|a| a.act != Act::Den) {
            let g = a.pos;
            let y = self.sim.world.h(g).max(self.sim.world.river_at(g)).max(0.0) + a.y.max(0.0) + if a.sp.flies() { 0.1 } else { 0.4 };
            let w = vec3(g.x, y, g.y);
            let Some(s) = self.project(w) else { continue };
            let dist = (w - self.eye).length();
            if dist > 420.0 {
                continue;
            }
            let big = if a.sp == Sp::Whale { 6.0 } else { 1.0 };
            let r = (1100.0 * big * k / dist).clamp(13.0 * k, 80.0 * big * k);
            let d = (s - px).length();
            if d < r && d + dist * 0.05 < best.0 {
                best = (d + dist * 0.05, Sel::Animal(a.id));
            }
        }
        if let Sel::Animal(_) = best.1 {
            return best.1;
        }
        if let Sel::Person(p) = best.1 {
            if self.sim.p(p).captain && self.sim.realm_of(p) == PLAYER {
                return Sel::Host(self.sim.p(p).host.unwrap());
            }
            return best.1;
        }
        let Some(g) = self.ground_at(px) else { return Sel::None };
        if self.sim.world.is_water(g) && self.cam.dist < 250.0 {
            if let Some(k) = self.sim.wild.shoal_near(g, 4.5) {
                return Sel::Shoal(k);
            }
        }
        let ray = (vec3(g.x, self.sim.world.h(g), g.y) - self.eye).normalize();
        let mut best = (f32::MAX, Sel::None);
        for (i, b) in self.sim.buildings.iter().enumerate() {
            let c = vec3(b.p.x, self.sim.world.h(b.p) + 1.7, b.p.y);
            let along = (c - self.eye).dot(ray);
            let miss = (c - self.eye - ray * along).length();
            if miss < b.kind.half().max_element() + 0.4 && along < best.0 {
                best = (along, Sel::House(i as u32));
            }
        }
        if best.1 != Sel::None && self.cam.dist < 230.0 {
            return best.1;
        }
        match self.village_at(g) {
            Some(v) => Sel::Village(v),
            None => Sel::None,
        }
    }
    pub fn village_at(&self, p: Vec2) -> Option<usize> {
        self.sim.villages.iter().position(|v| (v.c - p).length() < 34.0)
    }

    pub fn right_click(&mut self, px: Vec2) {
        let Some(h) = self.active else { return self.say("You have no captain to send.") };
        if let Some(v) = self.name_at(px) {
            self.ask = Some((v, px));
            return;
        }
        // An enemy captain or soldier under the pointer: ride to meet them.
        if let Sel::Person(p) = self.pick(px) {
            if let Some(o) = self.sim.p(p).host.and_then(|x| self.sim.host(x)) {
                if o.realm != PLAYER {
                    let o = o.id;
                    self.give(h, Order::Attack(o));
                    return;
                }
            }
        }
        let Some(g) = self.ground_at(px) else { return };
        match self.village_at(g) {
            Some(v) => self.ask = Some((v, px)),
            None => {
                self.ask = None;
                self.ping = Some((g, 1.2));
                self.give(h, Order::Go(g));
            }
        }
    }
    pub fn give(&mut self, h: u32, o: Order) {
        self.sim.order(h, o);
        if let Some(h) = self.sim.host(h) {
            if h.path.is_empty() && !h.note.is_empty() && o != Order::Hold {
                let n = h.note.clone();
                self.say(n);
            }
        }
    }
    pub fn look_at(&mut self, p: Vec2, dist: f32) {
        self.goal.at = p;
        self.goal.dist = self.goal.dist.min(dist).max(dist * 0.5);
        self.follow = false;
    }
    pub fn next_captain(&mut self) {
        let l: Vec<u32> = self.sim.hosts.iter().filter(|h| h.realm == PLAYER && h.militia.is_none()).map(|h| h.id).collect();
        if l.is_empty() {
            return;
        }
        let i = self.active.and_then(|a| l.iter().position(|&x| x == a)).map_or(0, |i| (i + 1) % l.len());
        self.active = Some(l[i]);
        self.sel = Sel::Host(l[i]);
        let p = self.sim.host(l[i]).unwrap().pos;
        self.look_at(p, 80.0);
    }
    /// Drop in on somebody with something going on.
    pub fn meet_someone(&mut self) {
        let mut r = Rng::new((self.decor.time * 1000.0) as u64);
        let mut best = (f32::MIN, 0);
        for _ in 0..40 {
            if self.sim.live.is_empty() {
                return;
            }
            let id = self.sim.live[r.below(self.sim.live.len())];
            let p = self.sim.p(id);
            let mut k = r.f() * 3.0 + p.log.len() as f32 * 0.4;
            if p.inside { k -= 6.0 }
            if self.sim.out_of_sight(id) { continue }
            if self.sim.realm_of(id) == PLAYER { k += 2.0 }
            if Sel::Person(id) == self.sel { k -= 50.0 }
            if k > best.0 {
                best = (k, id);
            }
        }
        self.sel = Sel::Person(best.1);
        self.goal.at = self.sim.p(best.1).pos;
        self.goal.dist = 16.0;
        self.follow = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rayon::prelude::*;

    #[test]
    fn save_round_trip_continues_identically() {
        let mut a = Sim::new(11, Rivals::Contested);
        for _ in 0..3000 {
            a.tick();
        }
        // A loaded land starts with an empty neighbour grid, which refills at once.
        let mut b = decode(&encode(&a).unwrap()).unwrap();
        assert_eq!(a.ticks, b.ticks);
        assert_eq!(a.live, b.live);
        assert_eq!(a.world.trees.len(), b.world.trees.len());
        for _ in 0..200 {
            b.tick();
        }
        assert!(b.live.iter().all(|&p| b.p(p).pos.is_finite()));
    }

    #[test]
    fn saves_from_before_the_wildlife_still_open() {
        let mut a = Sim::new(11, Rivals::None);
        (a.wild, a.craft, a.market) = (Wild::default(), Craft::default(), Market::default());
        a.deer = (0..40).map(|k| { let p = a.villages[0].c + vec2(k as f32, 60.0); Beast { pos: p, prev: p, yaw: 0.0, goal: p, t: 0.0, owner: 0, shade: 0 } }).collect();
        let mut old = encode(&a).unwrap();
        old.truncate(old.len() - postcard::to_stdvec(&Wild::default()).unwrap().len() - postcard::to_stdvec(&Craft::default()).unwrap().len() - 1 - SAGA);
        old[..8].copy_from_slice(BEFORE_WILDLIFE);
        let mut b = decode(&old).unwrap();
        assert_eq!(a.live, b.live);
        assert!(b.deer.is_empty() && b.wild.count(Sp::Deer) >= 40 && b.wild.count(Sp::Wolf) > 0);
        for _ in 0..200 {
            b.tick();
        }
        // Real saves, when there are some to try: WARLORDS_SAVES="a.save b.save"
        for f in std::env::var("WARLORDS_SAVES").unwrap_or_default().split_whitespace() {
            let mut s = decode(&std::fs::read(f).unwrap()).unwrap();
            let folk = s.live.len();
            for _ in 0..4800 {
                s.tick();
            }
            println!("{f}: {folk} people, {} animals, {}", s.wild.animals.len(), s.date(s.day));
            assert!(decode(&encode(&s).unwrap()).is_ok());
        }
    }

    #[test]
    fn broken_saves_are_refused() {
        assert!(decode(b"nonsense").is_err());
        assert!(decode(b"WARLRD01xx").is_err());
        assert!(decode(b"WARLRD02xx").is_err());
        assert!(decode(b"WARLRD03xx").is_err());
        assert!(decode(b"WARLRD04xx").is_err());
    }

    #[test]
    fn settings_survive_and_bad_ones_are_ignored() {
        let mut g = Game::new(Sim::new(7, Rivals::None));
        (g.music, g.scale, g.sharp, g.ease, g.light, g.log) = (false, 1.3, 0.6, true, true, 512.0);
        let kept = g.settings();
        let mut h = Game::new(Sim::new(7, Rivals::None));
        h.use_settings(&kept);
        assert_eq!(h.settings(), kept);
        h.use_settings("sharpness NaN\ntext lots\nmusic\nnonsense 4\nlight maybe\n");
        assert_eq!(h.settings(), kept);
        h.use_settings("sharpness 9\n");
        assert_eq!(h.sharp, 1.0);
    }

    /// Put a rival host in the player's first village, and let them sort it out.
    fn meeting(rivals: Rivals, posture: Posture, ours: usize, theirs: usize) -> (Sim, u32, u32) {
        meeting_in(7, rivals, posture, ours, theirs)
    }
    fn meeting_in(seed: u32, rivals: Rivals, posture: Posture, ours: usize, theirs: usize) -> (Sim, u32, u32) {
        let mut s = Sim::new(seed, rivals);
        let home = s.villages.iter().position(|v| v.realm == PLAYER).unwrap();
        let c = s.villages[home].c;
        let a = s.hosts.iter().find(|h| h.realm == PLAYER).unwrap().id;
        let (b, from) = s.hosts.iter().find(|h| h.realm != PLAYER).map(|h| (h.id, s.p(h.captain).village as usize)).unwrap();
        for (h, v, n) in [(a, home, ours), (b, from, theirs)] {
            while s.host(h).unwrap().size() > n {
                let m = *s.host(h).unwrap().members.last().unwrap();
                s.leave_host(m);
            }
            let more = n - s.host(h).unwrap().size();
            s.muster(h, v, more);
            assert_eq!(s.host(h).unwrap().size(), n);
        }
        s.host_mut(a).unwrap().posture = posture;
        let h = s.host_mut(b).unwrap();
        (h.pos, h.think, h.path) = (c + vec2(4.0, 2.0), 900.0, vec![]);
        for p in h.members.clone().into_iter().chain([h.captain]) {
            s.pm(p).pos = c + vec2(8.0, 3.0);
        }
        (s, a, b)
    }
    const SAGA: usize = 4 + 2 + 3; // bytes of an empty one, of an empty market and of an empty watch
    fn run(s: &mut Sim, seconds: usize) {
        for _ in 0..seconds * 20 {
            s.tick();
        }
    }
    fn told(s: &Sim, w: &str) -> bool {
        s.events.iter().any(|e| e.text.contains(w))
    }

    #[test]
    fn a_weaker_visitor_backs_down_from_a_gentle_host() {
        let (mut s, a, b) = meeting(Rivals::Neighbourly, Posture::Gentle, 20, 9);
        run(&mut s, 12);
        assert_eq!(s.host(a).unwrap().facing.map(|f| f.0), Some(b));
        assert!(s.host(a).unwrap().describe(&s).starts_with("Facing"));
        run(&mut s, 15);
        assert!(told(&s, "drawn up") && told(&s, "backed down") && !told(&s, "lost patience"));
        assert!(!s.host(b).unwrap().path.is_empty());
        // Loading a save in the middle of one simply starts it over.
        assert!(decode(&encode(&s).unwrap()).unwrap().hosts.len() == s.hosts.len());
    }

    /// A host is sent from one side of a village to the other. Did it go through the middle, and did it arrive?
    /// The rival host inside is either known of when they set out, or settles in behind their backs.
    fn passing(ours: usize, theirs: usize, seconds: usize, stop: bool, known: bool) -> (Sim, bool, bool) {
        let (mut s, a, b) = meeting(Rivals::Neighbourly, Posture::Gentle, ours, theirs);
        let v = s.villages.iter().position(|v| v.realm == PLAYER).unwrap();
        s.villages[v].realm = 3; // it belongs to those who rest in it
        let other = s.villages[v].near[0] as usize;
        s.villages[other].realm = PLAYER; // somewhere to go home to
        s.host_mut(b).unwrap().realm = 3;
        s.host_mut(b).unwrap().pos = s.villages[v].c + vec2(4.0, 2.0);
        let c = s.villages[v].c;
        s.host_mut(a).unwrap().food = 500.0;
        // The two sides of the village furthest apart that have a road through it.
        let w = &s.world;
        let ring: Vec<_> = (0..24).map(|k| c + glam::Vec2::from_angle(k as f32 * 0.2618) * 45.0).filter(|&p| w.walkable(p) && w.connected(c, p)).collect();
        let mut best = None;
        let mut search = Default::default();
        for &p in &ring {
            for &q in ring.iter().filter(|q| (**q - p).length() > 80.0) {
                let Some(l) = s.world.path(&mut search, p, q, false) else { continue };
                let near = l.iter().map(|n| (*n - c).length()).fold(f32::MAX, f32::min);
                if best.is_none_or(|b: (f32, _, _)| near < b.0) {
                    best = Some((near, p, q));
                }
            }
        }
        let (near, from, to) = best.unwrap();
        assert!(near < 18.0, "no road through: {near}");
        s.host_mut(a).unwrap().pos = from;
        for p in s.host(a).unwrap().members.clone().into_iter().chain([s.host(a).unwrap().captain]) {
            s.pm(p).pos = from;
        }
        if stop {
            s.order(a, Order::Village(v as u16, Deed::Visit));
            assert!((0..200).any(|_| {
                run(&mut s, 1);
                s.host(a).unwrap().path.is_empty()
            }));
            run(&mut s, 3);
        }
        let rest = s.host(b).unwrap().pos;
        if !known {
            s.host_mut(b).unwrap().pos = rest + vec2(200.0, 0.0);
        }
        s.order(a, Order::Go(to));
        s.host_mut(b).unwrap().pos = rest;
        let across = (to - c).normalize();
        let mut through = false;
        for _ in 0..seconds {
            run(&mut s, 1);
            let Some(h) = s.host(a) else { break };
            through |= (h.pos - c).length() < 18.0 && (h.pos - c).dot(across) > 8.0;
            if (h.pos - to).length() < 3.0 || h.yields {
                break;
            }
        }
        let there = s.host(a).is_some_and(|h| (h.pos - to).length() < 3.0);
        (s, through, there)
    }

    #[test]
    fn nobody_marches_past_a_rival_host_in_a_village() {
        // The village is taken while they are on their way: they are stopped, and an even host turns back.
        let (s, through, there) = passing(11, 11, 200, false, false);
        assert!(!through && !there && told(&s, "bars the way through") && told(&s, "backed down"));
        // They know of it: they go round.
        let (_, through, there) = passing(11, 11, 400, false, true);
        assert!(!through && there);
        // Stopping there first does not help.
        let (s, through, there) = passing(11, 11, 35, true, true);
        assert!(!through && !there && told(&s, "drawn up"));
    }

    #[test]
    fn the_march_goes_on_when_the_way_is_clear() {
        // Outnumbered, the others give way, and the road is open.
        let (s, _, there) = passing(24, 9, 400, false, false);
        assert!(there && told(&s, "bars the way through") && told(&s, "backed down"));
    }

    #[test]
    fn even_visitors_leave_a_gentle_host_and_fight_a_firm_one() {
        let (mut s, _, b) = meeting(Rivals::Neighbourly, Posture::Gentle, 11, 11);
        run(&mut s, 30);
        assert!(s.host(b).unwrap().path.is_empty());
        run(&mut s, 15);
        assert!(told(&s, "backed down") && !told(&s, "lost patience"));
        let (mut s, _, _) = meeting(Rivals::Neighbourly, Posture::Firm, 11, 11);
        run(&mut s, 32);
        assert!(told(&s, "lost patience"));
    }

    /// The player's first village, with walls all round and a host of the Red Thane's sent against it.
    fn walled(posture: Posture, size: usize) -> (Sim, usize, u32) {
        let mut s = Sim::new(7, Rivals::Neighbourly);
        let v = s.villages.iter().position(|v| v.realm == PLAYER).unwrap();
        s.set_guard(v, true);
        s.finish_wall(v);
        let (h, from) = s.hosts.iter().find(|h| h.realm == 2).map(|h| (h.id, s.p(h.captain).village as usize)).unwrap();
        let more = size - s.host(h).unwrap().size();
        s.muster(h, from, more);
        s.host_mut(h).unwrap().food = 900.0;
        s.host_mut(h).unwrap().posture = posture;
        s.order(h, Order::Village(v as u16, Deed::WinOver));
        (s, v, h)
    }
    fn until(s: &mut Sim, seconds: usize, w: &str) -> bool {
        (0..seconds).any(|_| {
            run(s, 1);
            told(s, w)
        })
    }

    #[test]
    fn walls_leave_every_road_open() {
        for seed in [7, 23] {
            let mut s = Sim::new(seed, Rivals::None);
            for v in 0..s.villages.len() {
                let c = s.villages[v].c;
                s.set_guard(v, true);
                s.finish_wall(v);
                let w = s.town(v).wall.clone().unwrap();
                assert!(w.encloses(c) && w.whole());
                assert!(w.gates().count() >= 1, "no gate in {}", s.villages[v].name);
                let gaps = w.segs.iter().filter(|s| s.part == Part::Gap).count();
                assert!(gaps * 3 < w.segs.len() * 2, "{gaps} gaps in {}", s.villages[v].name);
                println!("{seed} {}: {} stretches, {} gates, {gaps} gaps", s.villages[v].name, w.segs.len(), w.gates().count());
                for &o in &s.villages[v].near.clone() {
                    let to = s.villages[o as usize].c;
                    let path = s.world.path(&mut s.search, c, to, false).expect("shut in");
                    // And the way out is not through the stone.
                    assert!(path.iter().all(|p| w.segs.iter().all(|g| g.part != Part::Wall || (g.mid() - *p).length() > 0.6)));
                }
            }
        }
    }

    #[test]
    fn a_village_on_its_guard_raises_its_own_walls() {
        let mut s = Sim::new(7, Rivals::None);
        let v = s.villages.iter().position(|v| v.realm == PLAYER).unwrap();
        s.set_guard(v, true);
        let mut days = 0;
        while !told(&s, "are finished") && days < 24 {
            run(&mut s, 240);
            days += 1;
        }
        println!("walls took {days} days; food {:.0}, wood {:.0}", s.villages[v].food, s.villages[v].wood);
        assert!((3..24).contains(&days));
        // The rest of life goes on, and the watch goes up.
        assert!(s.villages[v].food > 0.0);
        assert!((0..240).any(|_| {
            run(&mut s, 1);
            s.live.iter().any(|&p| s.p(p).task.kind == Kind::Guard)
        }));
        assert!(decode(&encode(&s).unwrap()).unwrap().town(v).shut());
    }

    #[test]
    fn walls_turn_away_the_firm_and_let_in_the_gentle() {
        let (mut s, v, h) = walled(Posture::Firm, 12);
        assert!(s.might(s.host(h).unwrap()) < s.guard_might(v));
        assert!(until(&mut s, 900, "turned away"));
        assert!(!s.town(v).wall.as_ref().unwrap().encloses(s.host(h).unwrap().pos));
        let (mut s, v, h) = walled(Posture::Gentle, 14);
        assert!((0..900).any(|_| {
            run(&mut s, 1);
            s.town(v).wall.as_ref().unwrap().encloses(s.host(h).unwrap().pos)
        }));
        assert!(!told(&s, "beating on"));
    }

    #[test]
    fn the_fierce_must_break_the_gates_under_fire() {
        let (mut s, v, h) = walled(Posture::Fierce, 30);
        assert!(until(&mut s, 900, "beating on"));
        let was = s.host(h).unwrap().size();
        let mut flew = 0;
        for _ in 0..60 * 20 {
            s.tick();
            flew = flew.max(s.craft.shots.len());
            if told(&s, "given way") {
                break;
            }
        }
        println!("{was} came, {} left when the gates gave way", s.host(h).map_or(0, |h| h.size()));
        assert!(flew > 0 && told(&s, "given way"));
        assert!(until(&mut s, 60, "taken up arms"));
        assert!(s.town(v).wall.as_ref().unwrap().gate <= 0.0);
    }

    #[test]
    fn a_fierce_captain_puts_the_smith_to_swords_and_the_host_takes_them_up() {
        let mut s = Sim::new(7, Rivals::None);
        assert!(s.craft.towns.iter().filter(|t| t.mine.is_some()).count() >= 2);
        let v = s.villages.iter().position(|v| v.realm == PLAYER).unwrap();
        let h = s.hosts[0].id;
        let bare = s.might(s.host(h).unwrap());
        s.craft.towns[v].iron = 60.0;
        s.villages[v].wood = 100.0;
        s.host_mut(h).unwrap().posture = Posture::Fierce;
        s.order(h, Order::Village(v as u16, Deed::Smithy));
        for _ in 0..4 {
            run(&mut s, 240);
        }
        let host = s.host(h).unwrap();
        println!("{} swords for {} after four days", s.armed(host, Make::Swords), host.size());
        assert!(s.armed(host, Make::Swords) >= 4 && s.might(host) > bare + 1.5);
        assert_eq!(s.gear(host.captain), Some(Make::Swords));
        for e in s.events.iter().filter(|e| e.text.contains("from the smithy")) {
            println!("{}", e.text);
        }
        assert!(told(&s, "took 1 sword from the smithy") && told(&s, "armed now"));
        // They go back on the rack when everybody goes home.
        let n = s.armed(host, Make::Swords) + s.town(v).has(Make::Swords) as usize;
        s.disband(h);
        assert!(s.town(v).has(Make::Swords) as usize + s.craft.towns.iter().enumerate().filter(|t| t.0 != v).map(|t| t.1.has(Make::Swords) as usize).sum::<usize>() >= n.min(40));
    }

    #[test]
    fn a_rack_full_of_weapons_is_handed_out_in_one_entry() {
        let mut s = Sim::new(7, Rivals::None);
        let v = s.villages.iter().position(|v| v.realm == PLAYER).unwrap();
        s.craft.towns[v].stock = vec![0, 3, 2];
        s.tick();
        run(&mut s, 20);
        let l: Vec<&str> = s.events.iter().filter(|e| e.text.contains("from the smithy")).map(|e| e.text.as_str()).collect();
        println!("{l:?}");
        assert!(l.len() == 1 && l[0].contains("took 3 bows and 2 swords from the smithy") && l[0].contains("5 of"));
    }

    #[test]
    fn captains_keep_out_of_reach_in_a_fight() {
        for seed in [3, 7, 23] {
            let (mut s, a, b) = meeting_in(seed, Rivals::Contested, Posture::Fierce, 14, 14);
            s.order(a, Order::Attack(b));
            let (mut n, mut reached, mut led) = (0, 0, 0);
            for _ in 0..120 * 20 {
                s.tick();
                let (Some(h), Some(e)) = (s.host(a), s.host(b)) else { break };
                if !h.fighting || s.ticks % 20 != 0 || h.members.len() < 3 || e.members.len() < 3 {
                    continue;
                }
                for (h, e) in [(h, e), (e, h)] {
                    let near = |p: Pid| e.members.iter().map(|&m| (s.p(m).pos - s.p(p).pos).length()).fold(f32::MAX, f32::min);
                    n += 1;
                    reached += usize::from(near(h.captain) < 2.0);
                    led += h.members.iter().filter(|&&m| near(m) < 2.0).count();
                }
            }
            println!("land {seed}: a foe within reach of the captain in {reached} of {n} cases, {:.1} followers on average", led as f32 / n as f32);
            assert!(n > 8 && reached * 8 <= n);
        }
    }

    #[test]
    fn a_wounded_captain_leads_on_and_learns() {
        let mut s = Sim::new(7, Rivals::None);
        let h = s.hosts[0].id;
        let c = s.hosts[0].captain;
        // Most blows that bring a captain down only wound them.
        let mut led_on = 0;
        for _ in 0..12 {
            s.hurt(c, 90.0, false);
            if s.p(c).dead.is_some() {
                break;
            }
            led_on += 1;
            assert!(s.host(h).unwrap().captain == c && s.p(c).captain);
        }
        assert!(led_on > 0);
        let c = s.host(h).unwrap().captain;
        s.pm(c).captain = true;
        for _ in 0..40 {
            s.learn(c, Knack::Speech, 0.1);
        }
        assert!(s.knack(c, Knack::Speech) > 0.9 && s.knack(c, Knack::Speech) <= 1.0 && s.knack(c, Knack::Works) == 0.0);
        assert!(told(&s, "has become a renowned speaker"));
    }

    #[test]
    fn a_renowned_captain_who_falls_gets_a_monument() {
        let fall = |known: f32| {
            let mut s = Sim::new(7, Rivals::None);
            let c = s.hosts[0].captain;
            s.skills.insert(c, vec![0.1, known]);
            while s.p(c).dead.is_none() {
                s.hurt(c, 90.0, true);
            }
            (s, c)
        };
        let count = |s: &Sim| s.buildings.iter().filter(|b| b.kind == BKind::Monument).count();
        let (s, _) = fall(0.6);
        assert!(count(&s) == 0 && !told(&s, "monument"));
        let (mut s, c) = fall(0.8);
        assert!(count(&s) == 1 && told(&s, "the renowned fighter, and will raise a monument"));
        let b = s.buildings.iter().position(|b| b.kind == BKind::Monument).unwrap();
        assert!(s.buildings[b].village == s.p(c).village && s.buildings[b].folk == [c] && s.buildings[b].built < 0.1);
        let days = (0..16).find(|_| {
            run(&mut s, 240);
            s.buildings[b].built >= 1.0
        });
        println!("finished after {days:?} days");
        assert!(days.is_some() && told(&s, "The monument to"));
        // It is nobody's home, and it is kept in a save.
        assert!(s.live.iter().all(|&p| s.p(p).home as usize != b));
        assert!(decode(&encode(&s).unwrap()).unwrap().buildings[b].folk == [c]);
        // Only those who fall in battle are honoured so.
        let c = s.hosts[0].captain;
        s.skills.insert(c, vec![0.9]);
        s.die(c, "in their sleep");
        assert!(count(&s) == 1);
    }

    #[test]
    fn experience_makes_captains_better() {
        // The same march, and the same village to win, with and without it.
        let time = |known: Vec<f32>| {
            let mut s = Sim::new(7, Rivals::None);
            let (h, c) = (s.hosts[0].id, s.hosts[0].captain);
            s.skills.insert(c, known);
            s.host_mut(h).unwrap().food = 500.0;
            let home = s.p(c).village as usize;
            let v = s.villages[home].near[0];
            s.order(h, Order::Village(v, Deed::WinOver));
            let mut there = 0;
            for t in 0..2400 {
                run(&mut s, 1);
                if there == 0 && s.host(h).unwrap().path.is_empty() {
                    there = t;
                }
                if s.villages[v as usize].realm == PLAYER {
                    return (there, t - there, s.knack(c, Knack::Speech), s.knack(c, Knack::March));
                }
            }
            panic!("never won");
        };
        let (new, old) = (time(vec![]), time(vec![0.9, 0.9, 0.9, 0.9]));
        println!("march and winning over: {new:?} without experience, {old:?} with");
        assert!(new.2 > 0.05 && new.3 > 0.0);
        assert!(old.0 * 10 < new.0 * 9 && old.1 * 10 < new.1 * 9);
    }

    #[test]
    fn walls_rise_faster_under_a_captain() {
        let days = |stay: bool, works: f32| {
            // Over a few lands, since it also matters what else people have to do.
            let each: Vec<(f32, f32)> = [7, 11, 23].into_par_iter().map(|seed| {
            let mut s = Sim::new(seed, Rivals::None);
            let v = s.villages.iter().position(|v| v.realm == PLAYER).unwrap();
            let (h, c) = (s.hosts[0].id, s.hosts[0].captain);
            s.skills.insert(c, vec![0.0, 0.0, 0.0, works]);
            s.host_mut(h).unwrap().food = 500.0;
            if !stay {
                // In the next village, so that the same people are at home.
                let away = s.villages[s.villages[v].near[0] as usize].c;
                s.host_mut(h).unwrap().pos = away;
                for p in s.host(h).unwrap().members.clone().into_iter().chain([c]) {
                    s.pm(p).pos = away;
                }
            }
            s.set_guard(v, true);
            let faster = s.oversight(v);
            assert!((faster - if stay { 1.25 + 0.75 * works } else { 1.0 }).abs() < 0.01, "{faster}");
            run(&mut s, 3 * 240);
            println!("captain {stay}, skill {works}: {:.0} % after three days, learned {:.2}", s.town(v).walls() * 100.0, s.knack(c, Knack::Works));
            (s.town(v).wall.as_ref().unwrap().share(), s.knack(c, Knack::Works))
            }).collect();
            each.into_iter().fold((0.0, 0.0), |a, b| (a.0 + b.0 / 3.0, a.1 + b.1 / 3.0))
        };
        let (none, new, old) = (days(false, 0.0), days(true, 0.0), days(true, 0.9));
        // A beginner's help is easily lost among everything else that goes on in three days.
        assert!(old.0 > none.0 * 1.1 && old.0 > new.0 && new.1 > 0.1);
    }

    #[test]
    fn saves_from_before_captains_learned_still_open() {
        let mut a = Sim::new(11, Rivals::Contested);
        run(&mut a, 20);
        a.skills.clear();
        a.market = Market::default();
        let mut old = encode(&a).unwrap();
        old.truncate(old.len() - 1 - SAGA);
        old[..8].copy_from_slice(BEFORE_SKILLS);
        let b = decode(&old).unwrap();
        assert!(b.live == a.live && b.craft.towns.len() == a.craft.towns.len() && b.skills.is_empty());
        // And what they know now is kept.
        a.skills.insert(5, vec![0.5, 0.25]);
        assert_eq!(decode(&encode(&a).unwrap()).unwrap().skills, a.skills);
    }

    #[test]
    fn miners_dig_and_traders_spread_the_iron() {
        let mut s = Sim::new(7, Rivals::None);
        for t in &mut s.craft.towns {
            t.iron = 0.0;
        }
        for _ in 0..6 {
            run(&mut s, 240);
        }
        let of = |mine: bool| s.craft.towns.iter().filter(|t| t.mine.is_some() == mine).map(|t| t.iron).collect::<Vec<_>>();
        println!("iron with a mine {:.0?}, without {:.0?}", of(true), of(false));
        assert!(of(true).iter().all(|&i| i > 1.0));
        assert!(of(false).iter().any(|&i| i > 1.0));
    }

    #[test]
    fn a_fierce_captain_attacks_and_a_much_weaker_host_flees_a_firm_one() {
        let (mut s, a, _) = meeting(Rivals::Neighbourly, Posture::Fierce, 12, 11);
        run(&mut s, 6);
        assert!(told(&s, "lost patience") && s.host(a).unwrap().fighting);
        let (mut s, _, _) = meeting(Rivals::Neighbourly, Posture::Firm, 20, 9);
        run(&mut s, 7);
        assert!(told(&s, "backed down") && !told(&s, "lost patience"));
    }

    #[test]
    fn rivals_attack_only_in_contested_lands_and_only_when_stronger() {
        for (land, ours, theirs, fight) in [(Rivals::Contested, 8, 16, true), (Rivals::Contested, 12, 14, false), (Rivals::Neighbourly, 8, 16, false)] {
            let (mut s, _, _) = meeting(land, Posture::Gentle, ours, theirs);
            run(&mut s, 60);
            assert_eq!(told(&s, "lost patience"), fight, "{land:?} {ours} {theirs}");
        }
    }

    #[test]
    fn a_land_is_not_divided_in_a_hurry() {
        // Lands differ, so it is the sum of a few that counts.
        let l: Vec<(usize, usize)> = [11, 7, 3, 2].into_par_iter().map(|seed| {
            let mut s = Sim::new(seed, Rivals::Contested);
            let free = s.holdings(0);
            run(&mut s, 8 * 240);
            println!("land {seed}: free {free}, a year later {}", s.holdings(0));
            (free, s.holdings(0))
        }).collect();
        let (free, left) = l.iter().fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
        assert!(left < free && left * 3 >= free, "{left} of {free}");
    }

    #[test]
    fn a_sullen_village_rises_unless_a_captain_stays() {
        let start = |hearts: f32| {
            let mut s = Sim::new(7, Rivals::None);
            let home = s.villages.iter().position(|v| v.realm == PLAYER).unwrap();
            let v = s.villages[home].near[0] as usize;
            s.villages[v].realm = PLAYER;
            s.villages[v].hearts = [30.0, hearts, 0.0, 0.0, 0.0];
            (s, home, v)
        };
        // Left alone with a grudge. The chance is there every day, so ask many times over.
        let rose = |hearts: f32, stay: bool| {
            let (mut s, _, v) = start(hearts);
            if stay {
                let c = s.villages[v].c;
                s.hosts[0].pos = c;
                s.hosts[0].path.clear();
            }
            (0..60).any(|_| {
                s.villages[v].hearts[1] = hearts;
                s.loyalty_day(v);
                s.villages[v].realm == 0
            })
        };
        assert!(rose(18.0, false) && !rose(18.0, true) && !rose(45.0, false));
        // A captain who stays brings them round, and the last village never leaves.
        let (mut s, home, v) = start(18.0);
        s.hosts[0].pos = s.villages[v].c;
        s.hosts[0].path.clear();
        let days = (1..60).find(|_| {
            s.loyalty_day(v);
            s.loyal(v)
        });
        assert!(days.is_some_and(|d| d > 4));
        s.villages[v].realm = 0;
        s.villages[home].hearts[1] = 5.0;
        s.hosts[0].pos = s.villages[v].c;
        (0..60).for_each(|_| s.loyalty_day(home));
        assert!(s.villages[home].realm == PLAYER);
        // No followers and no new captains from people who are not loyal yet.
        let h = s.hosts[0].id;
        s.villages[home].hearts[1] = 40.0;
        let (c, had) = (s.villages[home].c, s.hosts[0].size());
        s.hosts[0].pos = c;
        s.order(h, Order::Village(home as u16, Deed::Muster));
        run(&mut s, 3);
        assert!(s.host(h).unwrap().size() <= had);
        assert!(s.host(h).unwrap().note.contains("would follow you yet"), "{}", s.host(h).unwrap().note);
    }

    #[test]
    fn every_kind_of_island_can_be_lived_in() {
        use crate::isle::Shape;
        for shape in Shape::ALL {
            // Two lands of every kind: enough villages, and a way between all of them.
            for seed in (100..).filter(|&k| Shape::of(k) == shape).take(2) {
                let s = Sim::new(seed, Rivals::Contested);
                let n = s.villages.len();
                println!("{shape:?} {seed}: {n} villages");
                assert!(n >= 10 && n <= shape.villages().1, "{shape:?} {seed} has {n}");
                assert!(s.villages.iter().all(|v| s.world.connected(s.villages[0].c, v.c) && !v.near.is_empty()), "{shape:?} {seed}");
                assert!((1..5).all(|r| s.holdings(r) == 1));
                // Nothing but sea at the rim.
                assert!((0..1024).step_by(8).all(|k| [vec2(k as f32, 3.0), vec2(k as f32, 1020.0), vec2(3.0, k as f32), vec2(1020.0, k as f32)].into_iter().all(|p| s.world.h(p) < 0.0)));
            }
        }
    }

    /// A host of the Red Thane far from anybody of ours, and a village of theirs.
    fn stranger(s: &Sim) -> (u32, usize) {
        let h = s.hosts.iter().find(|h| h.realm == 2).unwrap();
        (h.id, s.villages.iter().position(|v| v.realm == 2).unwrap())
    }

    #[test]
    fn hosts_are_only_seen_where_we_have_people() {
        let mut s = Sim::new(7, Rivals::Contested);
        let (h, _) = stranger(&s);
        let (home, ours) = (s.villages.iter().find(|v| v.realm == PLAYER).unwrap().c, s.hosts.iter().find(|h| h.realm == PLAYER).unwrap().id);
        let cap = s.host(h).unwrap().captain;
        assert!(s.unseen().contains(&h) && !s.unseen().contains(&ours) && s.out_of_sight(cap));
        assert!(s.doing(cap).contains("Nobody here knows"));
        // In our own land they are seen, but not where they are going.
        s.host_mut(h).unwrap().pos = home + vec2(40.0, 0.0);
        s.host_mut(h).unwrap().path = vec![home, home + vec2(30.0, 0.0)];
        run(&mut s, 1);
        assert!(!s.unseen().contains(&h) && s.watch.seen.iter().any(|g| g.host == h) && s.doing(cap).contains("who knows where"));
        // A host of ours sees them as well, anywhere.
        let far = (0..s.villages.len()).max_by(|&a, &b| (s.villages[a].c - home).length().total_cmp(&(s.villages[b].c - home).length())).unwrap();
        let far = s.villages[far].c;
        s.host_mut(h).unwrap().path.clear();
        s.host_mut(h).unwrap().pos = far;
        assert!(s.unseen().contains(&h));
        let was = s.host(ours).unwrap().pos;
        s.host_mut(ours).unwrap().pos = far + vec2(50.0, 0.0);
        assert!(!s.unseen().contains(&h));
        s.host_mut(ours).unwrap().pos = was;
        // It is remembered where they were last, though that is in our own land.
        run(&mut s, 10);
        let last = |s: &Sim| s.watch.seen.iter().find(|g| g.host == h).map(|g| g.pos);
        let p = last(&s).unwrap();
        assert!(s.unseen().contains(&h) && s.in_sight(p));
        // Until somebody goes there to look, or a day has gone by.
        let mut t = decode(&encode(&s).unwrap()).unwrap();
        t.host_mut(ours).unwrap().pos = p + vec2(5.0, 0.0);
        run(&mut t, 2);
        assert!(last(&t).is_none());
        s.host_mut(ours).unwrap().pos = p + vec2(60.0, 0.0);
        s.host_mut(ours).unwrap().path.clear();
        s.watch.seen.iter_mut().for_each(|g| g.day -= 1.1);
        run(&mut s, 2);
        assert!(last(&s).is_none());
        // Fights among others are not heard of.
        let n = s.events.len();
        s.tell(What::Clash, far, None, 2, "Far away.".into());
        assert_eq!(s.events.len(), n);
        // No fog in peace, nor where the others are only neighbours.
        s.make_peace();
        assert!(s.unseen().is_empty() && Sim::new(7, Rivals::Neighbourly).unseen().is_empty());
    }

    #[test]
    fn a_chase_ends_where_they_were_last_seen() {
        let mut s = Sim::new(7, Rivals::Contested);
        let (h, _) = stranger(&s);
        let ours = s.hosts.iter().find(|h| h.realm == PLAYER).unwrap().id;
        s.order(ours, Order::Attack(h));
        run(&mut s, 2);
        assert!(!matches!(s.host(ours).unwrap().order, Order::Attack(_)) && s.host(ours).unwrap().note.contains("Lost sight"));
    }

    #[test]
    fn a_spy_walks_there_joins_a_host_and_comes_home() {
        let mut s = Sim::new(7, Rivals::Contested);
        let home = s.villages.iter().position(|v| v.realm == PLAYER).unwrap();
        let (h, v) = stranger(&s);
        s.villages[home].wares = 10.0;
        assert!(s.spymaster(v).is_err() && s.send_spy(v).is_none());
        s.villages[home].wares = 90.0;
        let id = s.send_spy(v).unwrap();
        assert!(s.villages[home].wares == 50.0 && s.spy(id).is_some() && s.doing(id).starts_with("On the road"));
        s.watch.spies[0].craft = 1.0; // hard to find out: this is about the walking
        let there = (0..480).find(|_| {
            run(&mut s, 1);
            s.watch.spies[0].there
        });
        println!("there after {there:?} seconds");
        assert!(there.is_some_and(|t| t > 30) && told(&s, "has reached"));
        // Whoever is in that village is now in plain view.
        let c = s.villages[v].c;
        s.host_mut(h).unwrap().pos = c + vec2(8.0, 0.0);
        s.host_mut(h).unwrap().path.clear();
        assert!(!s.unseen().contains(&h) && s.within_reach(id).contains(&h) && !s.overheard(h));
        assert!(decode(&encode(&s).unwrap()).unwrap().watch.spies.len() == 1);
        // Along with the host, wherever it goes.
        s.post_spy(id, Post::Host(h));
        run(&mut s, 20);
        assert!(s.overheard(h) && told(&s, "has slipped in"));
        let to = s.villages[s.villages[v].near[0] as usize].c;
        s.host_mut(h).unwrap().food = 500.0;
        s.order(h, Order::Go(to));
        let mut lost = 0;
        for _ in 0..50 {
            run(&mut s, 1);
            lost += s.unseen().contains(&h) as u32;
        }
        assert!(lost == 0 && s.spy(id).is_some(), "out of sight for {lost} s");
        // A follower of nobody, and never named captain.
        s.muster(s.hosts.iter().find(|h| h.realm == PLAYER).unwrap().id, home, 500);
        assert!(s.p(id).host.is_none());
        s.post_spy(id, Post::Home);
        assert!((0..960).any(|_| {
            run(&mut s, 1);
            s.spy(id).is_none()
        }));
        assert!(s.p(id).dead.is_none() && told(&s, "safely home") && s.watch.veterans[&id] > 0.9);
    }

    #[test]
    fn spies_are_found_out_sooner_or_later() {
        let mut s = Sim::new(7, Rivals::Contested);
        let home = s.villages.iter().position(|v| v.realm == PLAYER).unwrap();
        let (h, v) = stranger(&s);
        s.villages[home].wares = 100.0;
        let (a, b) = (s.send_spy(v).unwrap(), s.send_spy(v).unwrap());
        assert!(a != b && s.send_spy(v).is_none(), "only two at a time");
        // Nothing happens on the road.
        (0..50).for_each(|_| s.watch_day());
        assert!(s.watch.spies.len() == 2);
        let mut days = vec![];
        for post in [Post::Village(v as u16), Post::Host(h)] {
            let mut sum = 0;
            for _ in 0..200 {
                s.watch.spies = vec![watch::Spy { id: a, post, there: true, craft: 0.2 }];
                while s.watch.spies.len() == 1 && sum < 100_000 {
                    s.watch_day();
                    sum += 1;
                }
                s.pm(a).dead = None;
            }
            days.push(sum as f32 / 200.0);
        }
        println!("found out after {:.0} days in a village, {:.0} with a host", days[0], days[1]);
        assert!(days[0] > days[1] * 1.3 && days[1] > 10.0);
        // Peace brings them home.
        let mut s = Sim::new(7, Rivals::Contested);
        s.villages[home].wares = 100.0;
        s.send_spy(v).unwrap();
        s.make_peace();
        run(&mut s, 2);
        assert!(s.watch.spies.iter().all(|x| x.post == Post::Home));
    }

    #[test]
    fn the_retinue_sails_on() {
        let mut s = Sim::new(7, Rivals::Contested);
        let v = s.villages.iter().position(|v| v.realm == PLAYER).unwrap();
        for _ in 0..3 {
            let h = s.raise_captain(v, PLAYER).unwrap();
            s.muster(h, v, 3);
        }
        let caps: Vec<Pid> = s.hosts.iter().filter(|h| h.realm == PLAYER).map(|h| h.captain).collect();
        for (k, &c) in caps.iter().enumerate() {
            s.skills.insert(c, vec![0.1, 0.2 * k as f32, 0.3]);
        }
        run(&mut s, 60);
        // One grows old, one falls, and the others sail.
        let day = s.day;
        s.pm(caps[0]).born = day - 58.0 * YEAR;
        for &c in &caps[1..] {
            s.pm(c).born = day - 35.0 * YEAR;
        }
        while s.p(caps[1]).dead.is_none() {
            s.hurt(caps[1], 90.0, true);
        }
        // Wounded with nobody left to lead: home to recover, but not forgotten.
        let h = s.p(caps[3]).host.unwrap();
        for m in s.host(h).unwrap().members.clone() {
            s.leave_host(m);
        }
        while s.p(caps[3]).host.is_some() {
            s.rng = Rng::new(s.rng.below(1 << 30) as u64);
            let was = s.p(caps[3]).health;
            s.pm(caps[3]).health = was.max(30.0);
            s.hurt(caps[3], 10.0, false);
            assert!(s.p(caps[3]).dead.is_none());
        }
        assert!(s.saga.waiting == [caps[3]] && s.call_up(caps[3], v).is_none());
        assert!(s.saga.roll.len() == 1 && s.saga.roll[0].end == End::Fell && s.saga.roll[0].name == s.p(caps[1]).full());
        let (go, stay) = s.retinue();
        assert!(go.contains(&caps[2]) && go.contains(&caps[3]) && stay.contains(&caps[0]));
        let old = s.p(caps[2]).clone();
        let kin = s.household(caps[2]);
        let seed = s.course(0);
        println!("next land {seed}");
        assert!(crate::isle::Shape::of(seed) != crate::isle::Shape::of(7));
        let mut n = s.set_sail(seed, Rivals::Contested, Some(caps[2]));
        // The leader stands there with a host, and is the same person.
        let h = n.hosts.iter().find(|h| h.realm == PLAYER).unwrap();
        let (id, l) = (h.id, h.captain);
        let p = n.p(l);
        assert!(p.full() == old.full() && p.traits == old.traits && (p.age(n.day) - 35.0).abs() < 0.1 && p.captain && h.size() == 11);
        assert!(n.skills[&l] == s.skills[&caps[2]] && p.log.len() >= old.log.len());
        assert!(p.spouse.is_some() == old.spouse.is_some_and(|x| kin.contains(&x)));
        if let Some(m) = p.spouse {
            assert!(n.p(m).spouse == Some(l) && n.p(m).home == p.home);
        }
        assert_eq!(n.household(l).len(), kin.len());
        // The other waits, is left alone by those who look for followers, and comes when called.
        assert!(n.saga.waiting.len() == go.len() - 1 && n.captains(PLAYER) == 1);
        let w = n.saga.waiting[0];
        let v = n.villages.iter().position(|v| v.realm == PLAYER).unwrap();
        n.muster(id, v, 500);
        assert!(n.p(w).host.is_none());
        assert!(decode(&encode(&n).unwrap()).unwrap().saga.waiting == n.saga.waiting);
        let c = n.call_up(w, v).unwrap();
        assert!(n.host(c).unwrap().captain == w && !n.saga.waiting.contains(&w));
        assert!(n.saga.isles.len() == 1 && n.saga.roll.iter().any(|l| l.end == End::Settled && l.name == s.p(caps[0]).full()));
        // The lords have had a head start, but a third of the land is free.
        assert!((2..5).any(|r| n.holdings(r) > 1) && n.holdings(0) * 3 >= n.villages.len());
        assert!(n.hosts.iter().filter(|h| h.realm > PLAYER).all(|h| n.skills.contains_key(&h.captain)));
        // Everybody lives where it says.
        run(&mut n, 300);
        assert!(n.live.iter().all(|&i| n.buildings[n.p(i).home as usize].folk.contains(&i)));
    }

    #[test]
    fn villages_trade_and_nobody_is_cheated() {
        let mut s = Sim::new(7, Rivals::None);
        let n = s.villages.len();
        // Neighbours are not all known for the same thing.
        let mut kinds: Vec<Good> = s.market.stalls.iter().map(|m| m.craft).collect();
        kinds.sort_by_key(|&g| g as usize);
        kinds.dedup();
        assert!(kinds.len() >= 6 && kinds.iter().all(|g| g.special()));
        // Loading, dealing and unloading only move things about.
        let all = |s: &Sim| Good::ALL.map(|g| (0..n).map(|v| s.store(v, g)).sum::<f32>() + s.market.carts.values().flat_map(|l| &l.goods).filter(|l| l.0 == g).map(|l| l.1).sum::<f32>());
        let silver = |s: &Sim| s.market.stalls.iter().map(|m| m.silver).sum::<f32>();
        let (was, purse) = (all(&s), silver(&s));
        let mut trips = 0;
        for v in 0..n {
            for id in s.villages[v].folk.clone().into_iter().filter(|&p| s.p(p).job == Job::Trader).collect::<Vec<_>>() {
                if let Some(to) = s.set_out(id, v) {
                    s.trade(id, v, to);
                    s.unload(id);
                    trips += 1;
                }
            }
        }
        assert!(trips > n / 2 && s.market.carts.is_empty());
        assert!(all(&s).iter().zip(was).all(|(a, b)| (a - b).abs() < 0.1 + b * 0.001) && (silver(&s) - purse).abs() < 1.0);
        // Scarce is dear.
        let dear = s.worth(0, Good::Iron);
        s.craft.towns[0].iron += 60.0;
        assert!(s.worth(0, Good::Iron) < dear);
        // After a while most villages have things from elsewhere, and nobody goes hungry for it.
        run(&mut s, 6 * 240);
        let abroad = (0..n).filter(|&v| Good::ALL.into_iter().any(|g| g.special() && g != s.market.stalls[v].craft && s.store(v, g) >= 1.0)).count();
        println!("{abroad} of {n} have goods from elsewhere; silver {:.0?}", s.market.stalls.iter().map(|m| m.silver).collect::<Vec<_>>());
        assert!(abroad * 4 >= n * 3);
        assert!(s.villages.iter().all(|v| v.food > 0.0));
        // Even a village without a coin has sound prices.
        s.market.stalls[1].silver = -0.00001;
        assert!((0..n).all(|v| Good::ALL.into_iter().all(|g| s.worth(v, g).is_finite() && s.worth(v, g) > 0.0 && s.store(v, g) >= 0.0)));
        s.market.stalls[1].silver = 0.0;
        run(&mut s, 2 * 240);
        assert!(s.market.stalls.iter().all(|m| m.silver.is_finite() && m.silver >= 0.0));
        let b = decode(&encode(&s).unwrap()).unwrap();
        assert!(b.market.stalls.len() == n && b.market.carts.len() == s.market.carts.len());
    }

    #[test]
    fn villages_with_the_same_lord_rather_trade_with_each_other() {
        // The same land twice: once all free, once divided between two lords. How much stays within a half?
        let within = |lords: bool, seed: u32| {
            let mut s = Sim::new(seed, Rivals::None);
            s.hosts.clear();
            for p in &mut s.people {
                (p.host, p.captain) = (None, false);
            }
            let half = |v: usize| if v % 2 == 0 { 2u8 } else { 3 };
            let (mut own, mut other) = (0.0, 0.0);
            for _ in 0..6 {
                for v in 0..s.villages.len() {
                    s.villages[v].realm = if lords { half(v) } else { 0 };
                    s.villages[v].hearts = [70.0; REALMS];
                }
                run(&mut s, 240);
                s.hosts.clear();
            }
            for v in 0..s.villages.len() {
                for (o, k) in s.partners(v) {
                    if half(v) == half(o) { own += k } else { other += k }
                }
            }
            (own, other)
        };
        let sum = |lords: bool| {
            let l: Vec<(f32, f32)> = [7, 3, 11, 2].into_par_iter().map(|k| within(lords, k)).collect();
            let (a, b) = l.iter().fold((0.0, 0.0), |s, l| (s.0 + l.0, s.1 + l.1));
            a / (a + b)
        };
        let (free, led) = (sum(false), sum(true));
        println!("within the same half: {:.0} % when free, {:.0} % under lords", free * 100.0, led * 100.0);
        assert!(led > free + 0.08 && led < 0.9);
    }

    #[test]
    fn one_voyage_after_another() {
        let mut g = Game::new(Sim::new(7, Rivals::Neighbourly));
        for k in 1..=4 {
            let mine = g.sim.villages.iter().position(|v| v.realm == PLAYER).unwrap();
            let h = g.sim.raise_captain(mine, PLAYER).unwrap();
            g.active = Some(h);
            let lead = g.sim.p(g.sim.host(h).unwrap().captain).full();
            run(&mut g.sim, 250);
            let now = crate::isle::Shape::of(g.sim.world.seed);
            g.sim.won = true;
            g.plan_voyage();
            // Everybody who can sail is counted, and no more than there is room for.
            let (go, stay) = g.sim.retinue();
            assert!(!go.is_empty() && go.len() <= voyage::BERTHS && stay.iter().all(|c| !go.contains(c)));
            let leads = g.voyage.unwrap().lead.map(|l| g.sim.p(l).full()).unwrap();
            assert!(leads == lead || g.sim.saga.roll.iter().any(|l| l.name == lead) || !go.iter().any(|&c| g.sim.p(c).full() == lead));
            g.sail();
            let s = &g.sim;
            println!("voyage {k}: {:?}, {leads} leads {} captains, roll {}, lords hold {:?}", crate::isle::Shape::of(s.world.seed), go.len(), s.saga.roll.len(), (2..5).map(|r| s.holdings(r)).collect::<Vec<_>>());
            assert!(s.saga.isles.len() == k && crate::isle::Shape::of(s.world.seed) != now && !s.won && g.voyage.is_none() && !g.won_seen);
            assert!(s.p(s.hosts.iter().find(|h| h.realm == PLAYER).unwrap().captain).full() == leads);
            assert!(s.saga.waiting.len() == go.len() - 1 && s.holdings(PLAYER) == 1 && s.holdings(0) * 3 >= s.villages.len());
        }
    }

    #[test]
    fn peace_after_a_victory_holds() {
        let mut s = Sim::new(11, Rivals::Contested);
        run(&mut s, 240);
        let n = s.villages.len();
        for v in 0..n {
            if s.villages[v].realm == 0 || (s.villages[v].realm > PLAYER && s.holdings(PLAYER) * 3 < n * 2 && s.holdings(s.villages[v].realm) > 1) {
                s.villages[v].realm = PLAYER;
                s.villages[v].hearts = [0.0, 80.0, 0.0, 0.0, 0.0];
            }
        }
        assert!(!s.won);
        run(&mut s, 25);
        assert!(s.won && s.temper() == Rivals::Contested);
        s.make_peace();
        assert!(s.temper() == Rivals::Neighbourly && told(&s, "have made peace"));
        let mine: Vec<usize> = (0..n).filter(|&v| s.villages[v].realm == PLAYER).collect();
        run(&mut s, 5 * 240);
        assert!(mine.iter().all(|&v| s.villages[v].realm == PLAYER));
        assert!(s.lords.iter().all(|l| l.plans.is_empty()) && !told(&s, "means to march"));
    }

    #[test]
    fn dogs_find_their_way_over_bridges() {
        // The shepherd stands on one bank, a little way from the bridge, and the dog on the other.
        let tries: Vec<(bool, bool)> = [7, 11, 3].into_par_iter().flat_map_iter(|seed| {
            let mut s = Sim::new(seed, Rivals::None);
            let dog = s.wild.animals.iter().find(|a| a.sp == Sp::Dog).unwrap().id;
            let who = s.wild.get(dog).unwrap().owner.unwrap();
            let mut out = vec![];
            for b in s.world.bridges.clone() {
                let side = |k: f32| b.p + b.dir * k * (b.len * 0.5 + 5.0) + b.dir.perp() * 14.0;
                let (from, to) = (side(-1.0), side(1.0));
                let wet = (0..=20).any(|k| s.world.is_water(from.lerp(to, k as f32 / 20.0)));
                if !s.world.walkable(from) || !s.world.walkable(to) || !s.world.connected(from, to) || !wet {
                    continue;
                }
                let a = s.wild.animals.iter_mut().find(|a| a.id == dog).unwrap();
                (a.pos, a.prev, a.goal, a.act) = (from, from, from, Act::Follow);
                let (mut there, mut deck) = (false, false);
                for _ in 0..40 * 20 {
                    let p = s.pm(who);
                    (p.pos, p.prev, p.inside, p.afloat) = (to, to, false, false);
                    p.path.clear();
                    s.tick();
                    let a = s.wild.get(dog).unwrap();
                    deck |= (a.pos - b.p).length() < 2.5;
                    there |= (a.pos - to).length() < 5.0;
                }
                if !there {
                    let a = s.wild.get(dog).unwrap();
                    let way = s.world.path(&mut s.search, from, to, false).map(|p| p.windows(2).map(|w| (w[1] - w[0]).length()).sum::<f32>());
                    println!("land {seed}: {:?}, still {:.0} m off, moved {:.0} m, path of {way:?} m, bridge {:.0} m long", a.act, (a.pos - to).length(), (a.pos - from).length(), b.len);
                }
                out.push((there, deck));
            }
            out
        }).collect();
        let (n, there, deck) = (tries.len(), tries.iter().filter(|t| t.0).count(), tries.iter().filter(|t| t.1).count());
        println!("{there} of {n} came across, {deck} by the bridge");
        assert!(n >= 5 && there == n && deck * 2 > n);
    }

    #[test]
    fn village_names_can_be_clicked() {
        let mut g = Game::new(Sim::new(7, Rivals::None));
        g.names = vec![(vec2(100.0, 50.0), vec2(220.0, 80.0), 4)];
        assert!(g.pick(vec2(150.0, 60.0)) == Sel::Village(4) && g.name_at(vec2(150.0, 90.0)).is_none());
        // With the right button it asks what the captain should do there.
        g.active = Some(g.sim.hosts[0].id);
        g.right_click(vec2(150.0, 60.0));
        assert!(g.ask.is_some_and(|a| a.0 == 4));
    }

    #[test]
    fn lords_join_forces_and_spare_the_last_village() {
        // The player looks on in a land that is all divided, and keeps a village whatever happens.
        let mut s = Sim::new(7, Rivals::Contested);
        for v in (0..s.villages.len()).filter(|&v| s.villages[v].realm == 0).collect::<Vec<_>>() {
            // Each to the lord who lives nearest.
            let near = (0..s.villages.len()).filter(|&o| s.villages[o].realm > 1 && s.villages[o].hearts[0] <= 10.0).min_by(|&a, &b| (s.villages[a].c - s.villages[v].c).length().total_cmp(&(s.villages[b].c - s.villages[v].c).length())).unwrap();
            let r = s.villages[near].realm;
            s.villages[v].realm = r;
            s.villages[v].hearts = [12.0; REALMS];
            s.villages[v].hearts[r as usize] = 75.0;
        }
        let (mut together, mut started) = (0, 0);
        for _ in 0..12 * 240 {
            run(&mut s, 1);
            assert!(s.holdings(PLAYER) >= 1);
            for c in s.lords.iter().flat_map(|l| &l.plans) {
                started += 1;
                together = together.max(c.hosts.len());
                assert!(c.hosts.iter().all(|&h| s.host(h).is_none_or(|h| h.realm != PLAYER)));
            }
        }
        println!("up to {together} hosts together, land {:?}", (0..5).map(|r| s.holdings(r)).collect::<Vec<_>>());
        assert!(started > 0 && together >= 2);
        assert!((2..5).all(|r| s.holdings(r) >= 1));
        // Plans are not saved, but soon made again.
        let mut b = decode(&encode(&s).unwrap()).unwrap();
        assert!(b.lords.is_empty());
        run(&mut b, 120);
        assert!(b.lords.iter().any(|l| l.foe > 0));
    }

    #[test]
    fn a_lord_comes_to_the_aid_of_a_village() {
        let mut s = Sim::new(7, Rivals::Contested);
        let v = s.villages.iter().position(|v| v.realm == 2).unwrap();
        let (c, a) = (s.villages[v].c, s.hosts.iter().find(|h| h.realm == PLAYER).unwrap().id);
        let theirs = s.hosts.iter().find(|h| h.realm == 2).unwrap().id;
        // The Red Thane's captain is out in the fields when ours walks in.
        s.order(theirs, Order::Go(c + vec2(0.0, 60.0)));
        run(&mut s, 40);
        s.host_mut(a).unwrap().pos = c + vec2(5.0, 0.0);
        s.host_mut(a).unwrap().posture = Posture::Gentle;
        for p in s.host(a).unwrap().members.clone() {
            s.pm(p).pos = c + vec2(6.0, 0.0);
        }
        s.order(a, Order::Village(v as u16, Deed::WinOver));
        let came = (0..60).any(|_| {
            run(&mut s, 1);
            s.lords[2].plans.iter().any(|p| p.aim == lords::Aim::Relieve(v) && p.hosts.contains(&theirs))
        });
        assert!(came);
        assert!((0..60).any(|_| {
            run(&mut s, 1);
            s.host(theirs).is_some_and(|h| (h.pos - c).length() < 30.0)
        }));
    }

    #[test]
    fn neighbourly_lords_make_no_war_plans() {
        let mut s = Sim::new(7, Rivals::Neighbourly);
        run(&mut s, 480);
        assert!(s.lords.is_empty() && !told(&s, "lost patience") && !told(&s, "Travellers"));
    }

    #[test]
    fn gates_open_to_a_firm_host_that_is_plainly_stronger() {
        let (mut s, v, h) = walled(Posture::Firm, 14);
        for p in s.host(h).unwrap().members.clone() {
            s.set_gear(p, Some(Make::Swords));
        }
        // Most of the village is away.
        for p in s.villages[v].folk.clone().into_iter().skip(12) {
            s.pm(p).born = s.day - 5.0 * YEAR;
        }
        assert!(s.might(s.host(h).unwrap()) > s.guard_might(v));
        assert!((0..900).any(|_| {
            run(&mut s, 1);
            s.host(h).is_some_and(|h| s.town(v).wall.as_ref().unwrap().encloses(h.pos))
        }));
        assert!(!told(&s, "turned away") && !told(&s, "beating on"));
    }

    #[test]
    fn a_lord_lays_siege_when_that_is_what_it_takes() {
        // Too few to overawe a walled village, but enough to take it once they are inside.
        // Lands differ, and one lord may think better of it, but most should go through with it.
        let sieges = [7, 11, 23, 42, 5, 13, 2, 3].into_par_iter().filter(|&seed| {
        let mut s = Sim::new(seed, Rivals::Contested);
        let v = s.villages.iter().position(|v| v.realm == PLAYER).unwrap();
        let other = s.villages.iter().position(|v| v.realm == 0).unwrap();
        s.villages[other].realm = PLAYER; // so that this is not the last one
        s.set_guard(v, true);
        s.finish_wall(v);
        let ours = s.hosts.iter().find(|h| h.realm == PLAYER).unwrap().id;
        s.host_mut(ours).unwrap().pos = s.villages[other].c;
        let h = s.hosts.iter().find(|h| h.realm == 2).map(|h| h.id).unwrap();
        s.host_mut(h).unwrap().food = 900.0;
        // They set out from the next village.
        let from = s.villages[s.villages[v].near[0] as usize].c + vec2(5.0, 0.0);
        s.host_mut(h).unwrap().pos = from;
        for p in s.host(h).unwrap().members.clone() {
            s.pm(p).pos = from;
        }
        s.tick();
        let rally = s.p(s.host(h).unwrap().captain).village as usize;
        s.lords[2].plans = vec![lords::Campaign { aim: lords::Aim::Win(v), hosts: vec![h], rally, stage: lords::Stage::March, time: 0.0, quiet: 0.0 }];
        let far = (from - s.villages[v].c).length();
        let on = until(&mut s, 200, "beating on");
        println!("land {seed}: {on}, {far:.0} m, strength {:.0} against {:.0}, plans {:?}, {}", s.strength(&[h]), s.guard_might(v), s.lords[2].plans.len(), s.host(h).map_or(String::new(), |h| h.describe(&s)));
        on
        }).count();
        assert!(sieges >= 3, "{sieges} of 8");
    }

    #[test]
    fn a_lord_without_villages_gives_up() {
        let mut s = Sim::new(7, Rivals::Neighbourly);
        for _ in 0..100 {
            s.tick();
        }
        let realm = s.hosts.iter().find(|h| h.realm != PLAYER).unwrap().realm;
        for v in s.villages.iter_mut().filter(|v| v.realm == realm) {
            v.realm = PLAYER;
        }
        // One on the march may still finish what it set out to do.
        for h in s.hosts.iter_mut().filter(|h| h.realm == realm) {
            (h.path, h.order) = (vec![], Order::Hold);
        }
        for _ in 0..60 {
            s.tick();
        }
        assert!(s.hosts.iter().all(|h| h.realm != realm));
        assert!(s.hosts.iter().any(|h| h.realm == PLAYER));
        assert!(s.events.iter().any(|e| e.text.contains("has no village left")));
    }

    #[test]
    fn a_captain_can_win_a_village_gently() {
        let mut s = Sim::new(7, Rivals::None);
        let home = s.villages.iter().position(|v| v.realm == PLAYER).unwrap();
        let to = s.villages[home].near[0];
        let h = s.hosts[0].id;
        s.order(h, Order::Village(to, Deed::WinOver));
        let mut t = 0;
        while s.villages[to as usize].realm != PLAYER && t < 20 * 240 * 4 {
            s.tick();
            t += 1;
        }
        assert_eq!(s.villages[to as usize].realm, PLAYER, "not won after four days");
        // It takes days, not minutes, and they still need time before anybody follows the captain.
        assert!(t > 20 * 240 * 3 / 2 && !s.loyal(to as usize));
        println!("won after {:.0} seconds", t as f32 * DT);
    }

    #[test]
    fn a_fierce_attack_resolves() {
        let mut s = Sim::new(7, Rivals::None);
        let home = s.villages.iter().position(|v| v.realm == PLAYER).unwrap();
        let to = s.villages[home].near[0];
        let h = s.hosts[0].id;
        s.muster(h, home, 25);
        s.host_mut(h).unwrap().posture = Posture::Fierce;
        s.order(h, Order::Village(to, Deed::WinOver));
        for _ in 0..20 * 60 * 6 {
            s.tick();
        }
        assert!(s.hosts.iter().all(|h| !h.fighting && h.militia.is_none()), "still fighting");
        assert!(s.events.iter().any(|e| e.what == What::Clash));
        for e in s.events.iter().filter(|e| matches!(e.what, What::Clash | What::Rule | What::Death)) {
            println!("{}", e.text);
        }
    }
}
