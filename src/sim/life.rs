//! Slow changes: friendship, marriage, birth, death, growth and moving house.
use super::*;

impl Sim {
    pub fn may_wed(&self, a: Pid, b: Pid) -> bool {
        let (p, q) = (self.p(a), self.p(b));
        let (x, y) = (p.age(self.day), q.age(self.day));
        let kin = p.sur == q.sur || (p.parents.is_some() && p.parents == q.parents) || p.children.contains(&b) || q.children.contains(&a);
        p.dead.is_none() && q.dead.is_none() && p.spouse.is_none() && q.spouse.is_none() && p.female != q.female && x > 17.0 && y > 17.0 && x < 62.0 && y < 62.0 && (x - y).abs() < 13.0 && !kin
    }

    pub fn chat(&mut self, a: Pid, b: Pid) {
        if self.p(b).dead.is_some() {
            return;
        }
        let day = self.day;
        let (p, q) = (self.p(a), self.p(b));
        let mut k = self.rng.clone().range(-0.6, 4.0);
        for t in p.traits.iter().chain(&q.traits) {
            k += match t {
                Trait::Kind | Trait::Cheerful => 0.8,
                Trait::Gruff | Trait::Gloomy => -0.8,
                _ => 0.0,
            };
        }
        if p.traits.iter().any(|t| q.traits.contains(t)) {
            k += 1.2;
        }
        if self.may_wed(a, b) {
            k += 4.0;
        }
        self.rng.next();
        self.bond(a, b, k);
        self.pm(a).mood = (self.p(a).mood + k * 0.6).clamp(0.0, 100.0);
        let love = self.p(a).bonds.iter().find(|x| x.0 == b).map_or(0.0, |x| x.1);
        let v = self.p(a).village as usize;
        if love > 22.0 && self.may_wed(a, b) && self.p(b).village as usize == v && self.p(a).host.is_none() && self.p(b).host.is_none() {
            let busy = self.villages[v].feast.is_some_and(|f| f.0 > day as u32);
            if !busy && self.rng.chance(0.3) {
                self.villages[v].feast = Some((day as u32 + 1, FeastKind::Wedding(a, b)));
                let (x, y) = (self.p(a).full(), self.p(b).full());
                self.pm(a).remember(day, format!("Asked {y} to marry me."));
                self.pm(b).remember(day, format!("Said yes to {x}."));
                let (c, realm, n) = (self.villages[v].c, self.villages[v].realm, self.villages[v].name.clone());
                self.tell(What::Love, c, Some(a), realm, format!("{x} and {y} of {n} are to be married tomorrow."));
            }
        }
    }

    pub fn move_house(&mut self, id: Pid, to: u32) {
        let old = self.p(id).home as usize;
        self.buildings[old].folk.retain(|&x| x != id);
        self.buildings[to as usize].folk.push(id);
        let nv = self.buildings[to as usize].village;
        let ov = self.p(id).village;
        if nv != ov {
            self.villages[ov as usize].folk.retain(|&x| x != id);
            self.villages[nv as usize].folk.push(id);
        }
        // Step outside first so nobody jumps between houses.
        if self.p(id).inside {
            let d = self.buildings[old].door();
            let p = self.pm(id);
            p.inside = false;
            p.pos = d;
            p.prev = d;
            p.task = Task { kind: Kind::Move, doing: true, t: 0.5, r: 0 };
        }
        let p = self.pm(id);
        p.home = to;
        p.village = nv;
    }

