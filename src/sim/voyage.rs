//! What goes with the player from one island to the next: the retinue, its families, and the memory of those who are gone.
use super::*;
use crate::isle::Shape;

/// From this age a captain stays behind when the others sail.
pub const SETTLES: f32 = 55.0;
/// So many captains there is room for on the boats.
pub const BERTHS: usize = 8;

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum End { Fell, Died, Settled }

/// A line in the roll of honour.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Line {
    pub name: String,
    pub what: String,  // "renowned fighter"
    pub place: String, // the village nearest to where it happened
    pub isle: u16,     // counted from nought
    pub age: u16,
    pub end: End,
}

/// An island that has been left behind.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Isle {
    pub seed: u32,
    pub home: String,
    pub years: f32,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Saga {
    pub isles: Vec<Isle>,
    /// Captains without a host, who wait to be called upon.
    pub waiting: Vec<Pid>,
    pub roll: Vec<Line>,
    pub peace: bool,
}

/// Somebody on the way to a new land.
pub(super) struct Mate {
    p: Person,
    skills: Option<Vec<f32>>,
    captain: bool,
}
pub struct Crew {
    pub(super) saga: Saga,
    pub(super) families: Vec<Vec<Mate>>, // that of the leader first, and the captain first in each
    day: f32,
}

impl Sim {
    /// How the other lords behave. Peace turns rivals into neighbours.
    pub fn temper(&self) -> Rivals {
        if self.saga.peace && self.rivals == Rivals::Contested { Rivals::Neighbourly } else { self.rivals }
    }
    pub(super) fn waits(&self, id: Pid) -> bool {
        self.saga.waiting.contains(&id)
    }
    /// "renowned fighter and pathfinder", "seasoned speaker", or just "captain".
    pub fn repute(&self, id: Pid) -> String {
        if let Some(r) = self.renown(id) {
            return format!("renowned {r}");
        }
        let best = Knack::ALL.into_iter().max_by(|&a, &b| self.knack(id, a).total_cmp(&self.knack(id, b))).unwrap();
        if self.knack(id, best) >= 0.25 { format!("{} {}", captain::rank_name(self.knack(id, best)), best.spec().who) } else { "captain".into() }
    }

    fn line(&self, id: Pid, end: End) -> Line {
        let p = self.p(id);
        let near = self.villages.iter().min_by(|a, b| (a.c - p.pos).length().total_cmp(&(b.c - p.pos).length())).unwrap();
        Line { name: p.full(), what: self.repute(id), place: near.name.clone(), isle: self.saga.isles.len() as u16, age: p.age(self.day) as u16, end }
    }
    pub(super) fn leads_for_player(&self, id: Pid) -> bool {
        self.p(id).captain && self.p(id).host.and_then(|h| self.host(h)).is_some_and(|h| h.realm == PLAYER && h.militia.is_none())
    }
    /// Fit to take command.
    pub fn fit_to_lead(&self, id: Pid) -> bool {
        self.p(id).health >= 60.0 && self.p(id).dead.is_none() && self.p(id).host.is_none()
    }
    /// Called while the captain is still in command.
    pub(super) fn enrol(&mut self, id: Pid, how: &str) {
        if self.leads_for_player(id) || self.waits(id) {
            let l = self.line(id, if how == "in a skirmish" { End::Fell } else { End::Died });
            self.saga.roll.push(l);
            self.saga.waiting.retain(|&w| w != id);
        }
    }

    /// A captain of the retinue comes to a village of yours and takes command there.
    pub fn call_up(&mut self, id: Pid, v: usize) -> Option<u32> {
        if !self.waits(id) || !self.fit_to_lead(id) {
            return None;
        }
        self.saga.waiting.retain(|&w| w != id);
        let h = self.new_host(PLAYER, id);
        let (c, day) = (self.villages[v].c, self.day);
        let at = c + vec2(4.5, 0.0);
        let host = self.host_mut(h).unwrap();
        (host.pos, host.trail, host.food) = (at, VecDeque::from([at]), 12.0);
        let p = self.pm(id);
        (p.captain, p.pos, p.prev) = (true, at, at);
        p.remember(day, "Took command of a host again.");
        let (n, vn) = (self.p(id).full(), self.villages[v].name.clone());
        self.tell(What::Rule, at, Some(id), PLAYER, format!("{n} has answered your call, and takes command in {vn}."));
        Some(h)
    }

