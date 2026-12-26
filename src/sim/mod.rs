//! The living part of the game. Everyone here is a persistent individual.
pub mod captain;
pub mod craft;
pub mod hosts;
pub mod life;
pub mod lords;
pub mod loyal;
pub mod market;
pub mod names;
pub mod people;
pub mod setup;
pub mod voyage;
pub mod watch;
pub mod wild;

use crate::util::*;
use crate::world::*;
use glam::{Vec2, vec2};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

pub const DAY: f32 = 240.0; // seconds of simulation per day
pub const YEAR: f32 = 8.0; // days per year
pub const DT: f32 = 0.05;
pub const REALMS: usize = 5;
pub const PLAYER: u8 = 1;
pub const REALM_NAMES: [&str; REALMS] = ["Free folk", "Your realm", "The Red Thane", "The Amber Lady", "The Violet Earl"];
pub const REALM_RGB: [[u8; 3]; REALMS] = [[196, 186, 164], [58, 118, 196], [186, 52, 44], [222, 160, 42], [134, 74, 168]];

pub type Pid = u32;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Season { Spring, Summer, Autumn, Winter }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Job { Child, Farmer, Woodcutter, Fisher, Shepherd, Hunter, Smith, Miller, Builder, Trader, Keeper, Healer, Elder, Miner }