    fn wed(&mut self, a: Pid, b: Pid) {
        if !self.may_wed(a, b) {
            return;
        }
        let day = self.day;
        let v = self.p(a).village as usize;
        let sur = self.p(a).sur.clone();
        let (x, y) = (self.p(a).full(), self.p(b).full());
        for (i, o) in [(a, y.clone()), (b, x.clone())] {
            let p = self.pm(i);
            p.mood = 100.0;
            p.remember(day, format!("Married {o}."));
        }
        self.pm(a).spouse = Some(b);
        self.pm(b).spouse = Some(a);
        self.pm(b).sur = sur;
        self.bond(a, b, 60.0);
        // Set up house together: an empty home if there is one, else the emptier of the two.
        let homes = self.villages[v].buildings.iter().copied().filter(|&h| {
            let h = &self.buildings[h as usize];
            h.kind.is_home() && h.built >= 1.0
        });
        let free = homes.min_by_key(|&h| self.buildings[h as usize].folk.len());
        if let Some(h) = free.filter(|&h| self.buildings[h as usize].folk.is_empty()) {
            self.move_house(a, h);
            self.move_house(b, h);
        } else {
            let (ha, hb) = (self.p(a).home, self.p(b).home);
            if self.buildings[ha as usize].folk.len() <= self.buildings[hb as usize].folk.len() {
                self.move_house(b, ha);
            } else {
                self.move_house(a, hb);
            }
        }
        let (c, realm, n) = (self.villages[v].c, self.villages[v].realm, self.villages[v].name.clone());
        self.tell(What::Love, c, Some(a), realm, format!("{x} and {y} were married in {n}."));
    }

    pub fn die(&mut self, id: Pid, how: &str) {
        let day = self.day;
        if self.p(id).dead.is_some() {
            return;
        }
        let v = self.p(id).village as usize;
        let full = self.p(id).full();
        let age = self.p(id).age(day) as u32;
        let kin: Vec<Pid> = self.p(id).children.iter().copied().chain(self.p(id).spouse).chain(self.p(id).parents.into_iter().flatten()).collect();
        for k in kin {
            if self.p(k).dead.is_none() {
                let n = self.p(id).name.clone();
                let q = self.pm(k);
                q.mood = (q.mood - 30.0).max(5.0);
                q.remember(day, format!("Lost {n}."));
            }
        }
        if let Some(s) = self.p(id).spouse {
            self.pm(s).spouse = None;
        }
        if self.p(id).job == Job::Shepherd {
            self.set_job(id, Job::Elder);
        }
        let home = self.p(id).home as usize;
        self.buildings[home].folk.retain(|&x| x != id);
        self.villages[v].folk.retain(|&x| x != id);
        self.live.retain(|&x| x != id);
        self.leave_host(id);
        let yard = self.villages[v].yard;
        let n = self.villages[v].graves.len();
        let g = yard + vec2((n % 7) as f32 * 1.5 - 4.5, ((n / 7) % 5) as f32 * 1.9 - 3.6);
        self.villages[v].graves.push((g, id));
        self.buildings_dirty = true;
        let p = self.pm(id);
        p.dead = Some(day);
        p.remember(day, format!("Died, {how}, aged {age}."));
        p.pos = g;
        p.prev = g;
        let (realm, vn) = (self.villages[v].realm, self.villages[v].name.clone());
        self.tell(What::Death, g, Some(id), realm, format!("{full} of {vn} died, {how}, aged {age}."));
    }

    pub fn new_day(&mut self) {
        let day = self.day;
        let doy = self.doy();
        self.world.decay_wear();
        self.world.regrow(day);
        for f in &mut self.fields {
            match doy {
                4 => f.crop = f.sown * (0.65 + 0.35 * f.tended),
                6 => f.crop = 0.0, // frost takes whatever is left
                7 => (f.sown, f.tended, f.crop) = (0.0, 0.0, 0.0),
                _ => {}
            }
        }
        while self.deer.len() < 70 && self.season() == Season::Spring {
            let Some(d) = self.deer.first().cloned() else { break };
            let i = self.rng.below(self.deer.len());
            let mut f = self.deer.get(i).cloned().unwrap_or(d);
            f.goal = f.pos;
            self.deer.push(f);
        }
        self.dawn = 1;
    }

    /// The day's reckoning is spread over many ticks so that dawn never stutters.
    pub fn dawn_step(&mut self) {
        let k = self.dawn as usize - 1;
        self.dawn += 1;
        if k % 2 == 1 {
            return;
        }
        let k = k / 2;
        let nv = self.villages.len();
        if k < nv {
            return self.village_day(k, self.day as u32, self.doy());
        }
        let from = (k - nv) * 60;
        for id in from..(from + 60).min(self.people.len()) {
            self.person_day(id as Pid);
        }
        if from + 60 >= self.people.len() {
            self.dawn = 0;
        }
    }