    /// The other lords lay down their arms against the player, and against each other.
    pub fn make_peace(&mut self) {
        if self.saga.peace {
            return;
        }
        self.saga.peace = true;
        if self.rivals != Rivals::Contested {
            return;
        }
        self.lords.clear();
        for h in self.hosts.iter_mut().filter(|h| h.realm != PLAYER && h.militia.is_none()) {
            (h.order, h.posture, h.siege) = (Order::Hold, Posture::Gentle, false);
            h.path.clear();
        }
        let c = self.villages.iter().find(|v| v.realm == PLAYER).map_or(vec2(SIZE, SIZE) * 0.5, |v| v.c);
        self.tell(What::Rule, c, None, PLAYER, "The other lords have made peace with you.".into());
    }

    /// Captains who would sail, the most experienced first, and those who would stay behind.
    pub fn retinue(&self) -> (Vec<Pid>, Vec<Pid>) {
        let mut all: Vec<Pid> = self.hosts.iter().filter(|h| h.realm == PLAYER && h.militia.is_none()).map(|h| h.captain).chain(self.saga.waiting.iter().copied()).collect();
        all.sort_by(|&a, &b| self.experience(b).total_cmp(&self.experience(a)).then(a.cmp(&b)));
        let (mut go, mut stay): (Vec<Pid>, Vec<Pid>) = all.into_iter().partition(|&c| self.p(c).age(self.day) < SETTLES);
        if go.is_empty() && !stay.is_empty() {
            // Somebody has to.
            let young = (0..stay.len()).min_by(|&a, &b| self.p(stay[a]).age(self.day).total_cmp(&self.p(stay[b]).age(self.day))).unwrap();
            go.push(stay.remove(young));
        }
        if go.len() > BERTHS {
            stay.extend(go.split_off(BERTHS));
        }
        (go, stay)
    }
    /// Those at home who come along with a captain: a partner, and children who are not grown.
    pub fn household(&self, captain: Pid) -> Vec<Pid> {
        let here = |&i: &Pid| self.p(i).dead.is_none();
        let q = self.p(captain);
        let mate = q.spouse.filter(here);
        let mut l: Vec<Pid> = mate.into_iter().collect();
        for &c in q.children.iter().chain(mate.iter().flat_map(|&m| &self.p(m).children)) {
            if here(&c) && self.p(c).age(self.day) < 16.0 && !l.contains(&c) {
                l.push(c);
            }
        }
        l
    }
    /// A land number for the next island, of another kind than this one.
    pub fn course(&self, k: u32) -> u32 {
        let (now, was) = (self.world.seed, Shape::of(self.world.seed));
        let mut r = Rng::new(now as u64 * 977 + self.saga.isles.len() as u64 * 31 + k as u64 * 7 + 3);
        loop {
            let s = r.below(10_000) as u32;
            if s != now && Shape::of(s) != was && !self.saga.isles.iter().any(|i| i.seed == s) {
                return s;
            }
        }
    }

    /// Leave for a new island. The land that is left stays as it is.
    pub fn set_sail(&self, seed: u32, rivals: Rivals, lead: Option<Pid>) -> Sim {
        let (mut go, stay) = self.retinue();
        if let Some(k) = lead.and_then(|l| go.iter().position(|&g| g == l)) {
            let l = go.remove(k);
            go.insert(0, l);
        }
        let mut saga = self.saga.clone();
        let home = match go.first() {
            Some(&c) => self.villages[self.p(c).village as usize].name.clone(),
            None => self.villages[0].name.clone(),
        };
        saga.isles.push(Isle { seed: self.world.seed, home, years: self.day / YEAR });
        (saga.waiting, saga.peace) = (vec![], false);
        let mut aboard: Vec<Pid> = vec![];
        let mut families = vec![];
        for &c in &go {
            let who: Vec<Pid> = [c].into_iter().chain(self.household(c)).filter(|i| !aboard.contains(i) && (*i == c || !go.contains(i))).collect();
            aboard.extend(&who);
            // Two captains who are married share a house, whoever of them comes first.
            let with = self.p(c).spouse.and_then(|s| families.iter().position(|f: &Vec<Mate>| f.iter().any(|m| m.p.id == s)));
            let l: Vec<Mate> = who.into_iter().map(|i| Mate { p: self.p(i).clone(), skills: self.skills.get(&i).cloned(), captain: go.contains(&i) }).collect();
            match with {
                Some(k) => families[k].extend(l),
                None if !l.is_empty() => families.push(l),
                None => {}
            }
        }
        saga.roll.extend(stay.iter().filter(|c| !aboard.contains(c)).map(|&c| self.line(c, End::Settled)));
        Sim::found(seed, rivals, Some(Crew { saga, families, day: self.day }))
    }

