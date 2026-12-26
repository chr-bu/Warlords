//! Captains, their followers, and the slow contest for hearts.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Posture { Gentle, Firm, Fierce }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Deed { Visit, WinOver, Muster, Provision, Gift, Settle, Smithy }

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Order {
    Hold,
    Go(Vec2),
    Village(u16, Deed),
    Attack(u32),
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Host {
    pub id: u32,
    pub realm: u8,
    pub captain: Pid,
    pub members: Vec<Pid>,
    pub food: f32,
    pub posture: Posture,
    pub order: Order,
    pub pos: Vec2,
    pub yaw: f32,
    pub path: Vec<Vec2>,
    pub trail: VecDeque<Vec2>,
    pub fighting: bool,
    pub strength0: usize,
    /// Villagers defending their home; they go back to it afterwards.
    pub militia: Option<u16>,
    pub think: f32,
    pub note: String,
    pub halted: f32,
    /// A rival host camped in the same village, and for how many seconds they have eyed each other.
    #[serde(skip)]
    pub facing: Option<(u32, f32)>,
    /// Beating on a village's gates.
    #[serde(skip)]
    pub siege: bool,
    /// Where this host came into a village that a rival host is resting in.
    #[serde(skip)]
    pub entry: Option<(usize, Vec2)>,
    /// What it was doing when that host barred the way, to be taken up again once the way is clear.
    #[serde(skip)]
    pub bound: Option<Order>,
    /// Has backed down, and is let past on the way home.
    #[serde(skip)]
    pub yields: bool,
    /// Weapons just taken from the rack, and in which village, until the Chronicle has told of them.
    #[serde(skip)]
    pub handed: Vec<(usize, Pid, Make)>,
}

/// How far from the middle of a village a host still counts as being there.
const TOWN: f32 = 24.0;

impl Host {
    pub fn size(&self) -> usize {
        self.members.len() + 1
    }
    fn camped(&self) -> bool {
        self.path.is_empty() && !self.fighting && self.militia.is_none()
    }
    pub fn describe(&self, s: &Sim) -> String {
        if let Some(f) = self.facing.filter(|_| self.camped()).and_then(|f| s.host(f.0)) {
            return format!("Facing {}'s host across the green.", s.p(f.captain).name);
        }
        if self.siege {
            return "Breaking down the gates.".into();
        }
        match self.order {
            Order::Hold if !self.note.is_empty() => self.note.clone(),
            Order::Hold => "Awaiting your word.".into(),
            Order::Go(_) => "On the march.".into(),
            Order::Attack(h) => match s.host(h) {
                Some(h) => format!("Pursuing {}.", s.p(h.captain).name),
                None => "Regrouping.".into(),
            },
            Order::Village(v, d) => {
                let n = &s.villages[v as usize].name;
                if !self.path.is_empty() {
                    return format!("Marching to {n}.");
                }
                match d {
                    Deed::WinOver if self.posture == Posture::Fierce => format!("Taking {n}."),
                    Deed::WinOver => format!("Winning over {n}: {:.0} % of the way.", s.courtship(v as usize, self.realm) * 100.0),
                    _ => format!("At {n}."),
                }
            }
        }
    }
}

impl Sim {
    pub fn host(&self, id: u32) -> Option<&Host> {
        self.hosts.iter().find(|h| h.id == id)
    }
    pub fn host_mut(&mut self, id: u32) -> Option<&mut Host> {
        self.hosts.iter_mut().find(|h| h.id == id)
    }
    /// Hosts of other realms in or beside a village.
    pub fn strangers(&self, v: usize, realm: u8) -> Vec<&Host> {
        self.hosts.iter().filter(|h| h.realm != realm && h.militia.is_none() && (h.pos - self.villages[v].c).length() < 24.0).collect()
    }
    pub fn holdings(&self, realm: u8) -> usize {
        self.villages.iter().filter(|v| v.realm == realm).count()
    }
    pub fn captain_limit(&self, realm: u8) -> usize {
        (1 + (0..self.villages.len()).filter(|&v| self.villages[v].realm == realm && self.loyal(v)).count() / 2).min(6)
    }
    pub fn captains(&self, realm: u8) -> usize {
        self.hosts.iter().filter(|h| h.realm == realm && h.militia.is_none()).count()
    }

    pub(super) fn new_host(&mut self, realm: u8, captain: Pid) -> u32 {
        let id = self.ticks as u32 * 8 + self.hosts.iter().filter(|h| h.id / 8 == self.ticks as u32).count() as u32;
        let id = (id..).find(|i| self.host(*i).is_none()).unwrap();
        let c = self.villages[self.p(captain).village as usize].c;
        let pos = c + vec2(4.5, 0.0);
        self.hosts.push(Host {
            id,
            realm,
            captain,
            members: vec![],
            food: 0.0,
            posture: Posture::Gentle,
            order: Order::Hold,
            pos,
            yaw: 0.0,
            path: vec![],
            trail: VecDeque::from([pos]),
            fighting: false,
            strength0: 1,
            militia: None,
            think: 20.0,
            note: String::new(),
            halted: 0.0,
            facing: None,
            siege: false,
            handed: vec![],
            entry: None,
            bound: None,
            yields: false,
        });
        self.enlist(id, captain);
        self.host_mut(id).unwrap().members.clear();
        id
    }

    fn enlist(&mut self, host: u32, id: Pid) {
        if self.p(id).inside {
            let d = self.buildings[self.p(id).home as usize].door();
            let p = self.pm(id);
            p.pos = d;
            p.prev = d;
        }
        if self.p(id).afloat {
            let at = self.villages[self.p(id).village as usize].jetty.map_or(self.p(id).pos, |j| j.0);
            let p = self.pm(id);
            p.pos = at;
            p.prev = at;
        }
        let p = self.pm(id);
        p.inside = false;
        p.afloat = false;
        p.carry = Item::None;
        p.path.clear();
        p.host = Some(host);
        p.task = Task { kind: Kind::March, doing: true, t: 1.0, r: 0 };
        self.host_mut(host).unwrap().members.push(id);
    }

    pub fn raise_captain(&mut self, v: usize, realm: u8) -> Option<u32> {
        let day = self.day;
        let ids = self.villages[v].folk.clone();
        let best = ids.into_iter().filter(|&i| {
            let p = self.p(i);
            let a = p.age(day);
            p.host.is_none() && (20.0..52.0).contains(&a) && p.health > 70.0 && !self.waits(i) && self.spy(i).is_none()
        }).max_by(|&a, &b| {
            let f = |i: Pid| {
                let p = self.p(i);
                p.skill * 3.0 + self.experience(i) * 4.0 + if p.is(Trait::Brave) { 3.0 } else { 0.0 } + if p.is(Trait::Kind) { 1.0 } else { 0.0 } - if p.is(Trait::Timid) { 3.0 } else { 0.0 }
            };
            f(a).total_cmp(&f(b))
        })?;
        let h = self.new_host(realm, best);
        self.pm(best).captain = true;
        let (n, vn, at) = (self.p(best).full(), self.villages[v].name.clone(), self.p(best).pos);
        self.pm(best).remember(day, "Was named a captain.");
        self.tell_host(at, Some(best), realm, format!("{n} of {vn} is now a captain."));
        self.host_mut(h).unwrap().food = 12.0;
        Some(h)
    }

    /// Ask a village for followers. Returns how many came.
    pub fn muster(&mut self, host: u32, v: usize, count: usize) -> usize {
        let day = self.day;
        let mut c: Vec<(f32, Pid)> = self.villages[v].folk.iter().filter_map(|&i| {
            let p = self.p(i);
            let a = p.age(day);
            if p.host.is_some() || !(16.0..56.0).contains(&a) || p.health < 70.0 || p.job == Job::Keeper || self.waits(i) || self.spy(i).is_some() {
                return None;
            }
            let kids = p.children.iter().filter(|&&c| self.p(c).age(day) < 12.0).count() as f32;
            let w = if p.is(Trait::Brave) { 3.0 } else { 0.0 } - if p.is(Trait::Timid) { 3.0 } else { 0.0 } - kids * 0.8 + if p.spouse.is_none() { 1.5 } else { 0.0 } + (i.wrapping_mul(2654435761) >> 24) as f32 / 160.0;
            Some((w, i))
        }).collect();
        c.sort_by(|a, b| b.0.total_cmp(&a.0));
        let cap = self.host(host).map(|h| h.captain).unwrap_or(0);
        let cn = self.p(cap).full();
        let mut n = 0;
        for (_, i) in c.into_iter().take(count) {
            self.enlist(host, i);
            self.pm(i).remember(day, format!("Left home to follow {cn}."));
            n += 1;
        }
        if let Some(h) = self.host_mut(host) {
            h.food += n as f32 * 1.5;
            h.strength0 = h.size();
        }
        n
    }

    pub fn leave_host(&mut self, id: Pid) {
        let Some(h) = self.p(id).host else { return };
        self.hand_in(id);
        self.pm(id).host = None;
        self.pm(id).task = Task { kind: Kind::Idle, doing: true, t: 0.5, r: 0 };
        let was_captain = self.p(id).captain;
        self.pm(id).captain = false;
        let Some(host) = self.host_mut(h) else { return };
        host.members.retain(|&m| m != id);
        if was_captain && host.captain == id {
            // The most seasoned follower steps up, or the host goes home.
            let next = self.host(h).unwrap().members.iter().copied().max_by(|&a, &b| (self.p(a).skill + self.experience(a)).total_cmp(&(self.p(b).skill + self.experience(b))));
            match next {
                Some(n) if self.host(h).unwrap().militia.is_none() => {
                    let host = self.host_mut(h).unwrap();
                    host.captain = n;
                    host.members.retain(|&m| m != n);
                    let (name, at, realm) = (self.p(n).full(), self.p(n).pos, self.host(h).unwrap().realm);
                    let day = self.day;
                    self.pm(n).captain = true;
                    self.pm(n).remember(day, "Took up the captain's banner.");
                    self.tell_host(at, Some(n), realm, format!("{name} takes up the captain's banner."));
                }
                _ => self.disband(h),
            }
        }
    }

    pub fn disband(&mut self, h: u32) {
        let Some(i) = self.hosts.iter().position(|x| x.id == h) else { return };
        let host = self.hosts.remove(i);
        let day = self.day;
        for &m in host.members.iter().chain([&host.captain]) {
            let militia = host.militia.is_some();
            self.hand_in(m);
            let p = self.pm(m);
            if p.dead.is_some() {
                continue;
            }
            p.host = None;
            p.captain = false;
            p.task = Task { kind: Kind::Idle, doing: true, t: 0.3 + (m % 10) as f32 * 0.2, r: 0 };
            if !militia {
                p.remember(day, "Came home from the marches.");
                p.mood = (p.mood + 10.0).min(100.0);
            }
        }
    }

    pub fn order(&mut self, id: u32, o: Order) {
        let to = match o {
            Order::Hold => None,
            Order::Go(p) => Some(p),
            Order::Village(v, _) => {
                let v = &self.villages[v as usize];
                let from = self.host(id).map_or(v.c, |h| h.pos);
                Some(v.c + (from - v.c).normalize_or(Vec2::X) * 4.5)
            }
            Order::Attack(t) => self.host(t).map(|h| h.pos),
        };
        let Some(h) = self.host(id) else { return };
        let (from, realm) = (h.pos, h.realm);
        // Round villages where a rival host rests, if there is a way, but not round the one they are bound for.
        self.search.shun = match to {
            Some(t) => self.villages.iter().map(|v| v.c).filter(|&c| (c - t).length() > TOWN && self.hosts.iter().any(|o| o.realm != realm && o.camped() && (o.pos - c).length() < TOWN)).map(|c| (c, TOWN + 4.0)).collect(),
            None => vec![],
        };
        let found = to.map(|t| self.world.path(&mut self.search, from, t, false));
        self.search.shun.clear();
        let path = match found {
            Some(found) => match found {
                Some(mut p) => {
                    p.reverse();
                    p
                }
                None => {
                    self.host_mut(id).unwrap().note = "There is no way through by land.".into();
                    return;
                }
            },
            None => vec![],
        };
        let h = self.host_mut(id).unwrap();
        h.path = path;
        h.order = o;
        h.note.clear();
        h.halted = 0.0;
        (h.bound, h.yields) = (None, false);
    }

    /// Nobody marches through a village past a rival host that is resting there. They can come to the
    /// village itself, and go back the way they came. Returns whether the host has just been stopped.
    fn barred(&mut self, hi: usize) -> bool {
        let h = &self.hosts[hi];
        if h.path.is_empty() || h.fighting || h.yields || h.militia.is_some() {
            return false;
        }
        let pos = h.pos;
        let Some(v) = self.villages.iter().position(|v| (v.c - pos).length() < TOWN) else {
            self.hosts[hi].entry = None;
            return false;
        };
        let c = self.villages[v].c;
        if !self.hosts.iter().any(|o| o.realm != h.realm && o.camped() && (o.pos - c).length() < TOWN) {
            self.hosts[hi].entry = None;
            return false;
        }
        let known = h.entry.filter(|e| e.0 == v).map(|e| e.1);
        let Some(entry) = known.or(Some(pos).filter(|p| (*p - c).length() > TOWN - 4.0)) else { return false };
        // Where the way ahead leaves the village, if it does.
        let mut from = pos;
        let mut exit = None;
        for &n in h.path.iter().rev() {
            if (n - c).length() >= TOWN {
                exit = (1..=16).map(|k| from.lerp(n, k as f32 / 16.0)).find(|p| (*p - c).length() >= TOWN);
                break;
            }
            from = n;
        }
        let through = exit.is_some_and(|q| (q - c).normalize_or_zero().dot((entry - c).normalize_or_zero()) < 0.5);
        // At home they come and go as they please, once they have stopped there.
        let home = self.villages[v].realm == h.realm;
        let h = &mut self.hosts[hi];
        h.entry = Some((v, entry)).filter(|_| !home);
        if through {
            h.bound = Some(h.order);
            h.order = Order::Hold;
            h.path.clear();
            h.halted = 0.0;
        }
        through
    }

    // ----------------------------------------------------------------- tick
    pub fn tick_hosts(&mut self) {
        let mut i = 0;
        while i < self.hosts.len() {
            let id = self.hosts[i].id;
            self.tick_host(id);
            if self.hosts.get(i).is_some_and(|h| h.id == id) {
                i += 1;
            }
        }
        // Nobody is ever out of the game: friends always gather again.
        if self.ticks % 400 == 0 {
            if self.captains(PLAYER) == 0 {
                let v = (0..self.villages.len()).max_by(|&a, &b| {
                    let s = |v: usize| self.villages[v].hearts[1] + if self.villages[v].realm == PLAYER { 200.0 } else if self.villages[v].realm == 0 { 60.0 } else { 0.0 };
                    s(a).total_cmp(&s(b))
                });
                if let Some(v) = v {
                    let next = self.saga.waiting.iter().copied().find(|&w| self.fit_to_lead(w)).and_then(|w| self.call_up(w, v));
                    if let Some(h) = next.or_else(|| self.raise_captain(v, PLAYER)) {
                        self.muster(h, v, 6);
                    }
                }
            }
            if !self.won && self.holdings(PLAYER) * 3 >= self.villages.len() * 2 {
                self.won = true;
                let c = self.villages.iter().find(|v| v.realm == PLAYER).unwrap().c;
                self.tell(What::Rule, c, None, PLAYER, "The balance has tipped: most of the land looks to you.".into());
            }
        }
    }

    fn tick_host(&mut self, id: u32) {
        let Some(hi) = self.hosts.iter().position(|h| h.id == id) else { return };
        self.hosts[hi].halted += DT;
        self.hosts[hi].siege = false;
        self.barred(hi);
        let shut = if self.hosts[hi].fighting { None } else { self.gate_ahead(&self.hosts[hi]) };
        if let Some(v) = shut {
            self.at_the_gate(id, v);
        }
        let Some(hi) = self.hosts.iter().position(|h| h.id == id) else { return };
        // Captain moves along the path, dropping a trail for the column.
        let lead = self.hosts[hi].captain;
        let mut pace = 2.5 * self.pace(lead) * if self.season() == Season::Winter { 0.8 } else { 1.0 };
        let mut walked = 0.0;
        {
            let h = &self.hosts[hi];
            let lag = h.members.iter().filter(|&&m| (self.p(m).pos - h.pos).length() > 26.0).count();
            if lag * 3 > h.members.len() {
                pace *= 0.35;
            }
        }
        let slope = self.world.slope(self.hosts[hi].pos).min(0.8);
        let h = &mut self.hosts[hi];
        if !h.fighting && shut.is_none() {
            if let Some(&n) = h.path.last() {
                let d = n - h.pos;
                let s = pace * DT * (1.0 - slope * 0.4);
                walked = s.min(d.length());
                if d.length() <= s {
                    h.pos = n;
                    h.path.pop();
                } else {
                    let d = d.normalize();
                    h.pos += d * s;
                    h.yaw = turn(h.yaw, d.x.atan2(d.y), DT * 4.0);
                }
                h.halted = 0.0;
                if h.trail.front().is_none_or(|t| (*t - h.pos).length() > 0.8) {
                    h.trail.push_front(h.pos);
                    h.trail.truncate(140);
                }
                if h.path.is_empty() {
                    self.arrived(id);
                }
            }
        }
        if walked > 0.0 {
            self.learn(lead, Knack::March, walked * 0.00016);
        }
        let Some(hi) = self.hosts.iter().position(|h| h.id == id) else { return };
        if self.hosts[hi].fighting {
            self.fight(id);
        } else {
            self.keep_ranks(hi);
        }
        if (self.ticks + id as u64) % 20 == 0 {
            self.host_second(id);
        }
    }

    fn keep_ranks(&mut self, hi: usize) {
        let h = &self.hosts[hi];
        let (cap, pos, yaw, marching) = (h.captain, h.pos, h.yaw, !h.path.is_empty());
        let near_v = self.villages.iter().find(|v| (v.c - pos).length() < 16.0).map(|v| v.c);
        // The first host has the fire; others in the same village make camps of their own round the green.
        // Rivals leave the fire alone and draw up in lines facing each other.
        let town = self.villages.iter().find(|v| (v.c - pos).length() < TOWN).map(|v| v.c);
        let here = |o: &Host| town.is_some_and(|c| o.camped() && (o.pos - c).length() < TOWN);
        let before = self.hosts[..hi].iter().filter(|o| here(o)).count();
        let tense = !marching && self.hosts.iter().any(|o| here(o) && o.facing.is_some());
        let line = town.filter(|_| tense).map(|c| (c, Vec2::from_angle(0.6 + before as f32 * 6.283 / self.hosts.iter().filter(|o| here(o)).count().max(1) as f32)));
        let camp = near_v.filter(|_| before > 0 && !marching).map(|c| {
            let at = |k: usize| c + Vec2::from_angle(0.6 + k as f32 * 0.7) * 11.0;
            (0..9).map(|k| at(before * 3 + k)).find(|&p| self.world.walkable(p)).unwrap_or(at(before * 3))
        });
        let mut moves = Vec::with_capacity(h.members.len() + 1);
        let cp = if marching { pos } else { camp.unwrap_or(pos) + vec2(if camp.is_some() { 0.6 } else { 1.9 }, 0.0) };
        let (cp, cy) = match line {
            Some((c, d)) => (c + d * 4.6, (-d.x).atan2(-d.y)),
            None => (cp, if marching { yaw } else { -1.57 }),
        };
        // While the others beat on a gate, the captain waits behind them, clear of the stones.
        let back = if h.siege && self.shielded(h) { h.trail.get((h.members.len() + 6).min(h.trail.len().saturating_sub(1))).copied() } else { None };
        let quick = if marching { self.pace(cap) } else { 1.0 };
        moves.push((cap, back.unwrap_or(cp), cy, true));
        for (i, &m) in h.members.iter().enumerate() {
            let (to, face);
            if marching {
                let k = (3 + (i / 2) * 2).min(h.trail.len().saturating_sub(1));
                let t = h.trail[k];
                let ahead = h.trail[k.saturating_sub(2)];
                let d = (ahead - t).normalize_or(vec2(yaw.sin(), yaw.cos()));
                to = t + d.perp() * if i % 2 == 0 { 0.65 } else { -0.65 };
                face = d.x.atan2(d.y);
            } else if let Some((c, d)) = line {
                let (row, k) = ((i / 8) as f32, (i % 8) as f32 - 3.5);
                to = c + d * (6.0 + row * 1.1) + d.perp() * k * 0.95;
                face = (-d.x).atan2(-d.y);
            } else {
                // Rings round the campfire.
                let c = camp.or(near_v).unwrap_or(pos);
                let (ring, n, k) = if i < 10 { (2.6, 10, i) } else if i < 28 { (4.4, 18, i - 10) } else { (6.2 + ((i - 28) / 30) as f32 * 1.7, 30, (i - 28) % 30) };
                let ring = if near_v.is_some() && camp.is_none() { ring + 2.6 } else { ring };
                let a = k as f32 / n as f32 * 6.283 + ring;
                to = c + Vec2::from_angle(a) * ring;
                face = (c.x - to.x).atan2(c.y - to.y);
            }
            moves.push((m, to, face, false));
        }
        for (m, to, face, lead) in moves {
            self.step_member(m, to, face, lead, quick);
        }
    }

    fn step_member(&mut self, m: Pid, to: Vec2, face: f32, lead: bool, quick: f32) {
        let pos = self.p(m).pos;
        let d = to - pos;
        let dist = d.length();
        let mut target = to;
        if dist > 14.0 {
            // Far from the column: find a proper way there.
            let stale = self.p(m).path.first().is_none_or(|e| (*e - to).length() > 12.0);
            if stale && (self.ticks + m as u64) % 40 == 0 {
                if !self.walk_to(m, to) {
                    self.pm(m).path.clear();
                }
            }
            let p = self.pm(m);
            while let Some(&n) = p.path.last() {
                if (n - pos).length() < 0.7 {
                    p.path.pop();
                } else {
                    target = n;
                    break;
                }
            }
        } else {
            self.pm(m).path.clear();
        }
        let d = target - pos;
        let l = d.length();
        let sp = if lead { 6.0 } else if dist > 6.0 { 3.3 * quick } else { 2.7 * quick };
        let s = sp * DT;
        let p = self.pm(m);
        if l > 0.12 {
            let dir = d / l;
            p.pos += dir * s.min(l);
            p.yaw = turn(p.yaw, dir.x.atan2(dir.y), DT * 8.0);
        } else {
            p.yaw = turn(p.yaw, face, DT * 5.0);
        }
        let np = p.pos;
        if (self.ticks + m as u64) % 8 == 0 && l > 0.12 {
            self.world.tread(np, 0.005);
        }
    }

    fn arrived(&mut self, id: u32) {
        let Some(h) = self.host(id) else { return };
        let (realm, posture, order, cap) = (h.realm, h.posture, h.order, h.captain);
        let k = posture as usize;
        match order {
            Order::Village(v, deed) => {
                let v = v as usize;
                let own = self.villages[v].realm == realm;
                let vn = self.villages[v].name.clone();
                let friendly = own || self.villages[v].hearts[realm as usize] > 40.0;
                match deed {
                    Deed::WinOver if !own => return, // handled every second
                    Deed::Muster => {
                        let able = self.villages[v].folk.iter().filter(|&&p| (16.0..56.0).contains(&self.p(p).age(self.day)) && self.p(p).host.is_none()).count();
                        if own && !self.loyal(v) {
                            self.note(id, format!("Nobody in {vn} would follow you yet. They need time, and a captain who stays."));
                        } else if !friendly && posture == Posture::Gentle {
                            self.note(id, format!("Nobody in {vn} would leave home for a stranger."));
                        } else {
                            let ask = (able as f32 * [0.14, 0.27, 0.45][k]).ceil() as usize;
                            let n = self.muster(id, v, ask);
                            self.sour(v, realm, [2.0, 9.0, 22.0][k]);
                            self.note(id, format!("{n} joined from {vn}."));
                        }
                    }
                    Deed::Provision => {
                        if !friendly && posture == Posture::Gentle {
                            self.note(id, format!("{vn} politely keeps its barn shut."));
                        } else {
                            let size = self.host(id).unwrap().size() as f32;
                            let have = self.host(id).unwrap().food;
                            let t = (self.villages[v].food * [0.15, 0.35, 0.7][k]).min((size * 12.0 + 30.0 - have).max(0.0));
                            self.villages[v].food -= t;
                            self.host_mut(id).unwrap().food += t;
                            self.sour(v, realm, [1.0, 7.0, 20.0][k]);
                            self.note(id, format!("Took {t:.0} food from {vn}."));
                        }
                    }
                    Deed::Gift => {
                        let size = self.host(id).unwrap().size() as f32;
                        let have = self.host(id).unwrap().food;
                        let g = (have - size * 1.5).max(0.0);
                        self.host_mut(id).unwrap().food -= g;
                        self.villages[v].food += g;
                        let w = (g / self.villages[v].folk.len().max(1) as f32 * 12.0).min(12.0);
                        let h = &mut self.villages[v].hearts[realm as usize];
                        *h = (*h + w).min(100.0);
                        self.note(id, if g < 1.0 { "Nothing to spare for a gift.".into() } else { format!("{vn} was glad of {g:.0} food.") });
                    }
                    Deed::Smithy if own => {
                        let m = Make::suited(posture);
                        self.craft.towns[v].order = Some(m);
                        let s = m.spec();
                        let n = match self.forge_wants(v) {
                            Some(w) => format!("The smith in {vn} would make {}, but is short of {w}.", s.many),
                            None => format!("The smith in {vn} is making {}.", s.many),
                        };
                        self.note(id, n);
                    }
                    Deed::Settle => {
                        let f = self.host(id).unwrap().food;
                        self.villages[v].food += f;
                        let (n, at) = (self.p(cap).full(), self.villages[v].c);
                        self.tell_host(at, Some(cap), realm, format!("{n}'s followers have gone home to their families."));
                        self.disband(id);
                        return;
                    }
                    _ => {}
                }
                if let Some(h) = self.host_mut(id) {
                    h.order = Order::Hold;
                }
            }
            Order::Attack(_) => {}
            _ => {
                if let Some(h) = self.host_mut(id) {
                    h.order = Order::Hold;
                }
            }
        }
    }

    pub(super) fn note(&mut self, id: u32, s: String) {
        if let Some(h) = self.host_mut(id) {
            h.note = s;
        }
    }
    fn sour(&mut self, v: usize, realm: u8, k: f32) {
        let h = &mut self.villages[v].hearts[realm as usize];
        *h = (*h - k).max(0.0);
        for i in 0..self.villages[v].folk.len() {
            let p = self.villages[v].folk[i];
            self.pm(p).mood = (self.p(p).mood - k * 0.6).max(0.0);
        }
    }

    pub fn defenders(&self, v: usize) -> f32 {
        let vil = &self.villages[v];
        let able = vil.folk.iter().filter(|&&p| self.p(p).host.is_none() && (16.0..56.0).contains(&self.p(p).age(self.day))).count() as f32;
        able * 0.4 * (0.25 + 0.75 * vil.hearts[vil.realm as usize] / 100.0)
    }

    /// Strength of everybody a realm has sent to win this village, there or at its gates.
    pub fn pressing(&self, v: usize, realm: u8) -> f32 {
        let c = self.villages[v].c;
        self.hosts.iter().filter(|h| h.realm == realm && h.order == Order::Village(v as u16, Deed::WinOver) && (h.pos - c).length() < 75.0).map(|h| self.might(h)).sum()
    }

    /// What it takes to overawe a village: its people, the weapons on the rack, and the walls.
    pub fn guard_might(&self, v: usize) -> f32 {
        let (n, t) = (self.defenders(v), self.town(v));
        (n + n.min(t.weapons() as f32) * 0.4) * (1.0 + if t.guard { t.walls() * 0.8 } else { 0.0 })
    }

    fn change_hands(&mut self, v: usize, realm: u8, by: Pid, how: &str) {
        (self.craft.towns[v].order, self.craft.towns[v].guard) = (None, false);
        let old = self.villages[v].realm;
        let vil = &mut self.villages[v];
        vil.realm = realm;
        vil.hearts[old as usize] *= 0.4;
        // How it was won is not forgotten.
        let joined = how == "gladly joined";
        vil.hearts[realm as usize] = if joined { 45.0 } else if how == "yielded to" { 36.0 } else { 18.0 };
        for h in vil.hearts.iter_mut().enumerate().filter(|h| h.0 != realm as usize) {
            *h.1 = h.1.min(40.0);
        }
        let (n, c) = (vil.name.clone(), vil.c);
        let folk = vil.folk.clone();
        let day = self.day;
        let who = if realm == PLAYER { "you".to_string() } else { REALM_NAMES[realm as usize].replace("The", "the") };
        for p in folk {
            if self.p(p).age(day) > 8.0 {
                self.pm(p).remember(day, format!("{n} came under {}.", if realm == PLAYER { "a new lord" } else { &who }));
            }
        }
        // If either side is the player, they will want to know.
        let tell_to = if old == PLAYER { PLAYER } else { realm };
        self.tell(What::Rule, c, Some(by), tell_to, format!("{n} {how} {who}."));
        if realm == PLAYER && !joined {
            self.tell(What::Rule, c, Some(by), PLAYER, format!("The people of {n} are sullen. They may rise if no captain stays with them."));
        }
        self.buildings_dirty = true;
    }

    fn host_second(&mut self, id: u32) {
        let Some(h) = self.host(id) else { return };
        let (realm, posture, order, cap, pos) = (h.realm, h.posture, h.order, h.captain, h.pos);
        let (size, might) = (h.size() as f32, self.might(h));
        let militia = h.militia;
        let marching = !h.path.is_empty();
        let near = self.villages.iter().position(|v| (v.c - pos).length() < 24.0);
        let winter = self.season() == Season::Winter;
        // Meals.
        if militia.is_none() {
            let eat = size * 0.8 / DAY * if marching { 1.0 - 0.3 * self.knack(cap, Knack::March) } else { 1.0 };
            // A gentle guest who lends a hand is fed as well.
            let guest = posture == Posture::Gentle && !marching && matches!(order, Order::Village(_, Deed::WinOver));
            let own = near.filter(|&v| self.villages[v].realm == realm || (guest && self.villages[v].food > self.villages[v].folk.len() as f32 * 2.0));
            if let Some(v) = own.filter(|&v| self.villages[v].food > 10.0) {
                self.villages[v].food -= eat;
            } else {
                let hm = self.host_mut(id).unwrap();
                hm.food = (hm.food - eat * if winter { 1.6 } else { 1.0 }).max(0.0);
                if hm.food <= 0.0 && self.rng.chance(0.02) {
                    if let Some(&m) = self.host(id).unwrap().members.last() {
                        self.leave_host(m);
                        let day = self.day;
                        self.pm(m).remember(day, "Went home hungry from the marches.");
                        self.note(id, "We are out of food. People are drifting home.".into());
                    }
                }
            }
        }
        if let Some(v) = near.filter(|&v| militia.is_none() && !marching && self.villages[v].realm == realm) {
            self.arm(id, v);
            if self.building_site(v) {
                self.learn(cap, Knack::Works, 0.00015);
            }
        } else {
            self.tell_arms(id);
        }
        // Winning a village over.
        if let (Order::Village(v, Deed::WinOver), false) = (order, marching) {
            let v = v as usize;
            if self.villages[v].realm == realm {
                self.host_mut(id).unwrap().order = Order::Hold;
                self.note(id, format!("{} is with us.", self.villages[v].name.clone()));
                return;
            }
            let (guard, might) = (self.guard_might(v), self.pressing(v, realm).max(might));
            let speech = 1.0 + 0.6 * self.knack(cap, Knack::Speech);
            if posture == Posture::Gentle || (posture == Posture::Firm && might > guard) {
                self.learn(cap, Knack::Speech, 0.00012);
            }
            let vil = &mut self.villages[v];
            let own = vil.realm as usize;
            match posture {
                Posture::Gentle => {
                    let k = (0.42 + (size / 40.0).min(0.3)) * speech * loyal::PATIENCE;
                    vil.hearts[realm as usize] += k;
                    vil.hearts[own] = (vil.hearts[own] - k * 0.45).max(0.0);
                }
                Posture::Firm => {
                    if might > guard {
                        vil.hearts[realm as usize] += speech * loyal::PATIENCE;
                        vil.hearts[own] = (vil.hearts[own] - 1.5 * speech * loyal::PATIENCE).max(0.0);
                    } else {
                        let n = vil.name.clone();
                        self.host_mut(id).unwrap().order = Order::Hold;
                        self.note(id, format!("{n} laughed at our numbers."));
                        return;
                    }
                }
                Posture::Fierce => {
                    if !self.hosts.iter().any(|m| m.militia == Some(v as u16)) {
                        self.rise(v, id);
                    }
                    return;
                }
            }
            let vil = &self.villages[v];
            let (mine, theirs) = (vil.hearts[realm as usize], vil.hearts[own]);
            if mine > 45.0 && mine > theirs + 5.0 {
                self.learn(cap, Knack::Speech, 0.06);
                self.change_hands(v, realm, cap, if posture == Posture::Gentle { "gladly joined" } else { "yielded to" });
                if let Some(h) = self.host_mut(id) {
                    h.order = Order::Hold;
                }
            }
        }
        // Meeting an enemy.
        if let Order::Attack(t) = order {
            match self.host(t).map(|e| e.pos) {
                None => {
                    self.host_mut(id).unwrap().order = Order::Hold;
                    if militia.is_some() {
                        return self.disband(id);
                    }
                }
                Some(e) => {
                    if (e - pos).length() < 11.0 {
                        for x in [id, t] {
                            let h = self.host_mut(x).unwrap();
                            if !h.fighting {
                                h.fighting = true;
                                h.strength0 = h.size();
                                h.path.clear();
                            }
                        }
                        self.host_mut(t).unwrap().order = Order::Attack(id);
                    } else if (e - pos).length() < 30.0 && !self.host(id).unwrap().fighting && !self.host(id).unwrap().siege {
                        self.volley(id, t);
                        if self.host(t).is_some_and(|h| h.order != Order::Attack(id)) {
                            self.volley(t, id);
                        }
                        if (self.ticks / 20) % 4 == 0 {
                            self.order(id, Order::Attack(t));
                        }
                    } else if !self.host(id).unwrap().fighting && (self.ticks / 20) % 4 == 0 {
                        self.order(id, Order::Attack(t));
                    }
                }
            }
        }
        if militia.is_some() && !self.host(id).is_some_and(|h| matches!(h.order, Order::Attack(_))) {
            return self.disband(id);
        }
        if self.stand_off(id) {
            return;
        }
        if realm != PLAYER && militia.is_none() {
            // A lord without a single village has nobody left to march for.
            if self.holdings(realm) == 0 && !marching && self.host(id).is_some_and(|h| !h.fighting && h.order == Order::Hold) {
                let (n, lord) = (self.p(cap).full(), REALM_NAMES[realm as usize]);
                self.tell(What::Rule, pos, Some(cap), PLAYER, format!("{lord} has no village left. {n} has laid down the banner, and the host has gone home."));
                return self.disband(id);
            }
            if self.temper() != Rivals::Contested {
                self.rival(id);
            }
        }
    }

    /// Rival hosts in one village do not share the fire. They face each other until one backs down
    /// or loses patience. Returns whether that is what this host is busy with.
    fn stand_off(&mut self, id: u32) -> bool {
        let me = self.host(id).unwrap();
        let v = if me.camped() { self.villages.iter().position(|v| (v.c - me.pos).length() < TOWN) } else { None };
        let foe = v.and_then(|v| {
            let c = self.villages[v].c;
            let there = |h: &&Host| h.realm != me.realm && h.camped() && (h.pos - c).length() < TOWN;
            // Keep to the one already faced, if still there.
            self.hosts.iter().filter(there).max_by_key(|h| (me.facing.is_some_and(|f| f.0 == h.id), h.size()))
        });
        let (Some(v), Some(foe)) = (v, foe) else {
            let h = self.host_mut(id).unwrap();
            h.facing = None;
            // The way is clear again.
            if let Some(o) = h.bound.take().filter(|_| h.order == Order::Hold && h.path.is_empty() && !h.fighting) {
                self.order(id, o);
            }
            return false;
        };
        let t = me.facing.filter(|f| f.0 == foe.id).map_or(0.0, |f| f.1) + 1.0;
        // Friends in the same village stand together.
        let c = self.villages[v].c;
        let side = |r: u8| self.hosts.iter().filter(|h| h.realm == r && h.camped() && (h.pos - c).length() < TOWN).map(|h| self.might(h)).sum::<f32>();
        let (mine, theirs) = (side(me.realm), side(foe.realm));
        let (stronger, weaker) = (mine >= theirs * 1.5, theirs >= mine * 1.5);
        let owner = self.villages[v].realm;
        // Where the village belongs to neither, whoever came last is the visitor.
        let visitor = owner != me.realm && (owner == foe.realm || (me.halted, foe.id) < (foe.halted, me.id));
        let pressed = foe.realm == PLAYER && foe.posture != Posture::Gentle;
        let attack = if me.realm == PLAYER {
            match me.posture {
                Posture::Gentle => false,
                Posture::Firm => t >= 25.0 && mine >= theirs,
                Posture::Fierce => t >= 2.0,
            }
        } else {
            self.temper() == Rivals::Contested && stronger && t >= 8.0
        };
        let leave = (weaker && t >= if pressed { 3.0 } else { 20.0 }) || (visitor && !stronger && t >= 40.0) || (visitor && t >= 120.0);
        let (foe_id, foe_cap, foe_realm, first) = (foe.id, foe.captain, foe.realm, me.facing.is_none() && foe.facing.is_none());
        let (realm, cap, pos) = (me.realm, me.captain, me.pos);
        let (n, fnm, vn) = (self.p(cap).full(), self.p(foe_cap).full(), self.villages[v].name.clone());
        let to = if realm == PLAYER || foe_realm == PLAYER { PLAYER } else { realm };
        let day = self.day;
        self.host_mut(id).unwrap().facing = Some((foe_id, t));
        if first {
            let (me, foe) = (self.host(id).unwrap().bound.is_some(), self.host(foe_id).unwrap().bound.is_some());
            let text = match (me, foe) {
                (true, false) => format!("{fnm} bars the way through {vn} to {n}."),
                (false, true) => format!("{n} bars the way through {vn} to {fnm}."),
                _ => format!("{n} and {fnm} have drawn up their hosts across the green in {vn}."),
            };
            self.tell(What::Clash, pos, Some(foe_cap), to, text);
        }
        if attack {
            self.tell(What::Clash, pos, Some(cap), to, format!("{n} has lost patience and attacks {fnm} in {vn}."));
            self.order(id, Order::Attack(foe_id));
            return true;
        }
        if leave {
            let home = (0..self.villages.len()).filter(|&o| o != v && self.villages[o].realm == realm && self.world.connected(pos, self.villages[o].c)).min_by(|&a, &b| (self.villages[a].c - pos).length().total_cmp(&(self.villages[b].c - pos).length()));
            if let Some(o) = home {
                self.order(id, Order::Village(o as u16, Deed::Visit));
                let h = self.host_mut(id).unwrap();
                if !h.path.is_empty() {
                    h.facing = None;
                    h.yields = true;
                    h.think = h.think.max(150.0);
                    self.tell(What::Clash, pos, Some(cap), to, format!("{n} has backed down and left {vn} to {fnm}."));
                    self.pm(cap).remember(day, format!("Backed down before {fnm} in {vn}."));
                    self.pm(cap).mood = (self.p(cap).mood - 8.0).max(5.0);
                    return true;
                }
            } else if realm != PLAYER && self.holdings(realm) == 0 {
                return false; // nowhere left to go: they lay down the banner instead
            }
        }
        true
    }

    /// Villagers take up arms against a fierce host.
    fn rise(&mut self, v: usize, foe: u32) {
        let n = self.defenders(v).ceil() as usize;
        let own = self.villages[v].realm;
        let day = self.day;
        let lead = self.villages[v].folk.iter().copied().filter(|&p| self.p(p).host.is_none() && (18.0..56.0).contains(&self.p(p).age(day))).max_by(|&a, &b| self.p(a).skill.total_cmp(&self.p(b).skill));
        let (Some(lead), true) = (lead, n > 1) else {
            let cap = self.host(foe).unwrap().captain;
            let r = self.host(foe).unwrap().realm;
            return self.change_hands(v, r, cap, "was seized by");
        };
        let h = self.new_host(own, lead);
        self.host_mut(h).unwrap().militia = Some(v as u16);
        self.muster_militia(h, v, n);
        let (c, name) = (self.villages[v].c, self.villages[v].name.clone());
        self.host_mut(h).unwrap().pos = c;
        self.host_mut(h).unwrap().order = Order::Attack(foe);
        let fr = self.host(foe).unwrap().realm;
        let gear: Vec<Make> = self.host(h).unwrap().members.iter().filter_map(|&p| self.gear(p)).collect();
        let with = if gear.is_empty() { String::new() } else { format!(", with {} from the smithy", craft::listed(&gear)) };
        self.tell(What::Clash, c, Some(lead), if own == PLAYER { own } else { fr }, format!("The people of {name} have taken up arms{with}."));
    }

    fn muster_militia(&mut self, h: u32, v: usize, n: usize) {
        let day = self.day;
        let c: Vec<Pid> = self.villages[v].folk.iter().copied().filter(|&p| self.p(p).host.is_none() && (16.0..56.0).contains(&self.p(p).age(day)) && !self.p(p).is(Trait::Timid)).take(n).collect();
        for p in c {
            self.enlist(h, p);
        }
        for p in self.host(h).unwrap().members.clone() {
            let m = self.take_weapon(v, false);
            self.set_gear(p, m);
        }
        let hm = self.host_mut(h).unwrap();
        hm.strength0 = hm.size();
    }

    fn fight(&mut self, id: u32) {
        let h = self.host(id).unwrap();
        let Order::Attack(foe) = h.order else {
            self.host_mut(id).unwrap().fighting = false;
            return;
        };
        let Some(e) = self.host(foe) else {
            let hm = self.host_mut(id).unwrap();
            hm.fighting = false;
            hm.order = Order::Hold;
            return;
        };
        // A captain with followers left stands behind them, and is only struck by those who get that far.
        let (safe, theirs) = (self.shielded(h), self.shielded(e).then_some(e.captain));
        let enemies: Vec<(Pid, Vec2)> = e.members.iter().chain([&e.captain]).map(|&m| (m, self.p(m).pos)).collect();
        let ours: Vec<Pid> = h.members.iter().copied().chain([h.captain]).collect();
        let cap = h.captain;
        let mid = |l: &[Pid]| l.iter().map(|&m| self.p(m).pos).sum::<Vec2>() / l.len().max(1) as f32;
        let (us, them) = (mid(&h.members), mid(if e.members.is_empty() { std::slice::from_ref(&e.captain) } else { &e.members }));
        let away = (us - them).normalize_or((self.p(cap).pos - them).normalize_or(Vec2::X));
        // As far back as there is room for.
        let post = [8.0, 6.0, 4.0, 2.0].into_iter().map(|k| us + away * k).find(|&p| self.world.walkable(p)).unwrap_or(us);
        let fierce = h.posture == Posture::Fierce || e.posture == Posture::Fierce;
        let trained = (if h.militia.is_some() { 0.8 } else { 1.1 }) * (1.0 + 0.3 * self.knack(cap, Knack::Battle));
        let mut hits = vec![];
        for &m in &ours {
            let p = self.p(m);
            let far = |a: &(Pid, Vec2)| (a.1 - p.pos).length() + if theirs == Some(a.0) { 7.0 } else { 0.0 };
            let Some(&(t, tp)) = enemies.iter().min_by(|a, b| far(a).total_cmp(&far(b))) else { break };
            let d = tp - p.pos;
            let l = d.length();
            let brave = if p.is(Trait::Brave) { 1.25 } else { 1.0 };
            // The captain makes for the place behind the line, but in a wide arc round any enemy.
            let retreat = Some(post - p.pos).filter(|d| m == cap && safe && (d.length() > 0.8 || l < 7.0)).map(|to| {
                let dir = to.normalize_or_zero() - d.normalize_or_zero() * ((8.0 - l) * 0.4).max(0.0);
                let step = |dir: Vec2| p.pos + dir.normalize_or_zero() * 3.2 * DT;
                [dir, -d, dir.perp(), -dir.perp()].into_iter().map(step).find(|&n| self.world.walkable(n)).unwrap_or(p.pos)
            });
            let swing = (self.ticks + m as u64 * 7) % 24 == 0;
            let arms = self.gear(m).map(|g| g.spec());
            let bow = arms.as_ref().and_then(|a| a.shot).filter(|s| l > 3.0 && l < s.spec().range);
            let harm = arms.map_or(1.0, |a| a.harm);
            let q = self.pm(m);
            q.task.kind = Kind::Fight;
            q.yaw = turn(q.yaw, d.x.atan2(d.y), DT * 9.0);
            if m == cap && safe {
                q.pos = retreat.unwrap_or(q.pos);
            } else if bow.is_none() && l > 1.25 {
                q.pos += d / l * 2.6 * DT;
            }
            if let Some(s) = bow {
                if (self.ticks + m as u64 * 7) % 50 == 0 {
                    self.loose(m, 1.3, s, t, fierce);
                }
            } else if l <= 1.25 && swing {
                hits.push((t, self.rng.range(4.0, 17.0) * trained * brave * harm));
            }
        }
        let at = self.host(id).unwrap().pos;
        if self.ticks % 20 == 0 {
            self.learn(cap, Knack::Battle, 0.002);
        }
        for (t, dmg) in hits {
            if self.p(t).host == Some(foe) {
                self.hurt(t, dmg, fierce);
            }
        }
        let Some(e) = self.host(foe) else { return self.after_fight(id, None, at) };
        if e.size() * 5 < e.strength0 * 2 || e.size() <= 2 {
            self.after_fight(id, Some(foe), at);
        }
    }

    fn after_fight(&mut self, id: u32, loser: Option<u32>, at: Vec2) {
        let Some(h) = self.host(id) else { return };
        let (realm, cap, mine) = (h.realm, h.captain, h.militia);
        let lost_v = loser.and_then(|l| self.host(l)).and_then(|l| l.militia);
        let cn = self.p(cap).full();
        for m in self.host(id).unwrap().members.clone().into_iter().chain([cap]) {
            self.pm(m).task.kind = Kind::March;
        }
        let hm = self.host_mut(id).unwrap();
        hm.fighting = false;
        hm.order = Order::Hold;
        hm.path.clear();
        hm.trail.clear();
        hm.trail.push_front(at);
        if let Some(l) = loser.and_then(|l| self.host(l)) {
            let (lr, lid, ln) = (l.realm, l.id, self.p(l.captain).full());
            let to = if lr == PLAYER || realm == PLAYER { PLAYER } else { realm };
            self.tell(What::Clash, at, Some(cap), to, format!("{cn} drove off {ln}."));
            let beaten = self.host(lid).unwrap().captain;
            self.learn(cap, Knack::Battle, 0.09);
            self.learn(beaten, Knack::Battle, 0.04);
            self.disband(lid);
        }
        if let Some(v) = lost_v {
            self.change_hands(v as usize, realm, cap, "was taken by");
        }
        if mine.is_some() {
            self.disband(id);
        }
    }

    // ----------------------------------------------------------------- rivals
    /// Neighbourly lords live from day to day and only court free villages. For the others see lords.rs.
    fn rival(&mut self, id: u32) {
        let h = self.host_mut(id).unwrap();
        h.think -= 1.0;
        if h.think > 0.0 || h.fighting || !h.path.is_empty() || !matches!(h.order, Order::Hold) {
            return;
        }
        h.think = 240.0;
        let (realm, pos, size, food) = (h.realm, h.pos, h.size(), h.food);
        self.host_mut(id).unwrap().think += self.rng.range(0.0, 140.0);
        let near = |s: &Self, f: &dyn Fn(usize) -> bool| {
            (0..s.villages.len()).filter(|&v| f(v) && s.world.connected(pos, s.villages[v].c)).min_by(|&a, &b| (s.villages[a].c - pos).length().total_cmp(&(s.villages[b].c - pos).length()))
        };
        let home = near(self, &|v| self.villages[v].realm == realm);
        self.host_mut(id).unwrap().posture = Posture::Gentle;
        if size < 9 {
            if let Some(v) = home {
                return self.order(id, Order::Village(v as u16, Deed::Muster));
            }
        }
        if food < size as f32 * 3.0 {
            if let Some(v) = home {
                return self.order(id, Order::Village(v as u16, Deed::Provision));
            }
        }
        if self.captains(realm) < self.captain_limit(realm).min(3) && self.rng.chance(0.3) {
            if let Some(v) = home {
                if let Some(n) = self.raise_captain(v, realm) {
                    self.muster(n, v, 6);
                }
            }
        }
        let most = self.villages.len() * 2 / 7;
        if self.holdings(realm) >= most || self.rng.chance(0.55) {
            // Content for now: ride the bounds.
            if let Some(v) = home {
                self.order(id, Order::Village(v as u16, Deed::Visit));
            }
            return;
        }
        let goal = near(self, &|v| self.villages[v].realm == 0);
        if let Some(v) = goal {
            self.order(id, Order::Village(v as u16, Deed::WinOver));
        }
    }
}