    fn village_day(&mut self, v: usize, today: u32, doy: u32) {
        let day = self.day;
        // Weddings happen in the evening of the feast; the vows are recorded at dawn.
        if let Some((d, FeastKind::Wedding(a, b))) = self.villages[v].feast {
            if d == today {
                self.wed(a, b);
            }
        }
        let feast = match doy {
            0 => Some((FeastKind::SpringFair, "the Spring Fair")),
            2 => Some((FeastKind::Midsummer, "Midsummer")),
            5 => Some((FeastKind::HarvestHome, "Harvest Home")),
            7 => Some((FeastKind::Yule, "Yule")),
            _ => None,
        };
        if let Some((k, n)) = feast {
            self.villages[v].feast = Some((today, k));
            if self.villages[v].realm == PLAYER {
                let (c, vn) = (self.villages[v].c, self.villages[v].name.clone());
                self.tell(What::Feast, c, None, PLAYER, format!("{vn} will light the fire for {n} this evening."));
            }
        }
        let winter = self.season() == Season::Winter;
        let vil = &mut self.villages[v];
        let n = vil.folk.len() as f32;
        vil.food -= n * 0.9;
        let hungry = vil.food < 0.0;
        vil.food -= (vil.food - n * 7.0).max(0.0) * 0.12; // spoils
        vil.wares = vil.wares.min(100.0);
        vil.food = vil.food.clamp(0.0, n * 16.0 + 50.0);
        vil.wood = (vil.wood - n * if winter { 0.09 } else { 0.03 }).max(0.0);
        vil.wares = (vil.wares - n * 0.02).max(0.0);
        let content = if hungry { -3.0 } else { 0.6 } + if vil.wares > 5.0 { 0.4 } else { 0.0 };
        for r in 0..REALMS {
            let h = &mut vil.hearts[r];
            if r as u8 == vil.realm {
                let lift = if *h < 75.0 || content < 0.0 { content * 2.0 } else { 0.0 };
                *h = (*h + lift).clamp(0.0, 100.0);
            } else {
                *h = (*h - 0.8).max(0.0);
            }
        }
        // Room for young couples.
        let homes: Vec<u32> = vil.buildings.iter().copied().filter(|&b| self.buildings[b as usize].kind.is_home()).collect();
        let beds = homes.len() as f32 * 5.0;
        let site = homes.iter().any(|&b| self.buildings[b as usize].built < 1.0);
        let empty = homes.iter().any(|&b| self.buildings[b as usize].folk.is_empty());
        if !site && !empty && n > beds * 0.72 && self.villages[v].wood > 30.0 && homes.len() < 36 {
            let k = [BKind::Cottage, BKind::Longhouse, BKind::Tall][self.rng.below(3)];
            if let Some((p, d)) = self.plot(v, k.half(), 13.0, 52.0, 3.2, true) {
                self.villages[v].wood -= 24.0;
                self.put(v, k, p, d, 0.02);
            }
        }
        // Families with too little room take over empty houses.
        if let Some(&e) = homes.iter().find(|&&b| self.buildings[b as usize].folk.is_empty() && self.buildings[b as usize].built >= 1.0) {
            let full = homes.iter().copied().max_by_key(|&b| self.buildings[b as usize].folk.len()).unwrap();
            let couple = self.buildings[full as usize].folk.iter().copied().filter(|&p| self.p(p).spouse.is_some() && self.p(p).age(day) < 45.0).min_by(|&a, &b| self.p(b).born.total_cmp(&self.p(a).born));
            if let Some(a) = couple.filter(|_| self.buildings[full as usize].folk.len() > 4) {
                let b = self.p(a).spouse.unwrap();
                let mut go = vec![a, b];
                go.extend(self.p(a).children.iter().copied().filter(|&c| self.p(c).dead.is_none() && self.p(c).age(day) < 16.0 && self.p(c).home == full));
                for p in go {
                    if self.p(p).village as usize == v {
                        self.move_house(p, e);
                    }
                }
            }
        }
    }