    /// The crew comes ashore and settles in its first village.
    pub(super) fn step_ashore(&mut self, crew: Crew, v: usize) {
        let mut new: std::collections::BTreeMap<Pid, Pid> = Default::default();
        let (day, back) = (self.day, crew.day - self.day);
        let (c, vn) = (self.villages[v].c, self.villages[v].name.clone());
        let isle = self.saga.isles.last().map_or(String::new(), |i| i.home.clone());
        for f in &crew.families {
            let k = if f.len() > 4 { BKind::Longhouse } else { BKind::Cottage };
            let home = match self.plot(v, k.half(), 13.0, 60.0, 3.5, true) {
                Some((p, d)) => self.put(v, k, p, d, 1.0),
                // No room for another house: move in where there are fewest.
                None => self.villages[v].buildings.iter().copied().filter(|&b| self.buildings[b as usize].kind.is_home()).min_by_key(|&b| self.buildings[b as usize].folk.len()).unwrap(),
            };
            for m in f {
                let id = self.spawn(v, home, m.p.female, m.p.age(crew.day), m.p.sur.clone());
                new.insert(m.p.id, id);
                let p = self.pm(id);
                p.name = m.p.name.clone();
                (p.traits, p.skill, p.health, p.mood) = (m.p.traits, m.p.skill, m.p.health.max(80.0), m.p.mood.max(55.0));
                (p.skin, p.hair, p.cloth) = (m.p.skin, m.p.hair, m.p.cloth);
                p.log = m.p.log.iter().map(|(d, s)| (d - back, s.clone())).collect();
                p.remember(day, format!("Left the land of {isle}, and came ashore at {vn}."));
                if let Some(s) = &m.skills {
                    self.skills.insert(id, s.clone());
                }
                if m.captain {
                    self.saga.waiting.push(id);
                }
            }
        }
        // Who they are to each other. Those who stayed behind are only in their stories.
        for m in crew.families.iter().flatten() {
            let id = new[&m.p.id];
            let to = |o: &Pid| new.get(o).copied();
            let parents = m.p.parents.and_then(|[a, b]| Some([to(&a)?, to(&b)?]));
            let p = &mut self.people[id as usize];
            p.spouse = m.p.spouse.as_ref().and_then(to);
            p.children = m.p.children.iter().filter_map(to).collect();
            p.parents = parents;
            p.bonds = m.p.bonds.iter().filter_map(|(o, k)| Some((to(o)?, *k))).collect();
            if p.age(day) >= 14.0 {
                let j = self.wanted_job(v);
                self.set_job(id, j);
            }
        }
        let n = self.saga.waiting.len();
        let who = if n == 1 { "a captain".to_string() } else { format!("{n} captains") };
        self.tell(What::Rule, c, None, PLAYER, format!("You have come ashore at {vn} with {who}, and {} people in all.", new.len()));
        if let Some(&lead) = self.saga.waiting.first() {
            if let Some(h) = self.call_up(lead, v) {
                self.muster(h, v, 10);
            }
        }
    }

    /// The lords of later islands have had more time: more villages, and captains who know their work.
    pub(super) fn seasoned_lords(&mut self) {
        let level = self.saga.isles.len();
        if level == 0 || self.rivals == Rivals::None {
            return;
        }
        let n = self.villages.len();
        // A third of the land is always free to begin with.
        for _ in 0..level.min(3) {
            for realm in 2..REALMS as u8 {
                if self.holdings(0) <= n.div_ceil(3) {
                    break;
                }
                let Some(home) = (0..n).find(|&v| self.villages[v].realm == realm) else { continue };
                let c = self.villages[home].c;
                let next = (0..n).filter(|&v| self.villages[v].realm == 0).min_by(|&a, &b| (self.villages[a].c - c).length().total_cmp(&(self.villages[b].c - c).length()));
                if let Some(v) = next {
                    self.villages[v].realm = realm;
                    self.villages[v].hearts = [10.0; REALMS];
                    self.villages[v].hearts[realm as usize] = 66.0;
                }
            }
        }
        let theirs: Vec<Pid> = self.hosts.iter().filter(|h| h.realm > PLAYER).map(|h| h.captain).collect();
        for c in theirs {
            let l = Knack::ALL.iter().map(|_| (level as f32 * self.rng.range(0.06, 0.16)).min(0.6)).collect();
            self.skills.insert(c, l);
        }
    }
}
