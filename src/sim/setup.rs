//! Founding of villages and their first families.
use super::*;
use crate::isle::Shape;

impl Sim {
    pub fn new(seed: u32, rivals: Rivals) -> Sim {
        Sim::found(seed, rivals, None)
    }
    /// A new land, with or without people who come to it from another.
    pub fn found(seed: u32, rivals: Rivals, crew: Option<voyage::Crew>) -> Sim {
        let mut s = Sim {
            world: World::generate(seed),
            rng: Rng::new(seed as u64 * 31 + 7),
            ticks: (DAY / DT * 0.29) as u64,
            day: 0.29,
            people: vec![],
            live: vec![],
            villages: vec![],
            buildings: vec![],
            fields: vec![],
            sheep: vec![],
            deer: vec![],
            hosts: vec![],
            events: VecDeque::new(),
            sky: Sky::Clear,
            cloud: 0.18,
            wet: 0.0,
            snow: 0.0,
            rivals,
            won: false,
            dawn: 0,
            wild: Wild::default(),
            craft: Craft::default(),
            skills: Default::default(),
            saga: Default::default(),
            market: Default::default(),
            watch: Default::default(),
            lords: vec![],
            search: Search::default(),
            crowd: vec![],
            startled: vec![],
            buildings_dirty: true,
        };
        s.found_villages();
        s.roads();
        for v in 0..s.villages.len() {
            s.lay_out(v);
        }
        let cs: Vec<Vec2> = s.villages.iter().map(|v| v.c).collect();
        s.world.plant_forests(&cs);
        s.world.build_nav();
        s.open_mines();
        s.open_market();
        for v in 0..s.villages.len() {
            s.populate(v);
        }
        s.release_wild();
        s.claim_starts(crew);
        s.seasoned_lords();
        s
    }