impl Job {
    pub fn title(self) -> &'static str {
        match self {
            Job::Child => "child",
            Job::Farmer => "farmer",
            Job::Woodcutter => "woodcutter",
            Job::Fisher => "fisher",
            Job::Shepherd => "shepherd",
            Job::Hunter => "hunter",
            Job::Smith => "smith",
            Job::Miller => "miller",
            Job::Builder => "builder",
            Job::Trader => "trader",
            Job::Keeper => "keeper of the hall",
            Job::Healer => "healer",
            Job::Elder => "elder",
            Job::Miner => "miner",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Trait { Cheerful, Gloomy, Diligent, Idle, Brave, Timid, Kind, Gruff, Curious, Dreamy, Talkative, Quiet }

impl Trait {
    pub const ALL: [Trait; 12] = [Trait::Cheerful, Trait::Gloomy, Trait::Diligent, Trait::Idle, Trait::Brave, Trait::Timid, Trait::Kind, Trait::Gruff, Trait::Curious, Trait::Dreamy, Trait::Talkative, Trait::Quiet];
    pub fn word(self) -> &'static str {
        ["cheerful", "gloomy", "diligent", "idle", "brave", "timid", "kind", "gruff", "curious", "dreamy", "talkative", "quiet"][self as usize]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Kind {
    Idle, Sleep, Eat, Rest, Sow, Tend, Harvest, Haul, Chop, Fish, Boat, Herd, Hunt, Smith, Mill, Build, Mend,
    Trade, TradeHome, Keep, Herbs, Talk, Stroll, Sit, Play, Tale, Visit, Feast, Mourn, March, Fight, Limp, Move,
    Fetch, Watch, Feed, Angle, Dig, Quarry, Raise, Guard, Spy, // new kinds go last, so that older saves still load
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Item { None, Sheaf, Log, FishBasket, Sack, Game, Herbs, Cart, SmallGame, Boar, Pelt, Ore, Stone }

#[derive(Clone, Serialize, Deserialize)]
pub struct Task {
    pub kind: Kind,
    pub doing: bool,
    pub t: f32,
    pub r: u32,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Person {
    pub id: Pid,
    pub name: String,
    pub sur: String,
    pub female: bool,
    pub born: f32,
    pub dead: Option<f32>,
    pub village: u16,
    pub home: u32,
    pub job: Job,
    pub skill: f32,
    pub traits: [Trait; 2],
    pub health: f32,
    pub mood: f32,
    pub spouse: Option<Pid>,
    pub parents: Option<[Pid; 2]>,
    pub children: Vec<Pid>,
    pub bonds: Vec<(Pid, f32)>,
    pub log: Vec<(f32, String)>,
    pub skin: u8,
    pub hair: u8,
    pub cloth: u8,
    pub pos: Vec2,
    pub prev: Vec2,
    pub yaw: f32,
    pub path: Vec<Vec2>,
    pub task: Task,
    pub inside: bool,
    pub afloat: bool,
    pub carry: Item,
    pub ate: u32,
    pub host: Option<u32>,
    pub captain: bool,
    pub stuck: f32,
}

impl Person {
    pub fn full(&self) -> String {
        format!("{} {}", self.name, self.sur)
    }
    pub fn age(&self, day: f32) -> f32 {
        (self.dead.unwrap_or(day) - self.born) / YEAR
    }
    pub fn is(&self, t: Trait) -> bool {
        self.traits.contains(&t)
    }
    pub fn remember(&mut self, day: f32, s: impl Into<String>) {
        self.log.push((day, s.into()));
        if self.log.len() > 40 {
            self.log.remove(8);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum BKind { Cottage, Longhouse, Tall, Hall, Smithy, Barn, Mill, Well, Jetty, Stall, Mine, Monument }

impl BKind {
    pub fn half(self) -> Vec2 {
        match self {
            BKind::Cottage => vec2(2.4, 1.9),
            BKind::Longhouse => vec2(3.4, 2.0),
            BKind::Tall => vec2(2.3, 2.2),
            BKind::Hall => vec2(3.4, 5.4),
            BKind::Smithy => vec2(2.6, 2.2),
            BKind::Barn => vec2(3.0, 3.8),
            BKind::Mill => vec2(2.3, 2.3),
            BKind::Well => vec2(0.9, 0.9),
            BKind::Jetty => vec2(1.0, 4.5),
            BKind::Stall => vec2(1.4, 0.9),
            BKind::Mine => vec2(2.2, 2.2),
            BKind::Monument => vec2(1.2, 1.2),
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            BKind::Cottage => "Cottage",
            BKind::Longhouse => "Longhouse",
            BKind::Tall => "Tall house",
            BKind::Hall => "Village hall",
            BKind::Smithy => "Smithy",
            BKind::Barn => "Barn",
            BKind::Mill => "Windmill",
            BKind::Well => "Well",
            BKind::Jetty => "Jetty",
            BKind::Stall => "Market stall",
            BKind::Mine => "Iron mine",
            BKind::Monument => "Monument",
        }
    }
    pub fn is_home(self) -> bool {
        matches!(self, BKind::Cottage | BKind::Longhouse | BKind::Tall)
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Building {
    pub kind: BKind,
    pub village: u16,
    pub p: Vec2,
    pub dir: Vec2, // way the door faces
    pub built: f32,
    pub folk: Vec<Pid>, // who lives here, or whom a monument is for
    pub hue: u8,
}
impl Building {
    pub fn door(&self) -> Vec2 {
        self.p + self.dir * (self.kind.half().y + 1.3)
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Field {
    pub village: u16,
    pub p: Vec2,
    pub dir: Vec2,
    pub half: Vec2,
    pub sown: f32,
    pub tended: f32,
    pub crop: f32,
    pub kind: u8,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum FeastKind { SpringFair, Midsummer, HarvestHome, Yule, Wedding(Pid, Pid) }

#[derive(Clone, Serialize, Deserialize)]
pub struct Village {
    pub name: String,
    pub c: Vec2,
    pub realm: u8,
    pub hearts: [f32; REALMS],
    pub food: f32,
    pub wood: f32,
    pub wares: f32,
    pub buildings: Vec<u32>,
    pub fields: Vec<u32>,
    pub pasture: Vec2,
    pub yard: Vec2,
    pub graves: Vec<(Vec2, Pid)>,
    pub jetty: Option<(Vec2, Vec2)>,
    pub folk: Vec<Pid>,
    pub feast: Option<(u32, FeastKind)>,
    pub near: Vec<u16>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Beast {
    pub pos: Vec2,
    pub prev: Vec2,
    pub yaw: f32,
    pub goal: Vec2,
    pub t: f32,
    pub owner: Pid, // shepherd
    pub shade: u8,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum What { Birth, Death, Love, Rule, Clash, Feast, Work, Wild }

#[derive(Clone, Serialize, Deserialize)]
pub struct Event {
    pub day: f32,
    pub what: What,
    pub text: String,
    pub pos: Vec2,
    pub who: Option<Pid>,
    pub realm: u8,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Sky { Clear, Cloudy, Rain, Mist, Snow }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Rivals { None, Neighbourly, Contested }

pub use captain::Knack;
pub use craft::{Craft, Make, Missile, Part};
pub use hosts::{Deed, Host, Order, Posture};
pub use market::{Good, Market};
pub use voyage::{End, Saga};
pub use watch::{Post, Watch};
pub use wild::{Act, Animal, Sp, Wild};

#[derive(Serialize, Deserialize)]
pub struct Sim {
    pub world: World,
    pub rng: Rng,
    pub ticks: u64,
    pub day: f32,
    pub people: Vec<Person>,
    pub live: Vec<Pid>,
    pub villages: Vec<Village>,
    pub buildings: Vec<Building>,
    pub fields: Vec<Field>,
    pub sheep: Vec<Beast>,
    pub deer: Vec<Beast>, // only filled in saves from before there was wildlife
    pub hosts: Vec<Host>,
    pub events: VecDeque<Event>,
    pub sky: Sky,
    pub cloud: f32,
    pub wet: f32,
    pub snow: f32,
    pub rivals: Rivals,
    pub won: bool,
    pub dawn: u32,
    pub wild: Wild,   // the first saves ended before this
    pub craft: Craft, // later ones before this
    /// What captains have learned, by person and then by `Knack`. Saves from before 0.1.2 have none.
    pub skills: std::collections::BTreeMap<Pid, Vec<f32>>,
    /// What the player brings along. Saves from before 0.1.4 have none.
    pub saga: Saga,
    /// Trade came right after it: anything new goes after this.
    pub market: Market,
    /// Spies, and where hosts were seen last. Saves from before the fog have none.
    pub watch: Watch,
    #[serde(skip)]
    pub lords: Vec<lords::Lord>,
    #[serde(skip)]
    pub search: Search,
    #[serde(skip)]
    pub crowd: Vec<Vec<Pid>>,
    /// Places where a tree just fell; the renderer sends birds up from them.
    #[serde(skip)]
    pub startled: Vec<Vec2>,
    #[serde(skip)]
    pub buildings_dirty: bool,
}

const CG: usize = 64;
const CGC: f32 = SIZE / CG as f32;

impl Sim {
    pub fn hour(&self) -> f32 {
        self.day.fract() * 24.0
    }
    pub fn doy(&self) -> u32 {
        (self.day as u32) % YEAR as u32
    }
    pub fn season(&self) -> Season {
        [Season::Spring, Season::Summer, Season::Autumn, Season::Winter][(self.doy() / 2) as usize]
    }
    pub fn date(&self, day: f32) -> String {
        let d = day.max(0.0);
        let s = ["Spring", "Summer", "Autumn", "Winter"][((d as u32 % 8) / 2) as usize];
        if day < 0.0 {
            format!("{} years before", ((-day / YEAR).ceil()) as i32)
        } else {
            format!("{s}, year {}", (d / YEAR) as u32 + 1)
        }
    }
    pub fn p(&self, id: Pid) -> &Person {
        &self.people[id as usize]
    }
    pub fn pm(&mut self, id: Pid) -> &mut Person {
        &mut self.people[id as usize]
    }
    pub fn realm_of(&self, id: Pid) -> u8 {
        let p = self.p(id);
        match p.host.and_then(|h| self.host(h)) {
            Some(h) => h.realm,
            None => self.villages[p.village as usize].realm,
        }
    }
    pub fn tell(&mut self, what: What, pos: Vec2, who: Option<Pid>, realm: u8, text: String) {
        // Nobody hears of a fight among others that none of ours has seen.
        if what == What::Clash && realm != PLAYER && !self.in_sight(pos) {
            return;
        }
        self.events.push_back(Event { day: self.day, what, text, pos, who, realm });
        if self.events.len() > 400 {
            self.events.pop_front();
        }
    }
    pub fn near(&self, p: Vec2, r: f32, mut f: impl FnMut(Pid)) {
        if self.crowd.is_empty() {
            return;
        }
        let c = |v: f32| ((v / CGC).max(0.0) as usize).min(CG - 1);
        for z in c(p.y - r)..=c(p.y + r) {
            for x in c(p.x - r)..=c(p.x + r) {
                for &i in &self.crowd[z * CG + x] {
                    if (self.p(i).pos - p).length_squared() < r * r {
                        f(i);
                    }
                }
            }
        }
    }
    fn fill_crowd(&mut self) {
        self.crowd.resize(CG * CG, vec![]);
        self.crowd.iter_mut().for_each(|c| c.clear());
        let c = |v: f32| ((v / CGC).max(0.0) as usize).min(CG - 1);
        for &i in &self.live {
            let p = &self.people[i as usize];
            if !p.inside {
                self.crowd[c(p.pos.y) * CG + c(p.pos.x)].push(i);
            }
        }
    }

    pub fn tick(&mut self) {
        let before = self.day as u32;
        self.ticks += 1;
        self.day = (self.ticks as f64 * DT as f64 / DAY as f64) as f32;
        if self.ticks % 10 == 1 || self.crowd.is_empty() {
            self.fill_crowd();
        }
        self.weather();
        for k in 0..self.live.len() {
            let id = self.live[k];
            self.tick_person(id);
        }
        self.tick_beasts();
        self.tick_wild();
        self.tick_lords();
        self.tick_hosts();
        self.tick_craft();
        self.tick_watch();
        if self.day as u32 != before {
            self.new_day();
        }
        if self.dawn > 0 {
            self.dawn_step();
        }
    }

    fn weather(&mut self) {
        if self.ticks % (DAY / DT / 6.0) as u64 == 0 {
            let r = self.rng.f();
            let cold = self.season() == Season::Winter;
            self.sky = match self.season() {
                Season::Summer if r < 0.66 => Sky::Clear,
                _ if r < 0.42 => Sky::Clear,
                _ if r < 0.68 => Sky::Cloudy,
                _ if r < 0.78 => Sky::Mist,
                _ if cold => Sky::Snow,
                _ => Sky::Rain,
            };
        }
        let (c, w) = match self.sky {
            Sky::Clear => (0.18, 0.0),
            Sky::Cloudy => (0.6, 0.0),
            Sky::Mist => (0.5, 0.1),
            Sky::Rain | Sky::Snow => (0.9, 1.0),
        };
        let k = DT / 9.0;
        self.cloud += (c - self.cloud) * k;
        self.wet += (w - self.wet) * k;
        // Snow lies through winter, more after a snowfall, and melts in spring.
        let target = match self.season() {
            Season::Winter if self.sky == Sky::Snow => 1.0,
            Season::Winter => 0.72,
            _ => 0.0,
        };
        self.snow += (target - self.snow) * DT / 45.0;
    }

    fn tick_beasts(&mut self) {
        let hour = self.hour();
        for i in 0..self.sheep.len() {
            let s = &self.sheep[i];
            let o = &self.people[s.owner as usize];
            let v = &self.villages[o.village as usize];
            let herding = o.dead.is_none() && o.task.kind == Kind::Herd;
            let centre = if herding { o.pos } else { v.pasture };
            let spread = if hour < 6.0 || hour > 20.0 { 3.5 } else { 7.0 };
            let far = (s.pos - centre).length();
            let mut s = s.clone();
            s.prev = s.pos;
            s.t -= DT;
            if (self.ticks + i as u64) % 10 == 0 {
                let mut wolf = None;
                self.wild.near(s.pos, 10.0, |a, _| if a.sp == Sp::Wolf { wolf = Some(a.pos) });
                if let Some(w) = wolf {
                    s.goal = s.pos + (s.pos - w).normalize_or(Vec2::X) * 14.0;
                    s.t = 1.9;
                }
            }
            if s.t <= 0.0 || (far > spread + 6.0 && s.t > 2.0 && self.rng.chance(0.05)) {
                let a = self.rng.f() * 6.283;
                s.goal = centre + Vec2::from_angle(a) * self.rng.f().sqrt() * spread;
                s.t = self.rng.range(3.0, 14.0);
            }
            let bolting = (s.goal - s.pos).length() > 9.0 && s.t < 2.0;
            let sp = if bolting { 4.4 } else if far > spread + 5.0 { 2.3 } else { 0.7 };
            step_beast(&self.world, &mut s, sp);
            self.sheep[i] = s;
        }
    }
}

fn step_beast(w: &World, b: &mut Beast, speed: f32) {
    let d = b.goal - b.pos;
    if d.length() < 0.4 {
        return;
    }
    let dir = d.normalize();
    b.yaw = turn(b.yaw, dir.x.atan2(dir.y), DT * 5.0);
    let n = b.pos + vec2(b.yaw.sin(), b.yaw.cos()) * speed * DT;
    if w.walkable(n) {
        b.pos = n;
    } else {
        b.goal = b.pos - dir * 3.0;
        b.yaw += 0.4;
    }
}
