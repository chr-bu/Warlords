//! What the player gets to see of the other lords' hosts, and the spies who see more.
use super::*;

/// Land belongs to the nearest village, this far out.
const BORDER: f32 = 150.0;
/// How far a host of one's own, and a spy, can see.
const LOOKOUT: f32 = 75.0;
const EARSHOT: f32 = 50.0;
/// What it takes to equip a spy, and how many one can have.
pub const FEE: f32 = 40.0;
pub const SPIES: usize = 2;

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Post { Village(u16), Host(u32), Home }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Spy {
    pub id: Pid,
    pub post: Post,
    pub there: bool, // has got to where they were sent
    pub craft: f32,  // from 0 to 1; the better, the harder to find out
}

/// Where a host was seen last.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Glimpse {
    pub host: u32,
    pub realm: u8,
    pub pos: Vec2,
    pub day: f32,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Watch {
    pub spies: Vec<Spy>,
    pub seen: Vec<Glimpse>,
    /// What those who have come home again know about the work.
    pub veterans: std::collections::BTreeMap<Pid, f32>,
}

impl Sim {
    /// There is only fog where there are rivals, and it lifts when there is peace.
    pub fn foggy(&self) -> bool {
        self.temper() == Rivals::Contested
    }
    /// Is there anybody of ours who can see what goes on here?
    pub fn in_sight(&self, p: Vec2) -> bool {
        if !self.foggy() {
            return true;
        }
        let near = self.villages.iter().map(|v| ((v.c - p).length_squared(), v.realm)).min_by(|a, b| a.0.total_cmp(&b.0));
        near.is_some_and(|(d, r)| r == PLAYER && d < BORDER * BORDER)
            || self.hosts.iter().any(|h| h.realm == PLAYER && (h.pos - p).length_squared() < LOOKOUT * LOOKOUT)
            || self.watch.spies.iter().any(|s| (self.p(s.id).pos - p).length_squared() < EARSHOT * EARSHOT)
    }
    pub fn sees_host(&self, h: &Host) -> bool {
        h.realm == PLAYER || self.in_sight(h.pos)
    }
    /// The hosts nobody of ours can see.
    pub fn unseen(&self) -> Vec<u32> {
        if !self.foggy() { vec![] } else { self.hosts.iter().filter(|h| !self.sees_host(h)).map(|h| h.id).collect() }
    }
    /// Somebody away with a host that is out of sight.
    pub fn out_of_sight(&self, id: Pid) -> bool {
        self.p(id).host.and_then(|h| self.host(h)).is_some_and(|h| !self.sees_host(h))
    }
    pub fn spy(&self, id: Pid) -> Option<&Spy> {
        self.watch.spies.iter().find(|s| s.id == id)
    }
    /// News of a host, which is no news to us when nobody of ours was there.
    pub(super) fn tell_host(&mut self, at: Vec2, who: Option<Pid>, realm: u8, text: String) {
        if realm == PLAYER || self.in_sight(at) {
            self.tell(What::Rule, at, who, realm, text);
        }
    }
    /// Is a spy of ours among them, who hears what they are up to?
    pub fn overheard(&self, h: u32) -> bool {
        !self.foggy() || self.host(h).is_some_and(|h| h.realm == PLAYER) || self.watch.spies.iter().any(|s| s.there && s.post == Post::Host(h))
    }

