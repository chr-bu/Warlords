//! What the smithies make, the iron it takes, things that fly, and the walls round a village on its guard.
use super::*;

/// What a smithy can be put to work on. New ones go last, so that older saves still load.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Make { Ploughs, Bows, Swords }

pub struct MakeSpec {
    pub one: &'static str,
    pub many: &'static str,
    pub wood: f32,
    pub iron: f32,
    pub work: f32,  // turns at the anvil
    pub might: f32, // what one follower counts for with this in hand; 0 for things that are no weapon
    pub harm: f32,  // hand to hand
    pub shot: Option<Missile>,
}

impl Make {
    pub const ALL: [Make; 3] = [Make::Ploughs, Make::Bows, Make::Swords];
    pub fn spec(self) -> MakeSpec {
        match self {
            Make::Ploughs => MakeSpec { one: "plough", many: "ploughs", wood: 5.0, iron: 0.0, work: 4.0, might: 0.0, harm: 1.0, shot: None },
            Make::Bows => MakeSpec { one: "bow", many: "bows", wood: 2.0, iron: 0.0, work: 2.5, might: 1.35, harm: 0.8, shot: Some(Missile::Arrow) },
            Make::Swords => MakeSpec { one: "sword", many: "swords", wood: 1.0, iron: 2.0, work: 3.0, might: 1.5, harm: 1.45, shot: None },
        }
    }
    pub fn weapon(self) -> bool {
        self.spec().might > 0.0
    }
    /// The captain's temper decides what the smith makes.
    pub fn suited(p: Posture) -> Make {
        match p {
            Posture::Gentle => Make::Ploughs,
            Posture::Firm => Make::Bows,
            Posture::Fierce => Make::Swords,
        }
    }
}

/// Anything loosed or thrown at somebody. New ones go last here too.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Missile { Arrow, Stone }

pub struct MissileSpec {
    pub range: f32,
    pub speed: f32,
    pub arc: f32, // height of the curve as a share of the distance
    pub hit: f32,
    pub harm: (f32, f32),
}