    fn person_day(&mut self, id: Pid) {
        let day = self.day;
        let p = self.p(id);
        if p.dead.is_some() {
            return;
        }
        let v = p.village as usize;
        let age = p.age(day);
        let food = self.villages[v].food;
        let n = self.villages[v].folk.len() as f32;
        let (mood, base) = (p.mood, 58.0 + if p.is(Trait::Cheerful) { 12.0 } else { 0.0 } - if p.is(Trait::Gloomy) { 12.0 } else { 0.0 });
        self.pm(id).mood = lerp(mood, base, 0.12);
        if self.p(id).job == Job::Child && age >= 14.0 {
            let side = self.rng.below(2);
            let inherit = self.p(id).parents.map(|q| self.p(q[side]).job);
            let j = match inherit {
                Some(j) if self.rng.chance(0.35) && !matches!(j, Job::Elder | Job::Child | Job::Keeper) => j,
                _ => self.wanted_job(v),
            };
            self.set_job(id, j);
            self.pm(id).remember(day, format!("Came of age and became a {}.", j.title()));
        }
        if age > 67.0 && self.p(id).job != Job::Elder && !self.p(id).captain {
            self.set_job(id, Job::Elder);
            self.pm(id).remember(day, "Laid down my tools for good.");
        }
        // Now and then someone old, or unlucky, slips away.
        let risk = if age > 58.0 { ((age - 58.0) / 34.0).powi(2) * 0.7 } else { 0.0015 } / YEAR;
        if self.rng.chance(risk) {
            let how = if age > 66.0 { *self.rng.pick(&["in their sleep", "of old age", "by the hearth"]) } else { "of a fever" };
            return self.die(id, how);
        }
        let p = self.p(id);
        if p.female && age > 17.0 && age < 43.0 {
            if let Some(h) = p.spouse {
                let living = p.children.iter().filter(|&&c| self.p(c).dead.is_none() && self.p(c).age(day) < 16.0).count();
                let youngest = p.children.iter().map(|&c| self.p(c).age(day)).fold(99.0, f32::min);
                let room = (1.25 - n / 170.0).clamp(0.0, 1.0);
                let apart = self.p(h).host != p.host;
                if living < 5 && youngest > 1.2 && food > n && !apart && self.live.len() < 4200 && self.rng.chance(0.36 * room / YEAR) {
                    self.birth(id, h);
                }
            }
        }
        // The young and single sometimes try their luck elsewhere.
        let p = self.p(id);
        if p.spouse.is_none() && age > 18.0 && age < 36.0 && p.host.is_none() && self.rng.chance(0.12 / YEAR) {
            let near = self.villages[v].near.clone();
            if !near.is_empty() {
                let to = near[self.rng.below(near.len())] as usize;
                let home = self.villages[to].buildings.iter().copied().filter(|&b| self.buildings[b as usize].kind.is_home() && self.buildings[b as usize].built >= 1.0).min_by_key(|&b| self.buildings[b as usize].folk.len());
                if let Some(h) = home {
                    self.move_house(id, h);
                    let j = self.wanted_job(to);
                    self.set_job(id, j);
                    let n = self.villages[to].name.clone();
                    self.pm(id).remember(day, format!("Packed a bundle and moved to {n}."));
                }
            }
        }
    }

    fn birth(&mut self, mother: Pid, father: Pid) {
        let day = self.day;
        let (home, v, sur) = (self.p(mother).home, self.p(mother).village as usize, self.p(father).sur.clone());
        let f = self.rng.chance(0.5);
        let c = self.spawn(v, home, f, 0.0, sur);
        let name = self.p(c).name.clone();
        self.pm(c).parents = Some([father, mother]);
        let vn = self.villages[v].name.clone();
        self.pm(c).remember(day, format!("Born in {vn}."));
        for q in [mother, father] {
            let p = self.pm(q);
            p.children.push(c);
            p.mood = (p.mood + 25.0).min(100.0);
            p.remember(day, format!("{name} was born."));
        }
        let (realm, at) = (self.villages[v].realm, self.buildings[home as usize].door());
        let (x, y) = (self.p(mother).name.clone(), self.p(father).full());
        self.tell(What::Birth, at, Some(c), realm, format!("{name} was born to {x} and {y} in {vn}."));
    }
}