    /// The village that would send a spy to this one, or why none can.
    pub fn spymaster(&self, to: usize) -> Result<usize, &'static str> {
        if self.watch.spies.len() >= SPIES {
            return Err("You have as many spies as you can keep track of.");
        }
        let c = self.villages[to].c;
        let ours = |v: &usize| self.villages[*v].realm == PLAYER && self.loyal(*v) && self.world.connected(self.villages[*v].c, c);
        let near = |l: Vec<usize>| l.into_iter().min_by(|&a, &b| (self.villages[a].c - c).length().total_cmp(&(self.villages[b].c - c).length()));
        if !(0..self.villages.len()).any(|v| ours(&v)) {
            return Err("No village is loyal enough to send somebody.");
        }
        near((0..self.villages.len()).filter(|v| ours(v) && self.villages[*v].wares >= FEE && self.recruit(*v).is_some()).collect()).ok_or("No loyal village has the wares to equip a spy.")
    }
    fn recruit(&self, v: usize) -> Option<Pid> {
        let worth = |i: Pid| {
            let p = self.p(i);
            let t = |t: Trait, k: f32| if p.is(t) { k } else { 0.0 };
            self.watch.veterans.get(&i).map_or(0.0, |k| 4.0 + k * 6.0) + p.skill * 2.0 + t(Trait::Curious, 1.5) + t(Trait::Quiet, 1.0) + t(Trait::Brave, 0.7) - t(Trait::Timid, 2.0)
                - p.children.iter().filter(|&&c| self.p(c).dead.is_none() && self.p(c).age(self.day) < 12.0).count() as f32
        };
        self.villages[v].folk.iter().copied().filter(|&i| {
            let p = self.p(i);
            (18.0..55.0).contains(&p.age(self.day)) && p.host.is_none() && !p.afloat && p.health > 70.0 && !matches!(p.job, Job::Keeper | Job::Shepherd) && !self.waits(i) && self.spy(i).is_none() && !self.market.carts.contains_key(&i)
        }).max_by(|&a, &b| worth(a).total_cmp(&worth(b)))
    }
    pub fn send_spy(&mut self, to: usize) -> Option<Pid> {
        if !self.foggy() {
            return None;
        }
        let from = self.spymaster(to).ok()?;
        let id = self.recruit(from)?;
        self.villages[from].wares -= FEE;
        let craft = self.watch.veterans.get(&id).copied().unwrap_or(0.25 * self.p(id).skill);
        self.watch.spies.push(Spy { id, post: Post::Village(to as u16), there: false, craft });
        let (n, a, b, at, day) = (self.p(id).full(), self.villages[from].name.clone(), self.villages[to].name.clone(), self.villages[from].c, self.day);
        self.pm(id).remember(day, format!("Set out for {b}, dressed as a trader."));
        self.pm(id).carry = Item::Cart;
        self.tell(What::Rule, at, Some(id), PLAYER, format!("{n} of {a} is on the way to {b}, dressed as a trader."));
        self.spy_step(id);
        Some(id)
    }
    /// Another village, a host to join, or home.
    pub fn post_spy(&mut self, id: Pid, post: Post) {
        let Some(s) = self.watch.spies.iter_mut().find(|s| s.id == id) else { return };
        (s.post, s.there) = (post, false);
        self.pm(id).path.clear();
        self.spy_step(id);
    }
    /// Hosts of others that this spy could join.
    pub fn within_reach(&self, id: Pid) -> Vec<u32> {
        let at = self.p(id).pos;
        self.hosts.iter().filter(|h| h.realm != PLAYER && h.militia.is_none() && (h.pos - at).length() < EARSHOT).map(|h| h.id).collect()
    }

    /// What a spy does next, in place of a villager's day.
    pub(super) fn spy_step(&mut self, id: Pid) {
        let Some(s) = self.spy(id).cloned() else { return };
        let me = self.p(id).pos;
        let day = self.day;
        self.pm(id).ate = day as u32 + 1;
        let (to, stay, r) = match s.post {
            Post::Village(v) => {
                let c = self.villages[v as usize].c;
                if (me - c).length() < 18.0 {
                    if !s.there {
                        self.spy_there(id);
                    }
                    let to = self.around(c, 4.0, 14.0);
                    (to, self.rng.range(6.0, 18.0), v as u32)
                } else {
                    (self.around(c, 5.0, 12.0), 4.0, v as u32)
                }
            }
            Post::Host(h) => match self.host(h).map(|h| (h.pos, h.path.is_empty())) {
                Some((c, still)) => {
                    let d = (me - c).length();
                    if d < 16.0 && !s.there {
                        self.spy_there(id);
                    }
                    let to = if still && d < 14.0 { self.around(c, 5.0, 10.0) } else { c + (me - c).normalize_or(Vec2::X) * 6.0 };
                    (if self.world.walkable(to) { to } else { c }, if still { 6.0 } else { 0.4 }, 0)
                }
                None => {
                    // The host is no more. Go where there are people.
                    let v = (0..self.villages.len()).min_by(|&a, &b| (self.villages[a].c - me).length().total_cmp(&(self.villages[b].c - me).length())).unwrap();
                    let (n, vn) = (self.p(id).full(), self.villages[v].name.clone());
                    self.tell(What::Rule, me, Some(id), PLAYER, format!("{n} reports that the host has broken up, and will wait in {vn}."));
                    return self.post_spy(id, Post::Village(v as u16));
                }
            },
            Post::Home => {
                let door = self.buildings[self.p(id).home as usize].door();
                if (me - door).length() < 4.0 {
                    self.watch.spies.retain(|x| x.id != id);
                    self.watch.veterans.insert(id, s.craft);
                    let p = self.pm(id);
                    p.carry = Item::None;
                    p.task = Task { kind: Kind::Idle, doing: true, t: 1.0, r: 0 };
                    p.remember(day, "Came home, and said little about where from.");
                    let n = self.p(id).full();
                    return self.tell(What::Rule, me, Some(id), PLAYER, format!("{n} is safely home again."));
                }
                (door, 1.0, 0)
            }
        };
        self.go(id, Kind::Spy, to, stay, r);
    }
    fn spy_there(&mut self, id: Pid) {
        let Some(s) = self.watch.spies.iter_mut().find(|s| s.id == id) else { return };
        s.there = true;
        let post = s.post;
        self.pm(id).carry = Item::None;
        let (n, at) = (self.p(id).full(), self.p(id).pos);
        let t = match post {
            Post::Village(v) => {
                let l = self.within_reach(id).len();
                format!("{n} has reached {}, and sees {}.", self.villages[v as usize].name, match l { 0 => "no hosts there".into(), 1 => "one host".into(), l => format!("{l} hosts") })
            }
            Post::Host(h) => format!("{n} has slipped in among the people of {}.", self.host(h).map_or("a captain".into(), |h| self.p(h.captain).full())),
            Post::Home => return,
        };
        self.tell(What::Rule, at, Some(id), PLAYER, t);
    }

    /// Now and then, what is in sight and what was.
    pub(super) fn tick_watch(&mut self) {
        if self.ticks % 20 != 0 {
            return;
        }
        if !self.foggy() {
            self.watch.seen.clear();
            for id in self.watch.spies.iter().filter(|s| s.post != Post::Home).map(|s| s.id).collect::<Vec<_>>() {
                self.post_spy(id, Post::Home);
            }
            return;
        }
        let day = self.day;
        let mut seen = std::mem::take(&mut self.watch.seen);
        for h in self.hosts.iter().filter(|h| h.realm != PLAYER && h.militia.is_none() && self.in_sight(h.pos)) {
            seen.retain(|g| g.host != h.id);
            seen.push(Glimpse { host: h.id, realm: h.realm, pos: h.pos, day });
        }
        // Forgotten after a day, or when somebody of ours goes to the very place and they are gone.
        let ours: Vec<Vec2> = self.hosts.iter().filter(|h| h.realm == PLAYER).map(|h| h.pos).chain(self.watch.spies.iter().map(|s| self.p(s.id).pos)).collect();
        seen.retain(|g| g.day == day || (day - g.day < 1.0 && !ours.iter().any(|o| (*o - g.pos).length() < 25.0)));
        self.watch.seen = seen;
        // Nobody can chase what they do not see: on to where it was last.
        for i in 0..self.hosts.len() {
            let h = &self.hosts[i];
            let Order::Attack(o) = h.order else { continue };
            if h.realm != PLAYER || h.fighting || self.host(o).is_none_or(|o| self.sees_host(o)) {
                continue;
            }
            let (id, foe) = (h.id, self.host(o).map(|o| self.p(o.captain).name.clone()).unwrap());
            match self.watch.seen.iter().find(|g| g.host == o).map(|g| g.pos) {
                Some(p) => self.order(id, Order::Go(p)),
                None => self.order(id, Order::Hold),
            }
            self.note(id, format!("Lost sight of {foe}."));
        }
    }
    /// Once a day: the longer they are at it the better they get, unless somebody sees through them.
    pub fn watch_day(&mut self) {
        for s in self.watch.spies.clone() {
            if !s.there || s.post == Post::Home {
                continue;
            }
            let risk = match s.post {
                Post::Host(_) => 0.09,
                Post::Village(v) if self.villages[v as usize].realm > PLAYER => 0.04,
                _ => 0.0,
            } * (1.0 - 0.7 * s.craft);
            if self.rng.chance(risk) {
                let (n, at) = (self.p(s.id).full(), self.p(s.id).pos);
                let place = match s.post {
                    Post::Village(v) => format!("in {}", self.villages[v as usize].name),
                    Post::Host(h) => self.host(h).map_or("abroad".into(), |h| format!("in {}'s host", self.p(h.captain).name)),
                    Post::Home => String::new(),
                };
                self.tell(What::Clash, at, Some(s.id), PLAYER, format!("{n} was found out {place}, and will not be coming home."));
                self.die(s.id, "caught as a spy");
            } else if let Some(x) = self.watch.spies.iter_mut().find(|x| x.id == s.id) {
                x.craft += (1.0 - x.craft) * 0.07;
            }
        }
    }
    pub(super) fn spying(&self, id: Pid) -> String {
        let Some(s) = self.spy(id) else { return "Keeping their eyes open.".into() };
        match (s.post, s.there) {
            (Post::Village(v), false) => format!("On the road to {}, dressed as a trader.", self.villages[v as usize].name),
            (Post::Village(v), true) => format!("Keeping their eyes open in {}.", self.villages[v as usize].name),
            (Post::Host(h), there) => {
                let n = self.host(h).map_or("a captain".into(), |h| self.p(h.captain).name.clone());
                if there { format!("Going about with {n}'s host, and listening.") } else { format!("Catching up with {n}'s host.") }
            }
            (Post::Home, _) => "On the way home, and in a hurry.".into(),
        }
    }
}