    fn found_villages(&mut self) {
        let shape = Shape::of(self.world.seed);
        let (few, many) = shape.villages();
        let want = few + self.rng.below(many - few + 1);
        let (main, _) = crate::world::mainland(&self.world.height);
        let mut spots = vec![];
        for _ in 0..9000 {
            let c = vec2(self.rng.range(70.0, SIZE - 70.0), self.rng.range(70.0, SIZE - 70.0));
            let h = self.world.h(c);
            if !(1.6..19.0).contains(&h) || self.world.is_water(c) || !crate::world::on_mainland(&main, c) {
                continue;
            }
            let (mut bad, mut water) = (0.0, 0.0);
            for i in 0..32 {
                let r = [10.0, 20.0, 32.0, 48.0][i % 4];
                let q = c + Vec2::from_angle(i as f32 * 0.785 + (i % 4) as f32 * 0.3) * r;
                let wet = self.world.is_water(q);
                if r < 25.0 {
                    if wet {
                        bad += 5.0;
                    }
                    bad += (self.world.h(q) - h).abs() * 0.35 + self.world.slope(q) * 2.0;
                } else {
                    if wet {
                        water += 1.0;
                    } else {
                        bad += self.world.slope(q);
                    }
                }
            }
            let near_water = if water > 0.5 && water < 8.0 { 7.0 } else { 0.0 };
            spots.push((near_water - bad - (h - 5.0).max(0.0) * 0.12, c));
        }
        spots.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, c) in spots {
            if self.villages.len() >= want {
                break;
            }
            if self.villages.iter().any(|v| (v.c - c).length() < 128.0) {
                continue;
            }
            let mut name = names::village(&mut self.rng);
            while self.villages.iter().any(|v| v.name[..3] == name[..3]) {
                name = names::village(&mut self.rng);
            }
            self.world.flatten(c, 13.0, 30.0, 0.85);
            self.villages.push(Village {
                name,
                c,
                realm: 0,
                hearts: [55.0, 0.0, 0.0, 0.0, 0.0],
                food: 0.0,
                wood: 40.0,
                wares: 15.0,
                buildings: vec![],
                fields: vec![],
                pasture: c,
                yard: c,
                graves: vec![],
                jetty: None,
                folk: vec![],
                feast: None,
                near: vec![],
            });
        }
    }

    fn roads(&mut self) {
        self.world.build_nav();
        // Nobody settles where no road could ever lead.
        for hub in 0..self.villages.len() {
            let from = self.villages[hub].c;
            let on: Vec<bool> = (0..self.villages.len()).map(|v| v == hub || self.world.path(&mut self.search, from, self.villages[v].c, true).is_some()).collect();
            if on.iter().filter(|o| **o).count() * 2 > on.len() {
                let mut on = on.into_iter();
                self.villages.retain(|_| on.next().unwrap());
                break;
            }
        }
        let n = self.villages.len();
        let mut done = vec![];
        for a in 0..n {
            let mut o: Vec<usize> = (0..n).filter(|&b| b != a).collect();
            let c = self.villages[a].c;
            o.sort_by(|&x, &y| (self.villages[x].c - c).length().total_cmp(&(self.villages[y].c - c).length()));
            for &b in o.iter().take(3) {
                if done.contains(&(a.min(b), a.max(b))) || (self.villages[b].c - c).length() > 330.0 {
                    continue;
                }
                done.push((a.min(b), a.max(b)));
                let to = self.villages[b].c;
                self.road(a, b, to);
            }
        }
        // Whoever is still cut off gets a road, and with it a bridge, from the nearest who is not.
        for _ in 0..n {
            let on: Vec<bool> = (0..n).map(|v| self.world.connected(self.villages[0].c, self.villages[v].c)).collect();
            let far = |&(a, b): &(usize, usize)| (self.villages[a].c - self.villages[b].c).length();
            let mut gaps: Vec<(usize, usize)> = (0..n).filter(|&a| on[a]).flat_map(|a| (0..n).map(move |b| (a, b))).filter(|p| !on[p.1] && !self.villages[p.0].near.contains(&(p.1 as u16))).collect();
            gaps.sort_by(|a, b| far(a).total_cmp(&far(b)));
            let Some(&(a, b)) = gaps.first() else { break };
            let to = self.villages[b].c;
            self.road(a, b, to);
        }
        // Behind cliffs that no bridge gets past there is no village after all.
        let on: Vec<bool> = {
            let reach = |hub: usize| -> Vec<bool> { (0..n).map(|v| self.world.connected(self.villages[hub].c, self.villages[v].c)).collect() };
            (0..n).map(reach).max_by_key(|o| o.iter().filter(|o| **o).count()).unwrap_or_default()
        };
        if on.contains(&false) {
            let new: Vec<u16> = (0..n).map(|v| on[..v].iter().filter(|o| **o).count() as u16).collect();
            for v in &mut self.villages {
                v.near.retain(|&o| on[o as usize]);
                v.near.iter_mut().for_each(|o| *o = new[*o as usize]);
            }
            let mut on = on.into_iter();
            self.villages.retain(|_| on.next().unwrap());
        }
    }

    fn road(&mut self, a: usize, b: usize, to: Vec2) {
        let c = self.villages[a].c;
        if let Some(mut path) = self.world.path(&mut self.search, c, to, true) {
            path.insert(0, c);
            self.world.lay_road(&path);
            self.world.build_nav();
            self.villages[a].near.push(b as u16);
            self.villages[b].near.push(a as u16);
        }
    }

    pub fn put(&mut self, v: usize, kind: BKind, p: Vec2, dir: Vec2, built: f32) -> u32 {
        let id = self.buildings.len() as u32;
        let half = kind.half();
        if kind != BKind::Jetty {
            self.world.flatten(p, half.length() * 0.8, 3.0, 0.9);
            self.world.stamp(p, dir, half + 0.35, OCC_BUILD);
            self.world.refresh_nav(p, half.length() + 3.0);
        }
        let hue = self.rng.below(256) as u8;
        self.buildings.push(Building { kind, village: v as u16, p, dir, built, folk: vec![], hue });
        self.villages[v].buildings.push(id);
        self.buildings_dirty = true;
        self.craft.stale = true;
        id
    }

    /// Look for a free plot at a distance from the green, facing roughly inwards.
    pub fn plot(&mut self, v: usize, half: Vec2, r0: f32, r1: f32, drop: f32, face: bool) -> Option<(Vec2, Vec2)> {
        let c = self.villages[v].c;
        for k in 0..260 {
            let r = lerp(r0, r1, (k as f32 / 260.0).powf(0.8)) + self.rng.range(0.0, 6.0);
            let a = self.rng.f() * 6.283;
            let p = c + Vec2::from_angle(a) * r;
            let mut dir = (c - p).normalize_or(Vec2::Y);
            if !face {
                dir = Vec2::from_angle(self.rng.f() * 6.283);
            }
            dir = Vec2::from_angle(dir.to_angle() + self.rng.range(-0.35, 0.35));
            if self.world.clear(p, dir, half + 1.1, drop) {
                return Some((p, dir));
            }
        }
        None
    }

    fn lay_out(&mut self, v: usize) {
        let c = self.villages[v].c;
        // The green, kept open for feasts.
        for dz in -8i32..=8 {
            for dx in -8i32..=8 {
                let o = vec2(dx as f32, dz as f32);
                if o.length() < 7.5 {
                    self.world.stamp(c + o, Vec2::Y, Vec2::splat(0.5), OCC_GREEN);
                    self.world.tread(c + o, 0.6);
                }
            }
        }
        for (k, r0, r1) in [(BKind::Hall, 14.5, 30.0), (BKind::Smithy, 13.0, 34.0), (BKind::Barn, 16.0, 38.0), (BKind::Stall, 9.5, 18.0), (BKind::Stall, 9.5, 18.0), (BKind::Well, 9.0, 15.0)] {
            if let Some((p, d)) = self.plot(v, k.half(), r0, r1, 3.5, true) {
                self.put(v, k, p, d, 1.0);
            }
        }
        if let Some((p, d)) = self.plot(v, BKind::Mill.half(), 26.0, 62.0, 3.0, true) {
            self.put(v, BKind::Mill, p, d, 1.0);
        }
        let homes = 13 + self.rng.below(8);
        for i in 0..homes {
            let k = [BKind::Cottage, BKind::Cottage, BKind::Longhouse, BKind::Tall][self.rng.below(4)];
            if let Some((p, d)) = self.plot(v, k.half(), 12.0, 24.0 + i as f32 * 1.4, 2.8, true) {
                self.put(v, k, p, d, 1.0);
            }
        }
        for _ in 0..9 {
            let half = vec2(self.rng.range(5.0, 7.5), self.rng.range(6.5, 10.0));
            if let Some((p, dir)) = self.plot(v, half, 30.0, 68.0, 6.5, false) {
                self.world.stamp(p, dir, half, OCC_FIELD);
                let kind = self.rng.below(3) as u8;
                self.villages[v].fields.push(self.fields.len() as u32);
                self.fields.push(Field { village: v as u16, p, dir, half, sown: 0.0, tended: 0.0, crop: 0.0, kind });
            }
        }
        if let Some((p, d)) = self.plot(v, vec2(6.0, 5.0), 24.0, 60.0, 5.0, false) {
            self.world.stamp(p, d, vec2(6.0, 5.0), OCC_GREEN);
            self.villages[v].yard = p;
        }
        if let Some((p, _)) = self.plot(v, vec2(8.0, 8.0), 36.0, 84.0, 9.0, false) {
            self.villages[v].pasture = p;
        }
        // A jetty on the nearest navigable shore.
        let mut best: Option<(f32, Vec2, Vec2)> = None;
        for i in 0..72 {
            let d = Vec2::from_angle(i as f32 * 0.0873);
            let mut r = 14.0;
            while r < 92.0 {
                let p = c + d * r;
                if self.world.h(p) < 0.0 && self.world.river_at(p) < -900.0 {
                    let shore = p - d * 1.5;
                    let sea = (1..9).all(|k| self.world.h(p + d * (k as f32 * 3.0 + 3.0)) < -0.4);
                    if sea && best.is_none_or(|b| r < b.0) {
                        best = Some((r, shore, d));
                    }
                    break;
                }
                r += 1.0;
            }
        }
        if let Some((_, shore, d)) = best {
            self.villages[v].jetty = Some((shore, d));
            self.put(v, BKind::Jetty, shore + d * 3.5, d, 1.0);
        }
    }

    pub fn spawn(&mut self, v: usize, home: u32, female: bool, age: f32, sur: String) -> Pid {
        let id = self.people.len() as Pid;
        let name = names::first(&mut self.rng, female);
        let a = Trait::ALL[self.rng.below(12)];
        let mut b = Trait::ALL[self.rng.below(12)];
        while b as usize / 2 == a as usize / 2 {
            b = Trait::ALL[self.rng.below(12)];
        }
        let at = self.buildings[home as usize].door();
        let p = Person {
            id,
            name,
            sur,
            female,
            born: self.day - age * YEAR,
            dead: None,
            village: v as u16,
            home,
            job: Job::Child,
            skill: (age / 60.0).clamp(0.1, 0.9),
            traits: [a, b],
            health: 100.0,
            mood: 60.0 + self.rng.range(-10.0, 15.0),
            spouse: None,
            parents: None,
            children: vec![],
            bonds: vec![],
            log: vec![],
            skin: self.rng.below(5) as u8,
            hair: self.rng.below(6) as u8,
            cloth: self.rng.below(256) as u8,
            pos: at,
            prev: at,
            yaw: self.rng.f() * 6.28,
            path: vec![],
            task: Task { kind: Kind::Idle, doing: true, t: self.rng.range(0.0, 8.0), r: 0 },
            inside: true,
            afloat: false,
            carry: Item::None,
            ate: 0,
            host: None,
            captain: false,
            stuck: 0.0,
        };
        self.people.push(p);
        self.live.push(id);
        self.villages[v].folk.push(id);
        self.buildings[home as usize].folk.push(id);
        id
    }

    fn populate(&mut self, v: usize) {
        let homes: Vec<u32> = self.villages[v].buildings.iter().copied().filter(|&b| self.buildings[b as usize].kind.is_home()).collect();
        for h in homes {
            if self.rng.chance(0.07) {
                continue;
            }
            let sur = names::sur(&mut self.rng);
            let age = self.rng.range(20.0, 58.0);
            let man = self.spawn(v, h, false, age, sur.clone());
            let wage = (age + self.rng.range(-6.0, 3.0)).max(18.0);
            let wife = self.spawn(v, h, true, wage, sur.clone());
            self.pm(man).spouse = Some(wife);
            self.pm(wife).spouse = Some(man);
            let mut a = wage - 19.0;
            while a > 0.0 {
                if a < 24.0 && self.rng.chance(0.68) {
                    let f = self.rng.chance(0.5);
                    let k = self.spawn(v, h, f, a, sur.clone());
                    self.pm(k).parents = Some([man, wife]);
                    self.pm(man).children.push(k);
                    self.pm(wife).children.push(k);
                }
                a -= self.rng.range(2.0, 6.5);
            }
            if age < 45.0 && self.rng.chance(0.5) {
                let f = self.rng.chance(0.55);
                let older = age + self.rng.range(20.0, 30.0);
                let g = self.spawn(v, h, f, older, sur);
                self.pm(g).children.push(man);
                self.pm(man).parents = Some([g, g]);
            }
        }
        let folk = self.villages[v].folk.clone();
        self.villages[v].food = folk.len() as f32 * 6.0;
        for &id in &folk {
            let age = self.p(id).age(self.day);
            if age >= 14.0 {
                let j = if age > 66.0 { Job::Elder } else { self.wanted_job(v) };
                self.set_job(id, j);
            }
            for _ in 0..3 {
                let o = *self.rng.pick(&folk);
                if o != id {
                    let k = self.rng.range(5.0, 45.0);
                    self.bond(id, o, k);
                }
            }
        }
    }

    fn claim_starts(&mut self, mut crew: Option<voyage::Crew>) {
        if let Some(c) = &mut crew {
            self.saga = std::mem::take(&mut c.saga);
        }
        // The player starts at the best connected village, rivals as far off as possible.
        let n = self.villages.len();
        let Some(home) = (0..n).max_by_key(|&v| self.villages[v].near.len() * 100 + self.villages[v].folk.len()) else { return };
        let count = if self.rivals == Rivals::None { 1 } else { 4.min(n) };
        let mut taken = vec![home];
        while taken.len() < count {
            let far = (0..n)
                .filter(|v| !taken.contains(v) && !self.villages[*v].near.is_empty())
                .max_by(|&a, &b| {
                    let d = |x: usize| taken.iter().map(|&t| (self.villages[t].c - self.villages[x].c).length()).fold(f32::MAX, f32::min);
                    d(a).total_cmp(&d(b))
                });
            let Some(far) = far else { break };
            taken.push(far);
        }
        for (i, v) in taken.into_iter().enumerate() {
            let realm = i as u8 + 1;
            self.villages[v].realm = realm;
            self.villages[v].hearts = [10.0; REALMS];
            self.villages[v].hearts[realm as usize] = 80.0;
            if let Some(c) = crew.take_if(|c| realm == PLAYER && !c.families.is_empty()) {
                self.step_ashore(c, v);
            } else if let Some(h) = self.raise_captain(v, realm) {
                self.muster(h, v, 10);
            }
        }
        let v = &self.villages[home];
        let (c, name) = (v.c, v.name.clone());
        self.tell(What::Rule, c, None, PLAYER, format!("The people of {name} look to you."));
    }
}
