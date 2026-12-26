//! The slow side of winning a land: hearts take days, and what was taken by force stays sullen for long.
use super::*;

/// How much of a heart is won in a second, against what the postures would do in a hurry.
pub(super) const PATIENCE: f32 = 0.115;
/// From here on a village is fully with its lord: it sends followers and counts towards new captains.
pub const LOYAL: f32 = 50.0;
/// Below this it is sullen, and may throw its lord out when no host is there to prevent it.
pub const SULLEN: f32 = 33.0;

impl Sim {
    /// What a village feels for the lord it belongs to.
    pub fn loyalty(&self, v: usize) -> f32 {
        self.villages[v].hearts[self.villages[v].realm as usize]
    }
    pub fn loyal(&self, v: usize) -> bool {
        self.loyalty(v) >= LOYAL
    }
    /// How far a realm has come in winning a village over, from 0 to 1.
    pub fn courtship(&self, v: usize, realm: u8) -> f32 {
        let h = &self.villages[v].hearts;
        let (mine, theirs) = (h[realm as usize], h[self.villages[v].realm as usize]);
        (mine / 45.0).min(mine / (theirs + 5.0)).clamp(0.0, 1.0)
    }
    /// A host of the village's own lord that rests there.
    pub(super) fn keeper_host(&self, v: usize) -> Option<&Host> {
        let vil = &self.villages[v];
        self.hosts.iter().filter(|h| h.realm == vil.realm && h.militia.is_none() && h.path.is_empty() && (h.pos - vil.c).length() < 24.0).max_by(|a, b| self.knack(a.captain, Knack::Speech).total_cmp(&self.knack(b.captain, Knack::Speech)))
    }
    /// Once a day: a captain who stays wins hearts, and a sullen village left to itself may rise.
    pub fn loyalty_day(&mut self, v: usize) {
        let realm = self.villages[v].realm;
        if realm == 0 {
            return;
        }
        let kept = self.keeper_host(v).map(|h| h.captain);
        if let Some(c) = kept {
            let k = 2.0 + 3.0 * self.knack(c, Knack::Speech);
            let h = &mut self.villages[v].hearts[realm as usize];
            if *h < 75.0 {
                *h += k;
            }
        }
        // The last village of a realm stays with it: nobody is put out of the game like this.
        if kept.is_some() || self.loyalty(v) >= SULLEN || self.holdings(realm) <= 1 || !self.rng.chance(0.22) {
            return;
        }
        let vil = &mut self.villages[v];
        vil.realm = 0;
        vil.hearts[realm as usize] = 5.0;
        vil.hearts[0] = 60.0;
        let (n, c) = (vil.name.clone(), vil.c);
        let lord = if realm == PLAYER { "you".to_string() } else { REALM_NAMES[realm as usize].replace("The", "the") };
        (self.craft.towns[v].order, self.craft.towns[v].guard) = (None, false);
        self.tell(What::Rule, c, None, realm, format!("{n} has risen against {lord}, and is free again."));
        self.buildings_dirty = true;
    }
}
