//! What captains learn by doing, and what it is worth.
use super::*;

/// What a captain can become good at. New ones go last, so that older saves still load.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Knack { Speech, Battle, March, Works }

pub struct KnackSpec {
    pub name: &'static str,
    pub who: &'static str,  // what somebody good at it is called
    pub tip: &'static str,
}

impl Knack {
    pub const ALL: [Knack; 4] = [Knack::Speech, Knack::Battle, Knack::March, Knack::Works];
    pub fn spec(self) -> KnackSpec {
        match self {
            Knack::Speech => KnackSpec { name: "Speech", who: "speaker", tip: "Wins villages over faster. Learned by winning them, gently or firmly." },
            Knack::Battle => KnackSpec { name: "Battle", who: "fighter", tip: "The host strikes harder and counts for more. Learned by fighting, most of all by winning." },
            Knack::March => KnackSpec { name: "Marching", who: "pathfinder", tip: "The host walks faster and eats less on the way. Learned on the road." },
            Knack::Works => KnackSpec { name: "Building", who: "builder", tip: "Walls and houses rise faster in a village of yours where this captain rests. Learned by being there while people build." },
        }
    }
}

/// What a quarter, a half and three quarters of all there is to learn is called.
const RANKS: [&str; 3] = ["practised", "seasoned", "renowned"];
fn rank(v: f32) -> usize {
    ((v * 4.0) as usize).min(3)
}
pub fn rank_name(v: f32) -> &'static str {
    match rank(v) {
        0 => "new to it",
        r => RANKS[r - 1],
    }
}

/// With this many followers left, the captain directs the fight from behind them.
pub(super) const SHIELD: usize = 2;

impl Sim {
    /// From 0 to 1.
    pub fn knack(&self, id: Pid, k: Knack) -> f32 {
        self.skills.get(&id).and_then(|s| s.get(k as usize)).copied().unwrap_or(0.0)
    }
    pub(super) fn experience(&self, id: Pid) -> f32 {
        self.skills.get(&id).map_or(0.0, |s| s.iter().sum())
    }
    /// The more somebody knows, the less there is left to learn.
    pub fn learn(&mut self, id: Pid, k: Knack, share: f32) {
        // The other lords fight all the time. Learning as fast as yours, their captains would soon be out of reach.
        let share = if self.realm_of(id) == PLAYER { share } else { share * 0.5 };
        let s = self.skills.entry(id).or_default();
        if s.len() <= k as usize {
            s.resize(k as usize + 1, 0.0);
        }
        let was = s[k as usize];
        let now = was + (1.0 - was) * share.clamp(0.0, 1.0);
        s[k as usize] = now;
        if rank(now) == rank(was) || !self.p(id).captain {
            return;
        }
        let (r, who, day) = (rank_name(now), k.spec().who, self.day);
        self.pm(id).remember(day, format!("Became a {r} {who}."));
        if self.realm_of(id) == PLAYER {
            let (n, at) = (self.p(id).full(), self.p(id).pos);
            self.tell(What::Rule, at, Some(id), PLAYER, format!("{n} has become a {r} {who}."));
        }
    }
    pub(super) fn pace(&self, captain: Pid) -> f32 {
        1.0 + 0.35 * self.knack(captain, Knack::March)
    }
    /// How much faster people build with a captain of their own resting in the village.
    pub fn oversight(&self, v: usize) -> f32 {
        let vil = &self.villages[v];
        let there = self.hosts.iter().filter(|h| h.realm == vil.realm && h.militia.is_none() && h.path.is_empty() && !h.fighting && (h.pos - vil.c).length() < 24.0);
        there.map(|h| 1.25 + 0.75 * self.knack(h.captain, Knack::Works)).fold(1.0, f32::max)
    }
    /// Is there anything being built that a captain could look after?
    pub(super) fn building_site(&self, v: usize) -> bool {
        let t = self.town(v);
        (t.guard && t.wall.as_ref().is_some_and(|w| !w.whole() || w.gate < 1.0)) || self.villages[v].buildings.iter().any(|&b| self.buildings[b as usize].built < 1.0)
    }
    /// Followers who can stand between the captain and the enemy.
    pub(super) fn shielded(&self, h: &Host) -> bool {
        h.members.len() >= SHIELD
    }
    /// Those of a host that can be aimed at. The captain is out of reach behind the others.
    pub(super) fn marks(&self, h: &Host) -> Vec<Pid> {
        h.members.iter().copied().chain(Some(h.captain).filter(|_| !self.shielded(h))).collect()
    }

    /// What somebody is renowned for: "fighter and pathfinder".
    pub fn renown(&self, id: Pid) -> Option<String> {
        let l: Vec<&str> = Knack::ALL.into_iter().filter(|&k| rank(self.knack(id, k)) == RANKS.len()).map(|k| k.spec().who).collect();
        match l.split_last() {
            None => None,
            Some((last, [])) => Some(last.to_string()),
            Some((last, rest)) => Some(format!("{} and {last}", rest.join(", "))),
        }
    }
    /// A renowned captain has fallen: the people at home set up a stone, near the green if there is room.
    pub(super) fn honour(&mut self, id: Pid, realm: u8) {
        let Some(what) = self.renown(id) else { return };
        let v = self.p(id).village as usize;
        let half = BKind::Monument.half();
        let Some((p, d)) = self.plot(v, half, 9.5, 20.0, 2.5, true).or_else(|| self.plot(v, half, 18.0, 45.0, 3.5, true)) else { return };
        let b = self.put(v, BKind::Monument, p, d, 0.02);
        self.buildings[b as usize].folk = vec![id];
        let (n, vn) = (self.p(id).full(), self.villages[v].name.clone());
        let to = if realm == PLAYER { PLAYER } else { self.villages[v].realm };
        self.tell(What::Work, p, Some(id), to, format!("{vn} mourns {n}, the renowned {what}, and will raise a monument."));
    }
    pub(super) fn unveil(&mut self, b: u32) {
        let (v, p) = (self.buildings[b as usize].village as usize, self.buildings[b as usize].p);
        let Some(&id) = self.buildings[b as usize].folk.first() else { return };
        let (n, vn, realm, day) = (self.p(id).full(), self.villages[v].name.clone(), self.villages[v].realm, self.day);
        let q = self.p(id);
        let kin: Vec<Pid> = q.children.iter().copied().chain(q.parents.into_iter().flatten()).chain(self.villages[v].folk.iter().copied().filter(|&o| self.p(o).bonds.iter().any(|b| b.0 == id && b.1 > 18.0))).collect();
        for k in kin {
            if self.p(k).dead.is_none() && self.p(k).log.last().is_none_or(|l| !l.1.starts_with("Saw the monument")) {
                let k = self.pm(k);
                k.mood = (k.mood + 12.0).min(100.0);
                k.remember(day, format!("Saw the monument to {n} finished."));
            }
        }
        self.tell(What::Work, p, Some(id), realm, format!("The monument to {n} stands in {vn}."));
    }
}