impl Missile {
    pub fn spec(self) -> MissileSpec {
        match self {
            Missile::Arrow => MissileSpec { range: 30.0, speed: 26.0, arc: 0.12, hit: 0.5, harm: (5.0, 15.0) },
            Missile::Stone => MissileSpec { range: 14.0, speed: 13.0, arc: 0.2, hit: 0.45, harm: (4.0, 11.0) },
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Shot {
    pub kind: Missile,
    pub from: Vec2,
    pub to: Vec2,
    pub up: f32, // height above the ground it was loosed from
    pub t: f32,
    pub at: Pid,
    pub harm: f32, // nothing if it will miss
    pub fierce: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Part { Wall, Gate, Gap }

#[derive(Clone, Serialize, Deserialize)]
pub struct Seg {
    pub a: Vec2,
    pub b: Vec2,
    pub part: Part,
    pub built: f32,
}
impl Seg {
    pub fn mid(&self) -> Vec2 {
        (self.a + self.b) * 0.5
    }
    pub fn dir(&self) -> Vec2 {
        (self.b - self.a).normalize_or(Vec2::Y)
    }
    /// A place to stand beside it, on the village side.
    pub fn within(&self, d: f32) -> Vec2 {
        let t = self.dir();
        self.mid() - vec2(t.y, -t.x) * d
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Wall {
    pub segs: Vec<Seg>,
    pub gate: f32, // 1 whole, 0 broken down
}
impl Wall {
    pub fn share(&self) -> f32 {
        let l = self.segs.iter().filter(|s| s.part != Part::Gap);
        l.clone().map(|s| s.built).sum::<f32>() / l.count().max(1) as f32
    }
    pub fn whole(&self) -> bool {
        self.segs.iter().all(|s| s.part == Part::Gap || s.built >= 1.0)
    }
    pub fn encloses(&self, p: Vec2) -> bool {
        let mut odd = false;
        for s in &self.segs {
            if (s.a.y > p.y) != (s.b.y > p.y) && p.x < s.a.x + (p.y - s.a.y) / (s.b.y - s.a.y) * (s.b.x - s.a.x) {
                odd = !odd;
            }
        }
        odd
    }
    pub fn gates(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.segs.len()).filter(|&i| self.segs[i].part == Part::Gate)
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Town {
    pub iron: f32,
    pub stone: f32,
    pub order: Option<Make>,
    pub work: f32,
    pub stock: Vec<u16>, // by Make; may be shorter than there are kinds
    pub mine: Option<u32>,
    pub pit: Option<Vec2>,
    pub guard: bool,
    pub wall: Option<Wall>,
    pub siege: u64, // tick when somebody last beat on the gates
}
impl Town {
    pub fn has(&self, m: Make) -> u16 {
        self.stock.get(m as usize).copied().unwrap_or(0)
    }
    pub fn add(&mut self, m: Make, n: i32) {
        if self.stock.len() <= m as usize {
            self.stock.resize(m as usize + 1, 0);
        }
        let s = &mut self.stock[m as usize];
        *s = (*s as i32 + n).clamp(0, 40) as u16;
    }
    pub fn weapons(&self) -> u16 {
        Make::ALL.iter().filter(|m| m.weapon()).map(|&m| self.has(m)).sum()
    }
    /// How much of a hindrance the walls are, 0 to 1.
    pub fn walls(&self) -> f32 {
        self.wall.as_ref().map_or(0.0, |w| w.share() * (0.3 + 0.7 * w.gate))
    }
    pub fn shut(&self) -> bool {
        self.guard && self.wall.as_ref().is_some_and(|w| w.gate > 0.0 && w.whole())
    }
}

#[derive(Default, Serialize, Deserialize)]
pub struct Craft {
    pub towns: Vec<Town>,
    pub gear: Vec<Option<Make>>, // by person; may be shorter than there are people
    pub shots: Vec<Shot>,
    /// Something has been built since the ways round were last worked out. Until then somebody may be
    /// shut in a corner between two houses, looking in vain for a way home.
    #[serde(skip)]
    pub stale: bool,
}

const RACK: u16 = 12;

/// "1 sword", "3 bows and 2 swords"
pub(super) fn listed(gear: &[Make]) -> String {
    let n = |m: Make| gear.iter().filter(|&&g| g == m).count();
    let l: Vec<String> = Make::ALL.into_iter().filter(|&m| n(m) > 0).map(|m| format!("{} {}", n(m), if n(m) == 1 { m.spec().one } else { m.spec().many })).collect();
    l.join(" and ")
}

impl Sim {
    pub fn town(&self, v: usize) -> &Town {
        &self.craft.towns[v]
    }
    pub fn gear(&self, id: Pid) -> Option<Make> {
        self.craft.gear.get(id as usize).copied().flatten()
    }
    pub fn set_gear(&mut self, id: Pid, m: Option<Make>) {
        if self.craft.gear.len() <= id as usize {
            self.craft.gear.resize(id as usize + 1, None);
        }
        self.craft.gear[id as usize] = m;
    }
    /// A host's strength: its people, what they carry, and how well they are led.
    pub fn might(&self, h: &Host) -> f32 {
        let bare: f32 = h.members.iter().chain([&h.captain]).map(|&p| self.gear(p).map_or(1.0, |m| m.spec().might)).sum();
        bare * (1.0 + 0.2 * self.knack(h.captain, Knack::Battle))
    }
    /// How many of a host carry something, for the interface.
    pub fn armed(&self, h: &Host, m: Make) -> usize {
        h.members.iter().chain([&h.captain]).filter(|&&p| self.gear(p) == Some(m)).count()
    }

    // ----------------------------------------------------------------- iron
    /// Once for every land, new or loaded from before there were mines.
    pub fn open_mines(&mut self) {
        let n = self.villages.len();
        self.craft.towns = vec![Town::default(); n];
        let mut sites: Vec<(f32, usize, Vec2, Vec2)> = (0..n).filter_map(|v| self.mine_site(v).map(|(k, p, d)| (k, v, p, d))).collect();
        sites.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, v, p, d) in sites.into_iter().take((n / 3).max(2)) {
            let door = p + d * (BKind::Mine.half().y + 1.3);
            self.world.flatten(door, 3.6, 4.0, 0.95);
            let b = self.put(v, BKind::Mine, p, d, 1.0);
            self.world.refresh_nav(p, 11.0);
            self.world.fell(p, 5.5);
            self.world.fell(door, 3.5);
            self.craft.towns[v].mine = Some(b);
            self.craft.towns[v].iron = 10.0;
            // In a land with people in it already, a few of them take up the pick.
            let hands: Vec<Pid> = self.villages[v].folk.iter().copied().filter(|&p| self.p(p).job == Job::Farmer && self.p(p).host.is_none()).take(4).collect();
            for p in hands {
                self.set_job(p, Job::Miner);
            }
        }
    }

    /// A place to dig into a hillside: high, steep and not too far from home.
    fn mine_site(&self, v: usize) -> Option<(f32, Vec2, Vec2)> {
        let c = self.villages[v].c;
        let w = &self.world;
        let mut best: Option<(f32, Vec2, Vec2)> = None;
        for k in 0..64 * 26 {
            let p = c + Vec2::from_angle((k % 64) as f32 * 0.09817) * (34.0 + (k / 64) as f32 * 4.5);
            let g = vec2(w.h(p - vec2(3.0, 0.0)) - w.h(p + vec2(3.0, 0.0)), w.h(p - vec2(0.0, 3.0)) - w.h(p + vec2(0.0, 3.0)));
            let d = g.normalize_or_zero(); // downhill
            let rise = w.h(p - d * 6.0) - w.h(p + d * 2.0);
            if d == Vec2::ZERO || !(2.5..9.0).contains(&rise) {
                continue;
            }
            let score = w.h(p) * 0.08 + w.h(p - d * 25.0) * 0.08 + rise * 0.6 - (p - c).length() * 0.025;
            let door = p + d * 3.5;
            if best.is_none_or(|b| score > b.0) && w.clear(p, d, BKind::Mine.half() + 0.6, 7.0) && w.walkable(door) && w.occ_at(door) == 0 && w.connected(c, door) {
                best = Some((score, p, d));
            }
        }
        best
    }

    /// One turn at the anvil. Returns whether the smith had an order to work on.
    pub(super) fn forge(&mut self, id: Pid, v: usize, gain: f32) -> bool {
        let Some(m) = self.town(v).order else { return false };
        let s = m.spec();
        let most = if m.weapon() { RACK } else { self.villages[v].fields.len() as u16 };
        let t = &mut self.craft.towns[v];
        let vil = &mut self.villages[v];
        if t.has(m) >= most || vil.wood < s.wood || t.iron < s.iron {
            return false;
        }
        t.work += gain / s.work;
        if t.work < 1.0 {
            return true;
        }
        t.work = 0.0;
        vil.wood -= s.wood;
        t.iron -= s.iron;
        t.add(m, 1);
        let done = t.has(m) >= most;
        let (c, vn, realm, day) = (vil.c, vil.name.clone(), vil.realm, self.day);
        let line = format!("Made my first {}.", s.one);
        if !self.p(id).log.iter().any(|l| l.1 == line) {
            self.pm(id).remember(day, line);
        }
        if done {
            let wanted = realm == PLAYER && self.hosts.iter().any(|h| h.realm == PLAYER && h.militia.is_none() && [h.captain].iter().chain(&h.members).any(|&p| self.gear(p).is_none()));
            let text = if m.weapon() { format!("The rack at the smithy in {vn} is full of {}.{}", s.many, if wanted { " A host that rests there will take them up." } else { "" }) } else { format!("There is a new plough for every field in {vn}.") };
            self.tell(What::Work, c, Some(id), realm, text);
            if !m.weapon() {
                self.craft.towns[v].order = None;
            }
        }
        true
    }

    /// Why the smith is not making what was asked for.
    pub fn forge_wants(&self, v: usize) -> Option<&'static str> {
        let (t, s) = (self.town(v), self.town(v).order?.spec());
        if t.iron < s.iron { Some("iron") } else if self.villages[v].wood < s.wood { Some("timber") } else { None }
    }

    /// How much more a field gives when there are ploughs to turn it.
    pub fn harvest(&self, v: usize) -> f32 {
        1.0 + 0.35 * (self.town(v).has(Make::Ploughs) as f32 / self.villages[v].fields.len().max(1) as f32).min(1.0)
    }

    /// Iron goes where there is less of it. Returns how much changed hands.
    pub(super) fn trade_iron(&mut self, a: usize, b: usize) -> f32 {
        let n = ((self.town(a).iron - self.town(b).iron) * 0.3).clamp(-9.0, 9.0);
        if n.abs() < 1.0 {
            return 0.0;
        }
        self.craft.towns[a].iron -= n;
        self.craft.towns[b].iron += n;
        n.abs()
    }

    // ----------------------------------------------------------------- arms
    /// A host resting at home takes what is on the rack: the captain first, then the others.
    pub(super) fn arm(&mut self, host: u32, v: usize) {
        if self.town(v).weapons() == 0 {
            return self.tell_arms(host);
        }
        let h = self.host(host).unwrap();
        let Some(id) = [h.captain].into_iter().chain(h.members.iter().copied()).find(|&p| self.gear(p).is_none()) else { return self.tell_arms(host) };
        let captain = id == h.captain;
        let Some(m) = self.take_weapon(v, captain) else { return };
        self.set_gear(id, Some(m));
        self.host_mut(host).unwrap().handed.push((v, id, m));
        let (day, vn) = (self.day, self.villages[v].name.clone());
        self.pm(id).remember(day, format!("Was given a {} from the smithy in {vn}.", m.spec().one));
    }
    /// They are handed out one at a time, but told of together. The other lords keep theirs to themselves.
    pub(super) fn tell_arms(&mut self, host: u32) {
        let Some(h) = self.host_mut(host) else { return };
        let handed = std::mem::take(&mut h.handed);
        let Some(&(v, first, _)) = handed.first() else { return };
        let h = self.host(host).unwrap();
        if h.realm != PLAYER {
            return;
        }
        let (cap, pos, size) = (h.captain, h.pos, h.size());
        let armed = Make::ALL.iter().filter(|m| m.weapon()).map(|&m| self.armed(h, m)).sum::<usize>();
        let gear: Vec<Make> = handed.iter().map(|a| a.2).collect();
        let (n, vn, what) = (self.p(cap).full(), &self.villages[v].name, listed(&gear));
        let now = if armed == size { "Everyone is armed now".to_string() } else { format!("{armed} of {size} {} armed now", if armed == 1 { "is" } else { "are" }) };
        let text = match handed.len() {
            1 if first == cap => format!("{n} took {what} from the smithy in {vn}. {now}."),
            1 => format!("{} of {n}'s host took {what} from the smithy in {vn}. {now}.", self.p(first).full()),
            _ => format!("{n}'s host took {what} from the smithy in {vn}. {now}."),
        };
        self.tell(What::Work, pos, Some(cap), PLAYER, text);
    }
    pub(super) fn take_weapon(&mut self, v: usize, captain: bool) -> Option<Make> {
        let t = &self.craft.towns[v];
        let m = Make::ALL.into_iter().filter(|m| m.weapon() && t.has(*m) > 0).max_by_key(|&m| (captain && m == Make::Swords, t.has(m)))?;
        self.craft.towns[v].add(m, -1);
        Some(m)
    }
    /// Back on the rack at home.
    pub(super) fn hand_in(&mut self, id: Pid) {
        if let Some(m) = self.gear(id) {
            self.set_gear(id, None);
            let v = self.p(id).village as usize;
            self.craft.towns[v].add(m, 1);
        }
    }

    pub(super) fn loose(&mut self, by: Pid, up: f32, kind: Missile, at: Pid, fierce: bool) {
        let s = kind.spec();
        let (from, aim) = (self.p(by).pos, self.p(at).pos);
        let hit = self.rng.chance(s.hit * (0.7 + 0.6 * self.p(by).skill));
        let harm = if hit { self.rng.range(s.harm.0, s.harm.1) } else { 0.0 };
        let to = if hit { aim } else { aim + vec2(self.rng.range(-1.6, 1.6), self.rng.range(-1.6, 1.6)) };
        self.craft.shots.push(Shot { kind, from, to, up, t: 0.0, at, harm, fierce });
    }
    /// Bows are used before the lines meet.
    pub(super) fn volley(&mut self, by: u32, at: u32) {
        let (Some(h), Some(e)) = (self.host(by), self.host(at)) else { return };
        let marks = self.marks(e);
        let fierce = h.posture == Posture::Fierce || e.posture == Posture::Fierce;
        let us: Vec<(Pid, Missile)> = h.members.iter().chain([&h.captain]).filter_map(|&p| self.gear(p)?.spec().shot.map(|s| (p, s))).collect();
        for (p, m) in us {
            let t = *self.rng.pick(&marks);
            if self.rng.chance(0.35) && (self.p(t).pos - self.p(p).pos).length() < m.spec().range {
                self.loose(p, 1.3, m, t, fierce);
            }
        }
    }
    /// Somebody marching or fighting is struck. Below a quarter of their health they are out of it.
    pub fn hurt(&mut self, t: Pid, harm: f32, fierce: bool) {
        if self.p(t).host.is_none() || self.p(t).dead.is_some() {
            return;
        }
        self.pm(t).health -= harm;
        if self.p(t).health >= 25.0 {
            return;
        }
        if self.rng.chance(if fierce { 0.25 } else { 0.07 }) {
            self.set_gear(t, None);
            let fallen = Some(self.realm_of(t)).filter(|_| self.p(t).captain);
            self.die(t, "in a skirmish");
            if let Some(realm) = fallen {
                self.honour(t, realm);
            }
            return;
        }
        self.pm(t).health = 26.0;
        if self.p(t).captain && self.p(t).host.and_then(|h| self.host(h)).is_some_and(|h| h.members.len() > 1) {
            // Their people carry them to the back, and they lead on from there.
            let day = self.day;
            if self.p(t).log.last().is_none_or(|l| !l.1.starts_with("Was wounded") || day - l.0 > 0.5) {
                self.pm(t).remember(day, "Was wounded in a skirmish, and led on.");
            }
            return;
        }
        self.leave_host(t);
        let day = self.day;
        self.pm(t).remember(day, "Was wounded in a skirmish, and lived.");
        self.send_home(t, Kind::Limp, 1.0);
    }

    pub(super) fn tick_craft(&mut self) {
        let mut k = 0;
        while k < self.craft.shots.len() {
            let s = &mut self.craft.shots[k];
            s.t += DT;
            if s.t * s.kind.spec().speed < (s.to - s.from).length() {
                k += 1;
                continue;
            }
            let s = self.craft.shots.swap_remove(k);
            if s.harm > 0.0 {
                self.hurt(s.at, s.harm, s.fierce);
            }
        }
        if self.craft.stale && self.ticks % 200 == 0 {
            self.craft.stale = false;
            self.world.build_nav();
        }
    }

    // ----------------------------------------------------------------- walls
    pub fn set_guard(&mut self, v: usize, on: bool) {
        if self.town(v).guard == on {
            return;
        }
        self.craft.towns[v].guard = on;
        let (c, n, realm) = (self.villages[v].c, self.villages[v].name.clone(), self.villages[v].realm);
        if on && self.town(v).wall.is_none() {
            let w = self.lay_wall(v);
            self.craft.towns[v].wall = Some(w);
            self.craft.towns[v].pit = self.stone_site(v);
        }
        let whole = self.town(v).wall.as_ref().is_some_and(|w| w.whole());
        self.tell(What::Work, c, None, realm, match (on, whole) {
            (true, true) => format!("{n} has shut its gates and set a watch."),
            (true, false) => format!("{n} is on its guard, and has begun to raise walls."),
            _ => format!("{n} has opened its gates and gone back to its work."),
        });
    }

    fn stone_site(&self, v: usize) -> Option<Vec2> {
        let c = self.villages[v].c;
        let w = &self.world;
        let mut best: Option<(f32, Vec2)> = None;
        for k in 0..48 * 12 {
            let p = c + Vec2::from_angle((k % 48) as f32 * 0.1309) * (58.0 + (k / 48) as f32 * 4.0);
            let score = w.slope(p).min(0.8) * 60.0 - (p - c).length() * 0.5;
            if best.is_none_or(|b| score > b.0) && w.walkable(p) && w.occ_at(p) == 0 && w.connected(c, p) {
                best = Some((score, p));
            }
        }
        best.map(|b| b.1)
    }

    /// Mark out a ring that takes in the houses, keeps to dry ground and has a gate on every road.
    fn lay_wall(&mut self, v: usize) -> Wall {
        const N: usize = 72;
        let c = self.villages[v].c;
        let homes: Vec<(Vec2, Vec2, Vec2)> = self.villages[v].buildings.iter().map(|&b| &self.buildings[b as usize]).filter(|b| !matches!(b.kind, BKind::Jetty | BKind::Mine)).map(|b| (b.p, b.dir, b.kind.half())).collect();
        let dry = |p: Vec2| self.world.h(p) > 0.5 && !self.world.is_water(p) && !self.world.near_river(p);
        let ray = |i: usize| Vec2::from_angle(i as f32 / N as f32 * std::f32::consts::TAU);
        let mut r = [27.0f32; N];
        for (i, r) in r.iter_mut().enumerate() {
            for (p, _, half) in &homes {
                let (o, wide) = (*p - c, half.length() + 3.2);
                let (along, off) = (o.dot(ray(i)), o.dot(ray(i).perp()));
                if o.length() < 44.0 && along > 0.0 && off.abs() < wide {
                    *r = r.max(along + (wide * wide - off * off).sqrt());
                }
            }
        }
        for _ in 0..5 {
            let q = r;
            for i in 0..N {
                r[i] = q[i].max((q[(i + 1) % N] + q[(i + N - 1) % N]) * 0.5);
            }
        }
        let hits = |p: Vec2, room: f32| homes.iter().any(|(q, d, half)| (p - *q).dot(d.perp()).abs() < half.x + room && (p - *q).dot(*d).abs() < half.y + room);
        // Of all rings that bend gently, take the one that stays nearest to that without meeting water or a house.
        const R: usize = 32;
        let far = |k: usize| 13.0 + k as f32 * 1.3;
        // Not across a river or an inlet: only as far as one can walk from the green.
        let shore: Vec<f32> = (0..N).map(|i| (0..60).map(|d| 9.0 + d as f32 * 0.8).find(|&d| !dry(c + ray(i) * d)).unwrap_or(99.0)).collect();
        let cost: Vec<[f32; R]> = (0..N).map(|i| std::array::from_fn(|k| {
            let bad = hits(c + ray(i) * far(k), 2.1) || far(k) > shore[i] - 1.4;
            (far(k) - r[i]).abs() * 0.25 + if bad { 60.0 } else { 0.0 }
        })).collect();
        let mut best = (f32::MAX, [0usize; N]);
        for start in 0..R {
            let mut sum = [f32::MAX; R];
            sum[start] = cost[0][start];
            let mut from = [[0u8; R]; N + 1];
            for i in 1..=N {
                let mut next = [f32::MAX; R];
                for k in 0..R {
                    for l in k.saturating_sub(3)..(k + 4).min(R) {
                        let t = sum[l] + cost[i % N][k] + k.abs_diff(l) as f32 * 0.5;
                        if sum[l] < f32::MAX && t < next[k] {
                            (next[k], from[i][k]) = (t, l as u8);
                        }
                    }
                }
                sum = next;
            }
            if sum[start] < best.0 {
                best.0 = sum[start];
                let mut k = start;
                for i in (1..=N).rev() {
                    k = from[i][k] as usize;
                    best.1[i - 1] = k;
                }
            }
        }
        for i in 0..N {
            r[i] = far(best.1[i]);
        }
        // Even lengths all the way round.
        let line: Vec<Vec2> = (0..=N).map(|i| c + ray(i % N) * r[i % N]).collect();
        let total: f32 = line.windows(2).map(|w| (w[1] - w[0]).length()).sum();
        let n = (total / 5.6).round().max(12.0) as usize;
        let mut at = vec![];
        let (mut k, mut gone) = (0, 0.0);
        for i in 0..n {
            let want = total * i as f32 / n as f32;
            while k + 2 < line.len() && gone + (line[k + 1] - line[k]).length() < want {
                gone += (line[k + 1] - line[k]).length();
                k += 1;
            }
            let d = line[k + 1] - line[k];
            at.push(line[k] + d.normalize_or_zero() * (want - gone));
        }
        let mut segs: Vec<Seg> = (0..n).map(|i| {
            let (a, b) = (at[i], at[(i + 1) % n]);
            let open = (0..=6).map(|j| a.lerp(b, j as f32 / 6.0)).any(|p| !dry(p) || hits(p, 1.1));
            Seg { a, b, part: if open { Part::Gap } else { Part::Wall }, built: 0.0 }
        }).collect();
        // Gates where people already walk.
        let vil = &self.villages[v];
        let mut to: Vec<Vec2> = vil.near.iter().map(|&o| self.villages[o as usize].c).collect();
        to.extend(self.town(v).mine.map(|b| self.buildings[b as usize].door()));
        to.extend(vil.jetty.map(|j| j.0));
        to.push(vil.pasture);
        let ring = Wall { segs: segs.clone(), gate: 1.0 };
        let apart = |s: &[Seg], i: usize| s.iter().enumerate().filter(|(_, s)| s.part == Part::Gate).map(|(j, _)| i.abs_diff(j).min(n - i.abs_diff(j))).min().unwrap_or(n);
        for t in to {
            let Some(path) = self.world.path(&mut self.search, c, t, false) else { continue };
            let Some(out) = path.iter().position(|&p| !ring.encloses(p)) else { continue };
            let p = (path[out] + path[out.saturating_sub(1)]) * 0.5;
            let i = (0..n).min_by(|&a, &b| (segs[a].mid() - p).length().total_cmp(&(segs[b].mid() - p).length())).unwrap();
            if segs[i].part == Part::Wall && apart(&segs, i) > 3 {
                segs[i].part = Part::Gate;
            }
        }
        // And nobody should have to walk halfway round.
        while let Some(i) = (0..n).filter(|&i| segs[i].part == Part::Wall && self.world.walkable(segs[i].mid()) && apart(&segs, i) > n / 5).max_by_key(|&i| apart(&segs, i)) {
            segs[i].part = Part::Gate;
        }
        // The work starts at a gate and goes round from there.
        let first = segs.iter().position(|s| s.part == Part::Gate).unwrap_or(0);
        segs.rotate_left(first);
        Wall { segs, gate: 1.0 }
    }

    /// Lay a course of stone on one stretch of wall.
    pub(super) fn raise_wall(&mut self, v: usize, i: usize, k: f32) {
        let Some(s) = self.craft.towns[v].wall.as_mut().and_then(|w| w.segs.get_mut(i)) else { return };
        if s.built >= 1.0 || s.part == Part::Gap {
            return;
        }
        let new = s.built == 0.0;
        s.built = (s.built + k).min(1.0);
        let (s, whole) = (s.clone(), self.town(v).wall.as_ref().unwrap().whole());
        if new {
            let len = (s.b - s.a).length();
            if s.part == Part::Wall {
                self.world.stamp(s.mid(), s.dir(), vec2(1.3, len * 0.5 + 0.2), OCC_BUILD);
                self.world.refresh_nav(s.mid(), len * 0.5 + 3.0);
                self.craft.stale = true;
            }
            for k in 0..4 {
                self.world.fell(s.a.lerp(s.b, k as f32 / 3.0), 2.6);
            }
            self.buildings_dirty = true;
        }
        if whole {
            let (c, n, realm) = (self.villages[v].c, self.villages[v].name.clone(), self.villages[v].realm);
            self.tell(What::Work, c, None, realm, format!("The walls of {n} are finished."));
        }
    }
    /// All at once, for tests and pictures.
    pub fn finish_wall(&mut self, v: usize) {
        for i in 0..self.town(v).wall.as_ref().map_or(0, |w| w.segs.len()) {
            self.raise_wall(v, i, 1.0);
        }
        self.world.build_nav();
        self.craft.stale = false;
    }

    /// Something to do for the walls, if there is anything. Returns whether there was.
    pub(super) fn wall_work(&mut self, id: Pid, v: usize) -> bool {
        let t = self.town(v);
        let Some(w) = t.wall.as_ref().filter(|_| t.guard) else { return false };
        if self.ticks < t.siege + 400 && t.siege > 0 {
            return false;
        }
        let left: Vec<usize> = (0..w.segs.len()).filter(|&i| w.segs[i].part != Part::Gap && w.segs[i].built < 1.0).take(3).collect();
        let (site, mend) = match left.len() {
            0 if w.gate < 1.0 => (w.gates().next(), true),
            0 => (None, false),
            n => (Some(left[id as usize % n]), false),
        };
        let Some(i) = site else { return false };
        let at = w.segs[i].within(2.6);
        if !mend && t.stone < 1.0 {
            let Some(p) = t.pit else { return false };
            let to = self.around(p, 0.5, 4.0);
            self.go(id, Kind::Quarry, to, 9.0, 0);
        } else {
            let to = self.around(at, 0.0, 1.8);
            self.go(id, Kind::Raise, to, 8.0, i as u32);
        }
        true
    }
    pub(super) fn wall_done(&mut self, id: Pid, v: usize, i: usize, gain: f32) {
        let gain = gain * self.oversight(v);
        let t = &mut self.craft.towns[v];
        let Some(w) = t.wall.as_mut() else { return };
        if w.whole() {
            w.gate = (w.gate + 0.12 * gain).min(1.0);
            return;
        }
        if t.stone < 1.0 || w.segs.get(i).is_none_or(|s| s.built >= 1.0) {
            return;
        }
        t.stone -= 1.0;
        if w.segs[i].part == Part::Gate {
            self.villages[v].wood = (self.villages[v].wood - 1.5).max(0.0);
        }
        self.raise_wall(v, i, 0.34 * gain);
        self.first_sight(id, "Helped to raise the village wall.");
    }
    pub(super) fn wall_site(&self, v: usize) -> Option<Vec2> {
        let w = self.town(v).wall.as_ref()?;
        w.segs.iter().find(|s| s.part != Part::Gap && s.built < 1.0).map(|s| s.within(2.6))
    }

    pub(super) fn stand_guard(&mut self, id: Pid, v: usize, gate: usize, time: f32) {
        let Some(s) = self.town(v).wall.as_ref().map(|w| w.segs[gate].clone()) else { return };
        let to = s.within(2.4) + s.dir() * if id % 2 == 0 { 1.2 } else { -1.2 };
        self.go(id, Kind::Guard, to, time, gate as u32);
    }

    /// The village a host is kept out of, if it has come to a gate that is shut against it.
    pub(super) fn gate_ahead(&self, h: &Host) -> Option<usize> {
        let d = (*h.path.last()? - h.pos).normalize_or_zero() * 3.4;
        (0..self.villages.len()).find(|&v| {
            let vil = &self.villages[v];
            if vil.realm == h.realm || (vil.c - h.pos).length() > 75.0 || !self.town(v).shut() {
                return false;
            }
            let w = self.town(v).wall.as_ref().unwrap();
            let foe = match h.order {
                Order::Village(o, d) => o as usize == v && match h.posture {
                    Posture::Gentle => false,
                    // They open to a firm host that is plainly the stronger.
                    Posture::Firm => d != Deed::WinOver || self.pressing(v, h.realm) <= self.guard_might(v),
                    Posture::Fierce => true,
                },
                Order::Go(p) => h.posture != Posture::Gentle && w.encloses(p),
                Order::Attack(t) => self.host(t).is_some_and(|t| w.encloses(t.pos)),
                Order::Hold => false,
            };
            foe && !w.encloses(h.pos) && w.encloses(h.pos + d)
        })
    }

    /// Called every tick that a host stands before a shut gate.
    pub(super) fn at_the_gate(&mut self, id: u32, v: usize) {
        let h = self.host(id).unwrap();
        let (cap, realm, pos, might) = (h.captain, h.realm, h.pos, self.might(h));
        let own = self.villages[v].realm;
        let vn = self.villages[v].name.clone();
        let to = if own == PLAYER || realm == PLAYER { PLAYER } else { realm };
        if h.posture == Posture::Firm && !matches!(h.order, Order::Attack(_)) {
            let h = self.host_mut(id).unwrap();
            h.path.clear();
            h.order = Order::Hold;
            h.note = format!("The gates of {vn} stay shut. Only a fierce captain would break them down.");
            let n = self.p(cap).full();
            return self.tell(What::Clash, pos, Some(cap), to, format!("{n} has been turned away at the gates of {vn}."));
        }
        self.host_mut(id).unwrap().siege = true;
        if (self.ticks + id as u64) % 20 != 0 {
            return;
        }
        let first = self.town(v).siege == 0 || self.ticks > self.town(v).siege + 1200;
        let t = &mut self.craft.towns[v];
        t.siege = self.ticks;
        let w = t.wall.as_mut().unwrap();
        w.gate = (w.gate - might * 0.001).max(0.0);
        let broken = w.gate <= 0.0;
        let gate = w.gates().min_by(|&a, &b| (w.segs[a].mid() - pos).length().total_cmp(&(w.segs[b].mid() - pos).length()));
        if first {
            let n = self.p(cap).full();
            self.tell(What::Clash, pos, Some(cap), to, format!("{n}'s host is beating on the gates of {vn}."));
        }
        if broken {
            self.host_mut(id).unwrap().siege = false;
            return self.tell(What::Clash, pos, Some(cap), to, format!("The gates of {vn} have given way."));
        }
        let Some(gate) = gate else { return };
        // The village mans the wall: archers while there are bows on the rack, the others throw stones.
        let day = self.day;
        let up: Vec<Pid> = self.villages[v].folk.iter().copied().filter(|&p| self.p(p).task.kind == Kind::Guard && self.p(p).task.r == gate as u32).collect();
        let want = 5 + self.villages[v].folk.len() / 15;
        if up.len() < want {
            let more: Vec<Pid> = self.villages[v].folk.iter().copied().filter(|p| {
                let q = self.p(*p);
                !up.contains(p) && q.host.is_none() && !q.afloat && q.health > 60.0 && (16.0..56.0).contains(&q.age(day)) && !q.is(Trait::Timid)
            }).take(want - up.len()).collect();
            for p in more {
                self.pm(p).carry = Item::None;
                self.stand_guard(p, v, gate, 25.0);
            }
        }
        let h = self.host(id).unwrap();
        let marks = self.marks(h);
        let bows = self.town(v).has(Make::Bows) as usize;
        for (k, p) in up.into_iter().enumerate() {
            let m = if k < bows { Missile::Arrow } else { Missile::Stone };
            let q = &self.p(p).task;
            if !q.doing || (self.ticks / 20 + p as u64) % 3 != 0 {
                continue;
            }
            // Those at the front bear the brunt.
            let away = |t: Pid| (self.p(t).pos - self.p(p).pos).length();
            let mut near: Vec<Pid> = marks.iter().copied().filter(|&t| away(t) < m.spec().range).collect();
            near.sort_by(|&a, &b| away(a).total_cmp(&away(b)));
            near.truncate(4);
            if !near.is_empty() {
                let t = *self.rng.pick(&near);
                self.loose(p, 5.4, m, t, true);
            }
        }
    }

    // ----------------------------------------------------------------- other lords
    /// Once a day the other lords look to their smithies.
    pub(super) fn lord_plans(&mut self, v: usize) {
        let realm = self.villages[v].realm;
        if realm <= PLAYER {
            return;
        }
        let war = self.rivals == Rivals::Contested;
        let t = self.town(v);
        let order = if war && t.weapons() < 10 {
            Some(if t.iron >= 6.0 { Make::Swords } else { Make::Bows })
        } else if (t.has(Make::Ploughs) as usize) < self.villages[v].fields.len() {
            Some(Make::Ploughs)
        } else {
            None
        };
        self.craft.towns[v].order = order;
    }
}
