//! Trade between the villages. It runs by itself: scarcity makes prices, and traders go where they pay.
use super::*;

/// What is bought and sold. The first four lie in the stores that villages have always had. New ones go last.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Good { Food, Timber, Wares, Iron, Salt, Honey, Cloth, Cheese, Ale, Pots, Furs, Fish }

pub struct GoodSpec {
    pub name: &'static str,
    pub price: f32, // silver for one when there is just enough of it
    pub load: f32,  // what fits on a cart
}

const STAPLES: usize = 4;

impl Good {
    pub const ALL: [Good; 12] = [Good::Food, Good::Timber, Good::Wares, Good::Iron, Good::Salt, Good::Honey, Good::Cloth, Good::Cheese, Good::Ale, Good::Pots, Good::Furs, Good::Fish];
    pub fn spec(self) -> GoodSpec {
        let (name, price, load) = match self {
            Good::Food => ("food", 1.0, 28.0),
            Good::Timber => ("timber", 1.4, 16.0),
            Good::Wares => ("wares", 3.0, 8.0),
            Good::Iron => ("iron", 4.0, 8.0),
            Good::Salt => ("salt", 5.0, 5.0),
            Good::Honey => ("honey", 5.5, 5.0),
            Good::Cloth => ("cloth", 6.0, 5.0),
            Good::Cheese => ("cheese", 5.0, 5.0),
            Good::Ale => ("ale", 4.5, 5.0),
            Good::Pots => ("pottery", 5.0, 5.0),
            Good::Furs => ("furs", 6.0, 5.0),
            Good::Fish => ("smoked fish", 4.5, 5.0),
        };
        GoodSpec { name, price, load }
    }
    /// Something that only some villages know how to make.
    pub fn special(self) -> bool {
        self as usize >= STAPLES
    }
}

/// How much rather traders deal with a village that is loyal to the same lord.
const KINSHIP: f32 = 1.7;
/// As far as a cart goes.
const REACH: f32 = 340.0;
const PURSE: f32 = 200.0;

/// What a village has besides its old stores.
#[derive(Clone, Serialize, Deserialize)]
pub struct Stall {
    pub silver: f32,
    pub craft: Good,
    goods: Vec<f32>, // the special ones; may be shorter than there are kinds
    seen: Vec<bool>, // which of them have ever been here
    /// What was dealt with each other village lately, in silver.
    pub partners: std::collections::BTreeMap<u16, f32>,
}

/// What a trader has on the cart, and where it belongs.
#[derive(Clone, Serialize, Deserialize)]
pub struct Load {
    pub home: u16,
    pub goods: Vec<(Good, f32)>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Market {
    pub stalls: Vec<Stall>,
    pub carts: std::collections::BTreeMap<Pid, Load>,
}

/// "salt", "salt and honey", "salt, honey and iron"
pub fn listing(l: &[&str]) -> String {
    match l.split_last() {
        None => "nothing".into(),
        Some((last, [])) => last.to_string(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
    }
}

impl Sim {
    /// Once for every land, new or loaded from before there was a market. What a village makes comes from where it lies.
    pub fn open_market(&mut self) {
        let mut used = [0f32; Good::ALL.len()];
        self.market = Market::default();
        for v in 0..self.villages.len() {
            let (c, coast) = (self.villages[v].c, self.villages[v].jetty.is_some());
            let trees = self.world.trees.iter().filter(|t| !t.stump && (t.p - c).length() < 90.0).count() as f32 / 160.0;
            let (h, wet) = (self.world.h(c), self.world.moist_at(c));
            let river = (0..24).any(|k| self.world.river_at(c + Vec2::from_angle(k as f32 * 0.785) * (12.0 + k as f32 * 2.0)) > -900.0);
            let fit = |g: Good| match g {
                Good::Salt => if coast { 1.6 } else { -9.0 },
                Good::Fish => if coast { 1.5 } else { -9.0 },
                Good::Honey => 0.5 + trees.min(1.0),
                Good::Furs => 0.2 + trees.min(1.5),
                Good::Cheese => 0.6 + (h * 0.09).min(1.1),
                Good::Cloth => 0.9 + (h * 0.04).min(0.5),
                Good::Ale => 0.8 + wet * 0.7,
                Good::Pots => 0.7 + if river { 0.8 } else { 0.0 },
                _ => f32::MIN,
            };
            // Not everybody the same, however alike the places are.
            let score = |g: Good| fit(g) - used[g as usize] * 0.9 + hash2(v as i32, g as i32, self.world.seed ^ 71) * 0.4;
            let craft = Good::ALL.into_iter().max_by(|&a, &b| score(a).total_cmp(&score(b))).unwrap();
            used[craft as usize] += 1.0;
            let n = Good::ALL.len() - STAPLES;
            let mut s = Stall { silver: PURSE, craft, goods: vec![0.0; n], seen: vec![false; n], partners: Default::default() };
            (s.goods[craft as usize - STAPLES], s.seen[craft as usize - STAPLES]) = (9.0, true);
            self.market.stalls.push(s);
        }
    }

    pub fn store(&self, v: usize, g: Good) -> f32 {
        match g {
            Good::Food => self.villages[v].food,
            Good::Timber => self.villages[v].wood,
            Good::Wares => self.villages[v].wares,
            Good::Iron => self.town(v).iron,
            _ => self.market.stalls[v].goods.get(g as usize - STAPLES).copied().unwrap_or(0.0),
        }
    }
    fn stock_up(&mut self, v: usize, g: Good, n: f32) {
        let s = match g {
            Good::Food => &mut self.villages[v].food,
            Good::Timber => &mut self.villages[v].wood,
            Good::Wares => &mut self.villages[v].wares,
            Good::Iron => &mut self.craft.towns[v].iron,
            _ => &mut self.market.stalls[v].goods[g as usize - STAPLES],
        };
        *s = (*s + n).max(0.0);
    }
    /// What a village likes to have in store, and what it never sells the last of.
    fn wants(&self, v: usize, g: Good) -> (f32, f32) {
        let n = self.villages[v].folk.len() as f32;
        match g {
            Good::Food => (n * 7.0, n * if matches!(self.season(), Season::Autumn | Season::Winter) { 6.0 } else { 4.5 }),
            Good::Timber => (100.0, 45.0),
            Good::Wares => (45.0, 18.0),
            Good::Iron => (if self.town(v).order.is_some() { 30.0 } else { 16.0 }, 6.0),
            _ => (2.0 + n * 0.05, 1.0),
        }
    }
    /// The price of one of something, in silver: dear where it is scarce and cheap where there is plenty.
    /// Where silver is short everything is cheap, which brings buyers, and with them silver.
    pub fn worth(&self, v: usize, g: Good) -> f32 {
        let want = self.wants(v, g).0;
        let rich = (self.market.stalls[v].silver.max(0.0) / PURSE).powf(0.4).clamp(0.45, 1.6);
        g.spec().price * rich * (1.15 * want / (self.store(v, g) + 0.15 * want)).clamp(0.4, 3.0)
    }

    /// What is worth carrying from one village to another: at most two kinds, with the gain that is in it.
    fn cargo(&self, from: usize, to: usize) -> Vec<(Good, f32, f32)> {
        let mut l: Vec<(Good, f32, f32)> = Good::ALL.into_iter().filter_map(|g| {
            let (here, there) = (self.worth(from, g), self.worth(to, g));
            let spare = (self.store(from, g) - self.wants(from, g).1) * 0.6;
            let room = self.wants(to, g).0 * 1.2 - self.store(to, g);
            let n = g.spec().load.min(spare).min(room);
            (n >= g.spec().load * 0.2 && there > here * 1.15).then(|| (g, n, (there - here) * n))
        }).collect();
        l.sort_by(|a, b| b.2.total_cmp(&a.2));
        l.truncate(2);
        l
    }
    /// Loyal to the same lord. Free villages are nobody's in particular.
    pub fn kindred(&self, a: usize, b: usize) -> bool {
        let r = self.villages[a].realm;
        r > 0 && r == self.villages[b].realm && self.loyal(a) && self.loyal(b)
    }
    fn unsafe_to_visit(&self, v: usize) -> bool {
        let c = self.villages[v].c;
        self.hosts.iter().any(|h| h.militia == Some(v as u16) || ((h.siege || h.fighting) && (h.pos - c).length() < 60.0))
    }

    /// A trader loads the cart for wherever it pays best, more or less. Returns the village they are off to.
    pub fn set_out(&mut self, id: Pid, v: usize) -> Option<usize> {
        self.unload(id);
        let c = self.villages[v].c;
        let near = &self.villages[v].near;
        let mut all: Vec<usize> = near.iter().flat_map(|&a| self.villages[a as usize].near.iter().copied().chain([a])).map(|a| a as usize).filter(|&a| a != v && (self.villages[a].c - c).length() < REACH).collect();
        all.sort();
        all.dedup();
        let offers: Vec<(usize, f32)> = all.into_iter().filter(|&o| self.world.connected(c, self.villages[o].c) && !self.unsafe_to_visit(o)).filter_map(|o| {
            let gain: f32 = self.cargo(v, o).iter().chain(&self.cargo(o, v)).map(|l| l.2).sum();
            let far = (self.villages[o].c - c).length();
            let k = gain / (1.0 + far / 220.0) * if self.kindred(v, o) { KINSHIP } else { 1.0 };
            (gain > 6.0).then_some((o, k * k))
        }).collect();
        let sum: f32 = offers.iter().map(|o| o.1).sum();
        let mut pick = self.rng.f() * sum;
        let to = offers.iter().find(|o| { pick -= o.1; pick <= 0.0 }).or(offers.last())?.0;
        let goods: Vec<(Good, f32)> = self.cargo(v, to).into_iter().map(|(g, n, _)| (g, n)).collect();
        for &(g, n) in &goods {
            self.stock_up(v, g, -n);
        }
        self.market.carts.insert(id, Load { home: v as u16, goods });
        Some(to)
    }

    /// Everything on the cart goes into the stores at home.
    pub fn unload(&mut self, id: Pid) {
        if let Some(l) = self.market.carts.remove(&id) {
            for (g, n) in l.goods {
                self.stock_up(l.home as usize, g, n);
                self.first_seen(l.home as usize, g, n);
            }
        }
    }

    /// Never more than there is, not even by a rounding error.
    fn pay(&mut self, from: usize, to: usize, sum: f32) {
        let s = sum.min(self.market.stalls[from].silver);
        self.market.stalls[from].silver = (self.market.stalls[from].silver - s).max(0.0);
        self.market.stalls[to].silver += s;
    }

    /// Sell and buy in another village. What cannot be paid for goes home again.
    pub fn trade(&mut self, id: Pid, a: usize, b: usize) {
        if a == b || b >= self.villages.len() {
            return;
        }
        let mut cart = self.market.carts.remove(&id).unwrap_or(Load { home: a as u16, goods: vec![] });
        let mut turnover = 0.0;
        let mut sold = vec![];
        for (g, n) in &mut cart.goods {
            let price = (self.worth(a, *g) + self.worth(b, *g)) * 0.5;
            let m = n.min(self.market.stalls[b].silver / price);
            self.pay(b, a, m * price);
            self.stock_up(b, *g, m);
            self.first_seen(b, *g, m);
            *n -= m;
            turnover += m * price;
            if m > 0.1 {
                sold.push(g.spec().name);
            }
        }
        cart.goods.retain(|l| l.1 > 0.05);
        for (g, n, _) in self.cargo(b, a) {
            let price = (self.worth(a, g) + self.worth(b, g)) * 0.5;
            let m = n.min(self.market.stalls[a].silver / price);
            if m > 0.1 {
                self.pay(a, b, m * price);
                self.stock_up(b, g, -m);
                cart.goods.push((g, m));
                turnover += m * price;
            }
        }
        self.market.carts.insert(id, cart);
        for (x, y) in [(a, b), (b, a)] {
            *self.market.stalls[x].partners.entry(y as u16).or_default() += turnover;
        }
        // Trade slowly spreads goodwill for the trader's lord.
        let realm = self.villages[a].realm as usize;
        if realm > 0 {
            let h = &mut self.villages[b].hearts[realm];
            *h = h.max((*h + 1.2).min(45.0));
        }
        let (name, day) = (self.villages[b].name.clone(), self.day);
        let p = self.pm(id);
        p.skill = (p.skill + 0.01).min(1.0);
        if !p.log.iter().any(|l| l.1.contains(&name)) {
            p.remember(day, if sold.is_empty() { format!("Saw {name} for the first time, looking for things to buy.") } else { format!("Saw {name} for the first time, selling {}.", listing(&sold)) });
        }
        // Folk met abroad can become friends too.
        let folk = &self.villages[b].folk;
        if !folk.is_empty() {
            let o = folk[self.rng.below(folk.len())];
            self.bond(id, o, 5.0);
        }
    }

    /// The first time something new comes to a village is worth a word.
    fn first_seen(&mut self, v: usize, g: Good, n: f32) {
        if !g.special() || n < 0.1 || self.market.stalls[v].seen[g as usize - STAPLES] {
            return;
        }
        self.market.stalls[v].seen[g as usize - STAPLES] = true;
        let (c, realm, name) = (self.villages[v].c, self.villages[v].realm, self.villages[v].name.clone());
        self.tell(What::Work, c, None, realm, format!("The first {} has come to {name}.", g.spec().name));
    }

    /// Once a day: the village makes what it is known for, and uses a little of everything.
    pub(super) fn market_day(&mut self, v: usize) {
        let n = self.villages[v].folk.len() as f32;
        let hands = self.villages[v].folk.iter().filter(|&&p| self.p(p).host.is_none() && self.p(p).age(self.day) >= 14.0).count() as f32;
        let s = &mut self.market.stalls[v];
        let mut joys = 0;
        for g in s.goods.iter_mut() {
            joys += usize::from(*g >= 1.0);
            *g = (*g - n * 0.007).max(0.0);
        }
        let own = &mut s.goods[s.craft as usize - STAPLES];
        *own = (*own + hands * 0.09).min(24.0);
        // Dowries, tolls and gifts even things out in the long run.
        s.silver += (PURSE - s.silver) * 0.06;
        s.partners.values_mut().for_each(|k| *k *= 0.86);
        s.partners.retain(|_, k| *k > 1.0);
        // Good things on the table make for good company.
        for p in self.villages[v].folk.clone() {
            let p = self.pm(p);
            p.mood = p.mood.max((p.mood + joys as f32 * 0.5).min(92.0));
        }
        // Whoever gave up trading on the way brings home what is left. What the dead had is lost.
        let idle: Vec<Pid> = self.market.carts.iter().filter(|(p, l)| l.home as usize == v && !matches!(self.p(**p).task.kind, Kind::Trade | Kind::TradeHome)).map(|c| *c.0).collect();
        for p in idle {
            if self.p(p).dead.is_some() {
                self.market.carts.remove(&p);
            } else {
                self.unload(p);
            }
        }
    }

    /// "salt and timber", for somebody on the road.
    pub(super) fn cart_of(&self, id: Pid) -> String {
        match self.market.carts.get(&id).filter(|l| !l.goods.is_empty()) {
            Some(l) => format!("a cart of {}", listing(&l.goods.iter().map(|g| g.0.spec().name).collect::<Vec<_>>())),
            None => "an empty cart".into(),
        }
    }
    /// Those a village deals with most, with what it came to lately.
    pub fn partners(&self, v: usize) -> Vec<(usize, f32)> {
        let mut l: Vec<(usize, f32)> = self.market.stalls[v].partners.iter().map(|(&o, &k)| (o as usize, k)).collect();
        l.sort_by(|a, b| b.1.total_cmp(&a.1));
        l
    }
}
