//! What each person does from moment to moment.
use super::*;

impl Sim {
    pub fn bond(&mut self, a: Pid, b: Pid, k: f32) {
        for (x, y) in [(a, b), (b, a)] {
            let l = &mut self.people[x as usize].bonds;
            if let Some(e) = l.iter_mut().find(|e| e.0 == y) {
                e.1 = (e.1 + k).clamp(-50.0, 100.0);
            } else {
                l.push((y, k));
            }
            if l.len() > 10 {
                let w = (0..l.len()).min_by(|&i, &j| l[i].1.abs().total_cmp(&l[j].1.abs())).unwrap();
                l.swap_remove(w);
            }
        }
    }

    pub fn wanted_job(&self, v: usize) -> Job {
        let vil = &self.villages[v];
        let mut have = [0f32; 14];
        let mut n = 1.0;
        for &p in &vil.folk {
            let p = self.p(p);
            if p.job != Job::Child && p.job != Job::Elder {
                have[p.job as usize] += 1.0;
                n += 1.0;
            }
        }
        let coast = if vil.jetty.is_some() { 0.14 } else { 0.0 };
        let mine = if self.town(v).mine.is_some() { 0.06 } else { 0.0 };
        let want = [
            (Job::Farmer, 0.40 - coast * 0.5 - mine * 0.5),
            (Job::Miner, mine),
            (Job::Fisher, coast),
            (Job::Woodcutter, 0.11),
            (Job::Shepherd, 0.07),
            (Job::Hunter, 0.06),
            (Job::Builder, 0.07),
            (Job::Smith, 0.05),
            (Job::Trader, 0.05),
            (Job::Miller, 0.04),
            (Job::Healer, 0.03),
            (Job::Keeper, 0.02),
        ];
        want.iter().max_by(|a, b| (a.1 * n - have[a.0 as usize]).total_cmp(&(b.1 * n - have[b.0 as usize]))).unwrap().0
    }

    pub fn set_job(&mut self, id: Pid, job: Job) {
        let old = self.p(id).job;
        self.pm(id).job = job;
        if old == Job::Shepherd {
            let v = self.p(id).village;
            let heir = self.villages[v as usize].folk.iter().copied().find(|&o| o != id && self.p(o).job == Job::Shepherd);
            if let Some(h) = heir {
                self.sheep.iter_mut().filter(|s| s.owner == id).for_each(|s| s.owner = h);
            }
        }
        if job == Job::Shepherd && !self.sheep.iter().any(|s| s.owner == id) {
            let c = self.villages[self.p(id).village as usize].pasture;
            for _ in 0..8 {
                let p = c + Vec2::from_angle(self.rng.f() * 6.28) * self.rng.range(0.0, 5.0);
                let shade = self.rng.below(256) as u8;
                self.sheep.push(Beast { pos: p, prev: p, yaw: 0.0, goal: p, t: self.rng.f() * 5.0, owner: id, shade });
            }
        }
    }

    pub fn walk_to(&mut self, id: Pid, to: Vec2) -> bool {
        let from = self.p(id).pos;
        if (to - from).length() < 0.6 {
            self.pm(id).path.clear();
            return true;
        }
        let path = if (to - from).length() < 26.0 && self.world.line_clear(from, to) {
            vec![to]
        } else {
            match self.world.path(&mut self.search, from, to, false) {
                Some(p) => p,
                None => return false,
            }
        };
        let p = self.pm(id);
        p.path = path;
        p.path.reverse();
        p.stuck = 0.0;
        true
    }

    pub(super) fn go(&mut self, id: Pid, kind: Kind, to: Vec2, dur: f32, r: u32) {
        if self.p(id).inside {
            let d = self.buildings[self.p(id).home as usize].door();
            let p = self.pm(id);
            p.inside = false;
            p.pos = d;
            p.prev = d;
        }
        self.search.brief = matches!(kind, Kind::Hunt | Kind::Watch | Kind::Feed | Kind::Angle);
        let ok = self.walk_to(id, to);
        self.search.brief = false;
        if ok {
            self.pm(id).task = Task { kind, doing: false, t: dur, r };
        } else {
            self.pm(id).task = Task { kind: Kind::Idle, doing: true, t: 4.0, r: 0 };
        }
    }

    pub(super) fn around(&mut self, c: Vec2, r0: f32, r1: f32) -> Vec2 {
        for _ in 0..12 {
            let p = c + Vec2::from_angle(self.rng.f() * 6.283) * self.rng.range(r0, r1);
            if self.world.walkable(p) {
                return p;
            }
        }
        c
    }

    pub fn send_home(&mut self, id: Pid, kind: Kind, dur: f32) {
        let d = self.buildings[self.p(id).home as usize].door();
        self.go(id, kind, d, dur, 0);
    }

    fn building(&self, v: usize, k: BKind) -> Option<u32> {
        self.villages[v].buildings.iter().copied().find(|&b| self.buildings[b as usize].kind == k)
    }

    // ----------------------------------------------------------------- tick
    pub fn tick_person(&mut self, id: Pid) {
        let world = &self.world;
        let p = &mut self.people[id as usize];
        p.prev = p.pos;
        if p.host.is_some() {
            return; // moved with the host
        }
        if let Some(&next) = p.path.last() {
            let d = next - p.pos;
            let dist = d.length();
            let age = (self.day - p.born) / YEAR;
            let mut sp = 2.3;
            if age > 60.0 { sp *= 0.72 }
            if age < 14.0 { sp *= if p.task.kind == Kind::Play { 1.35 } else { 0.95 } }
            if p.carry != Item::None { sp *= 0.8 }
            if p.task.kind == Kind::Limp { sp *= 0.5 }
            if p.task.kind == Kind::Stroll { sp *= 0.6 }
            if self.wet > 0.5 && !p.afloat { sp *= 1.15 }
            sp *= 1.0 - world.slope(p.pos).min(0.8) * 0.45 + world.wear_at(p.pos) * 0.12;
            let s = sp * DT;
            if dist <= s {
                p.pos = next;
                p.path.pop();
            } else {
                let dir = d / dist;
                p.pos += dir * s;
                p.yaw = turn(p.yaw, dir.x.atan2(dir.y), DT * 9.0);
            }
            let (pos, on) = (p.pos, !p.afloat);
            if on && (self.ticks + id as u64) % 8 == 0 {
                self.world.tread(pos, 0.0035);
            }
            return;
        }
        if !p.task.doing {
            p.task.doing = true;
            self.arrive(id);
            return;
        }
        p.task.t -= DT;
        let (kind, r) = (p.task.kind, p.task.r);
        if kind == Kind::Feast && r == 1 {
            // Dancing: go round the fire.
            let c = self.villages[p.village as usize].c;
            let o = p.pos - c;
            let rad = 3.2 + (id % 3) as f32 * 1.15;
            let way = if id % 3 == 1 { -1.0 } else { 1.0 };
            let a = o.to_angle() + way * DT * 1.3 / rad;
            let n = c + Vec2::from_angle(a) * lerp(o.length(), rad, 0.02);
            let d = n - p.pos;
            p.pos = n;
            p.yaw = turn(p.yaw, d.x.atan2(d.y), DT * 6.0);
        }
        if p.task.t <= 0.0 {
            self.finish(id);
        }
    }

    /// The person has reached the place where the task happens.
    fn arrive(&mut self, id: Pid) {
        let k = self.p(id).task.kind;
        let r = self.p(id).task.r;
        let v = self.p(id).village as usize;
        let face = |s: &mut Self, to: Vec2| {
            let d = to - s.p(id).pos;
            s.pm(id).yaw = d.x.atan2(d.y);
        };
        match k {
            Kind::Sleep | Kind::Eat | Kind::Rest | Kind::Visit => self.pm(id).inside = true,
            Kind::Chop => {
                let t = self.world.trees[r as usize].p;
                face(self, t);
            }
            Kind::Hunt | Kind::Watch | Kind::Feed => {
                if let Some(a) = self.wild.get(r) {
                    let at = a.pos;
                    face(self, at);
                }
                if k == Kind::Feed {
                    self.feed(id, r);
                }
            }
            Kind::Angle => {
                // Face the water.
                let me = self.p(id).pos;
                let to = (0..16).map(|i| me + Vec2::from_angle(i as f32 * 0.3927) * 3.5).find(|&q| self.world.is_water(q) || self.world.h(q) < 0.0);
                if let Some(q) = to {
                    face(self, q);
                }
            }
            Kind::Talk => {
                let me = self.p(id).pos;
                let mut best: Option<(f32, Pid)> = None;
                self.near(me, 5.0, |o| {
                    let q = self.p(o);
                    if o != id && matches!(q.task.kind, Kind::Talk | Kind::Sit) && q.task.doing {
                        let d = (q.pos - me).length();
                        if best.is_none_or(|b| d < b.0) {
                            best = Some((d, o));
                        }
                    }
                });
                if let Some((_, o)) = best {
                    self.pm(id).task.r = o + 1;
                    let at = self.p(o).pos;
                    face(self, at);
                    if self.p(o).task.kind == Kind::Talk && self.p(o).task.r == 0 {
                        let q = self.pm(o);
                        q.task.r = id + 1;
                        q.yaw = (me.x - at.x).atan2(me.y - at.y);
                    }
                }
            }
            Kind::Sit | Kind::Tale | Kind::Feast => {
                let c = self.villages[v].c;
                if (c - self.p(id).pos).length() < 20.0 {
                    face(self, c);
                }
            }
            Kind::Boat if r == 0 => {
                // On the jetty: push off to a fishing ground.
                let Some((shore, d)) = self.villages[v].jetty else { return };
                let start = shore + d * 7.0;
                // Row to where the fish are; a skipper with a good nose finds the richest shoal.
                let mut fish: Vec<(f32, Vec2)> = self.wild.shoals.iter().filter(|s| s.river.is_none() && s.n > 6.0).map(|s| ((s.pos - start).length() - s.n * 0.5, s.pos)).filter(|s| (s.1 - start).length() < 95.0).collect();
                fish.sort_by(|a, b| a.0.total_cmp(&b.0));
                fish.truncate(4);
                for k in 0..20 {
                    let q = if k < 8 && !fish.is_empty() {
                        fish[self.rng.below(fish.len())].1 + Vec2::from_angle(self.rng.f() * 6.283) * self.rng.range(2.0, 7.0)
                    } else {
                        start + Vec2::from_angle(d.to_angle() + self.rng.range(-1.0, 1.0)) * self.rng.range(16.0, 55.0)
                    };
                    if World::inside(q) && self.world.water_line(start, q) {
                        let p = self.pm(id);
                        p.afloat = true;
                        p.pos = start;
                        p.prev = start;
                        p.path = vec![q];
                        p.task.r = 1;
                        p.task.doing = false;
                        return;
                    }
                }
            }
            Kind::Boat if r == 2 => {
                let Some((shore, _)) = self.villages[v].jetty else { return };
                let p = self.pm(id);
                p.afloat = false;
                p.pos = shore;
                p.prev = shore;
                p.task.t = 0.0;
            }
            Kind::Fish => {
                if let Some((_, d)) = self.villages[v].jetty {
                    self.pm(id).yaw = d.x.atan2(d.y);
                }
            }
            _ => {}
        }
    }

    /// The task is done; collect its result and choose what comes next.
    fn finish(&mut self, id: Pid) {
        let (kind, r, v) = (self.p(id).task.kind, self.p(id).task.r, self.p(id).village as usize);
        let day = self.day;
        let gain = 0.7 + self.p(id).skill * 0.6;
        match kind {
            Kind::Sleep => {
                let p = self.pm(id);
                p.health = (p.health + 25.0).min(100.0);
            }
            Kind::Eat => {
                let fed = self.villages[v].food > 1.0;
                let p = self.pm(id);
                p.ate = day as u32 + 1;
                p.mood = (p.mood + if fed { 2.0 } else { -5.0 }).clamp(0.0, 100.0);
            }
            Kind::Sow => self.fields[r as usize].sown = (self.fields[r as usize].sown + 0.085 * gain).min(1.0),
            Kind::Tend => self.fields[r as usize].tended = (self.fields[r as usize].tended + 0.05 * gain).min(1.0),
            Kind::Harvest => {
                let f = &mut self.fields[r as usize];
                if f.crop > 0.0 {
                    f.crop = (f.crop - 0.11).max(0.0);
                    self.pm(id).carry = Item::Sheaf;
                }
            }
            Kind::Chop => {
                let t = &mut self.world.trees[r as usize];
                if !t.stump {
                    t.stump = true;
                    t.t = day;
                    let at = t.p;
                    self.world.dirty_trees.push(r);
                    self.startled.push(at);
                    self.pm(id).carry = Item::Log;
                }
            }
            Kind::Fish => {
                let me = self.p(id).pos;
                if self.land_fish(me, 30.0) {
                    self.pm(id).carry = Item::FishBasket;
                }
            }
            Kind::Angle => {
                let me = self.p(id).pos;
                if self.land_fish(me, 14.0) {
                    self.pm(id).carry = Item::FishBasket;
                    self.first_sight(id, "Caught a fish all by myself.");
                }
            }
            Kind::Boat if r == 1 => {
                let Some((shore, d)) = self.villages[v].jetty else { return };
                let me = self.p(id).pos;
                let full = self.land_fish(me, 24.0);
                let mut near = None;
                self.wild.near(me, 26.0, |a, _| if matches!(a.sp, Sp::Dolphin | Sp::Whale | Sp::Seal) { near = Some(a.sp) });
                match near {
                    Some(Sp::Whale) => self.first_sight(id, "Saw a whale come up beside the boat."),
                    Some(Sp::Dolphin) => self.first_sight(id, "Had dolphins playing round the boat."),
                    Some(_) => self.first_sight(id, "Shared the catch with a seal, unwillingly."),
                    None => {}
                }
                let p = self.pm(id);
                p.carry = if full { Item::FishBasket } else { Item::None };
                p.path = vec![shore + d * 7.0];
                p.task = Task { kind: Kind::Boat, doing: false, t: 1.0, r: 2 };
                return;
            }
            Kind::Hunt => {
                let me = self.p(id).pos;
                if let Some(q) = self.wild.get(r).copied() {
                    let d = (q.pos - me).length();
                    if d < 24.0 {
                        if let Some((c, at)) = self.shoot(id, r) {
                            return self.go(id, Kind::Fetch, at, 2.5, c);
                        }
                    } else if d < 90.0 && q.y < 1.0 && self.rng.chance(0.8) && self.world.connected(me, q.pos) {
                        // It moved on: follow the trail.
                        let to = q.pos + (me - q.pos).normalize_or(Vec2::X) * 14.0;
                        return self.go(id, Kind::Hunt, to, 2.0, r);
                    }
                }
            }
            Kind::Fetch => {
                if let Some(i) = self.wild.carcasses.iter().position(|c| c.id == r) {
                    let c = self.wild.carcasses.swap_remove(i);
                    self.pm(id).carry = match c.sp {
                        Sp::Deer => Item::Game,
                        Sp::Boar => Item::Boar,
                        Sp::Wolf => Item::Pelt,
                        _ => Item::SmallGame,
                    };
                }
            }
            Kind::Feed => {
                let p = self.pm(id);
                p.mood = (p.mood + 2.0).min(100.0);
            }
            Kind::Watch => {
                let what = self.wild.get(r).map(|a| (a.sp, a.age(day) < 0.6));
                let p = self.pm(id);
                p.mood = (p.mood + 1.5).min(100.0);
                if let Some((sp, young)) = what {
                    self.first_sight(id, match (sp, young) {
                        (Sp::Deer, true) => "Watched a fawn with its mother.",
                        (Sp::Deer, _) => "Sat still and watched the deer.",
                        (Sp::Seal, true) => "Saw seal pups on the shore.",
                        (Sp::Seal, _) => "Watched the seals basking.",
                        (Sp::Heron, _) => "Watched a heron fish.",
                        (Sp::Duck, true) => "Counted the ducklings.",
                        (Sp::Hare, _) => "Saw hares boxing in the grass.",
                        (Sp::Dolphin, _) => "Saw dolphins from the shore.",
                        _ => return self.decide(id),
                    });
                }
            }
            Kind::Herd => {
                self.villages[v].food += 2.5;
                self.villages[v].wares += 0.35;
            }
            Kind::Haul => {
                let it = std::mem::replace(&mut self.pm(id).carry, Item::None);
                let richer = self.harvest(v);
                let vil = &mut self.villages[v];
                match it {
                    Item::Sheaf => vil.food += 5.5 * gain * richer,
                    Item::Ore => self.craft.towns[v].iron = (self.craft.towns[v].iron + 1.5 * gain).min(120.0),
                    Item::Stone => self.craft.towns[v].stone += 5.0 * gain,
                    Item::FishBasket => vil.food += 4.0 * gain,
                    Item::Game => vil.food += 13.0,
                    Item::Boar => vil.food += 15.0,
                    Item::SmallGame => vil.food += 5.0,
                    Item::Pelt => vil.wares += 5.0,
                    Item::Log => vil.wood += 4.0 * gain,
                    _ => {}
                }
                let p = self.pm(id);
                p.skill = (p.skill + 0.002).min(1.0);
            }
            Kind::Smith => {
                let busy = self.forge(id, v, gain);
                let vil = &mut self.villages[v];
                if !busy && vil.wood >= 1.0 && vil.wares < 90.0 {
                    vil.wood -= 0.6;
                    vil.wares += 0.8 * gain;
                }
            }
            Kind::Dig => self.pm(id).carry = Item::Ore,
            Kind::Quarry => self.pm(id).carry = Item::Stone,
            Kind::Raise => self.wall_done(id, v, r as usize, gain),
            Kind::Mill => {
                if self.villages[v].food > 20.0 {
                    self.villages[v].food += 0.9 * gain;
                }
            }
            Kind::Build => {
                let gain = gain * self.oversight(v);
                let b = &mut self.buildings[r as usize];
                let b_kind = b.kind;
                if b.built < 1.0 {
                    b.built += 0.07 * gain;
                    self.buildings_dirty = true;
                    if b.built >= 1.0 {
                        b.built = 1.0;
                        let (p, k) = (b.p, b.kind.title().to_lowercase());
                        let (name, realm) = (self.villages[v].name.clone(), self.villages[v].realm);
                        self.pm(id).remember(day, format!("Finished building a {k}."));
                        if b_kind == BKind::Monument {
                            return self.unveil(r);
                        }
                        self.tell(What::Work, p, Some(id), realm, format!("A new {k} stands in {name}."));
                    }
                }
            }
            Kind::Trade => {
                self.trade(id, v, r as usize);
                let to = self.villages[v].c;
                let to = self.around(to, 6.0, 10.0);
                self.go(id, Kind::TradeHome, to, 3.0, r);
                return;
            }
            Kind::TradeHome => self.pm(id).carry = Item::None,
            Kind::Herbs => {
                let folk = &self.villages[v].folk;
                if let Some(&o) = folk.iter().find(|&&o| self.p(o).health < 90.0) {
                    self.pm(o).health = (self.p(o).health + 25.0).min(100.0);
                    self.bond(id, o, 6.0);
                }
            }
            Kind::Talk if r > 0 => self.chat(id, r - 1),
            Kind::Tale | Kind::Play | Kind::Stroll | Kind::Sit => {
                let p = self.pm(id);
                p.mood = (p.mood + 0.7).min(100.0);
            }
            Kind::Feast => {
                let p = self.pm(id);
                p.mood = (p.mood + 2.5).min(100.0);
            }
            Kind::Mourn => {
                let p = self.pm(id);
                p.mood = (p.mood + 3.0).min(100.0);
            }
            _ => {}
        }
        self.decide(id);
    }

    fn trade(&mut self, id: Pid, a: usize, b: usize) {
        if a == b || b >= self.villages.len() {
            return;
        }
        let need = |v: &Village| (v.food / (v.folk.len() as f32 * 5.0 + 1.0), v.wares / 30.0, v.wood / 60.0);
        let (x, y) = (need(&self.villages[a]), need(&self.villages[b]));
        let what;
        if x.0 > y.0 {
            let n = (self.villages[a].food * 0.08).min(28.0);
            self.villages[a].food -= n;
            self.villages[b].food += n;
            let w = self.villages[b].wares.min(n * 0.2);
            self.villages[b].wares -= w;
            self.villages[a].wares += w;
            what = "grain";
        } else {
            let w = self.villages[a].wares.min(6.0);
            self.villages[a].wares -= w;
            self.villages[b].wares += w;
            let n = (self.villages[b].food * 0.06).min(w * 4.0);
            self.villages[b].food -= n;
            self.villages[a].food += n;
            what = "tools and wool";
        }
        let what = if self.trade_iron(a, b) > 1.5 { "iron" } else { what };
        // Trade slowly spreads goodwill for the trader's lord.
        let realm = self.villages[a].realm as usize;
        if realm > 0 {
            let h = &mut self.villages[b].hearts[realm];
            *h = (*h + 1.2).min(45.0);
        }
        let name = self.villages[b].name.clone();
        let day = self.day;
        let p = self.pm(id);
        p.skill = (p.skill + 0.01).min(1.0);
        if !p.log.iter().any(|l| l.1.contains(&name)) {
            p.remember(day, format!("Saw {name} for the first time, selling {what}."));
        }
        // Folk met abroad can become friends too.
        let folk = &self.villages[b].folk;
        if !folk.is_empty() {
            let o = folk[self.rng.below(folk.len())];
            self.bond(id, o, 5.0);
        }
    }

    // ----------------------------------------------------------------- choice
    pub fn decide(&mut self, id: Pid) {
        let h = self.hour();
        let day = self.day;
        let p = self.p(id);
        if p.host.is_some() {
            self.pm(id).task = Task { kind: Kind::March, doing: true, t: 1.0, r: 0 };
            return;
        }
        let v = p.village as usize;
        let age = p.age(day);
        let habit = (id % 17) as f32 / 17.0;
        let wake = 5.2 + habit * 1.6 + if p.is(Trait::Idle) { 0.8 } else { 0.0 } - if p.is(Trait::Diligent) { 0.5 } else { 0.0 };
        let mut bed = 20.6 + habit * 1.8 - if age < 14.0 { 1.4 } else { 0.0 };
        let c = self.villages[v].c;
        let feast = self.villages[v].feast.filter(|f| f.0 == day as u32 && h > 16.0);
        if feast.is_some() && age > 5.0 {
            bed = bed.max(22.6);
        }
        if p.carry != Item::None && p.carry != Item::Cart {
            let site = if p.carry == Item::Stone { self.wall_site(v) } else { None };
            let to = match self.building(v, if matches!(p.carry, Item::Log | Item::Ore) { BKind::Smithy } else { BKind::Barn }) {
                _ if site.is_some() => site.unwrap(),
                Some(b) => self.buildings[b as usize].door(),
                None => c,
            };
            return self.go(id, Kind::Haul, to, 1.5, 0);
        }
        if h < wake || h > bed {
            let left = if h > bed { 24.0 - h + wake } else { wake - h };
            return self.send_home(id, Kind::Sleep, left / 24.0 * DAY);
        }
        if p.health < 55.0 {
            return self.send_home(id, Kind::Rest, 40.0);
        }
        if age < 3.0 {
            return self.send_home(id, Kind::Rest, 25.0);
        }
        if feast.is_some() && self.wet < 0.7 {
            let dance = id % 5 < 3 && age > 6.0 && age < 64.0;
            let to = if dance { self.around(c, 3.0, 5.6) } else { self.around(c, 7.0, 10.5) };
            let t = self.rng.range(14.0, 34.0);
            return self.go(id, Kind::Feast, to, t, dance as u32);
        }
        if (11.6..13.6).contains(&h) && p.ate != day as u32 + 1 {
            let home = self.buildings[p.home as usize].door();
            if (home - p.pos).length() < 45.0 {
                return self.send_home(id, Kind::Eat, 7.0);
            }
            let here = p.pos;
            self.pm(id).ate = day as u32 + 1;
            return self.go(id, Kind::Sit, here, 8.0, 0);
        }
        // Grief comes first for a day or so.
        let (job, idle, diligent) = (p.job, p.is(Trait::Idle), p.is(Trait::Diligent));
        let grief = self.villages[v].graves.last().filter(|g| {
            let d = self.p(g.1);
            d.dead.is_some_and(|t| day - t < 1.2) && (d.spouse == Some(id) || d.children.contains(&id) || p.children.contains(&g.1) || p.bonds.iter().any(|b| b.0 == g.1 && b.1 > 35.0))
        });
        if let Some(g) = grief.map(|g| g.0) {
            if self.rng.chance(0.4) {
                let to = self.around(g, 1.0, 2.6);
                return self.go(id, Kind::Mourn, to, 12.0, 0);
            }
        }
        if age < 14.0 {
            return self.childhood(id, v, age, h);
        }
        if h < 17.0 + habit && job != Job::Elder {
            let slack = if idle { 0.22 } else if diligent { 0.01 } else { 0.06 };
            if !self.rng.chance(slack) {
                return self.work(id, v);
            }
        }
        self.leisure(id, v, h);
    }

    fn childhood(&mut self, id: Pid, v: usize, age: f32, h: f32) {
        let c = self.villages[v].c;
        if self.wet > 0.6 && self.rng.chance(0.6) {
            return self.send_home(id, Kind::Rest, 15.0);
        }
        if h > 17.0 && age > 4.0 && self.rng.chance(0.5) {
            let to = self.around(c, 2.4, 4.6);
            return self.go(id, Kind::Tale, to, 16.0, 0);
        }
        if age > 7.0 && self.rng.chance(0.3) {
            // Tag along with a parent who is out working.
            if let Some(ps) = self.p(id).parents {
                let side = self.rng.below(2);
                let q = self.p(ps[side]);
                if q.dead.is_none() && !q.inside && !q.afloat && q.host.is_none() && q.task.doing {
                    let r = q.id;
                    let to = self.around(q.pos, 1.2, 2.5);
                    return self.go(id, Kind::Mend, to, 9.0, r + 1);
                }
            }
        }
        // Animals are more interesting than most things.
        if age > 5.0 && self.rng.chance(0.2) {
            if h < 17.0 && age > 8.0 && self.rng.chance(0.5) {
                if let Some(to) = self.bank(c, 60.0) {
                    return self.go(id, Kind::Angle, to, 22.0, 0);
                }
            }
            if self.go_and_see(id, c, 48.0) {
                return;
            }
        }
        // Tag: run to where another child is.
        let mut other = None;
        let me = self.p(id).pos;
        self.near(me, 22.0, |o| {
            if o != id && self.p(o).task.kind == Kind::Play {
                other = Some(o);
            }
        });
        let to = match other {
            Some(o) if self.rng.chance(0.65) => {
                self.bond(id, o, 0.8);
                let q = self.p(o).pos;
                self.around(q, 0.8, 5.0)
            }
            _ => self.around(c, 3.0, 13.0),
        };
        let t = self.rng.range(0.4, 3.0);
        self.go(id, Kind::Play, to, t, 0)
    }

    fn work(&mut self, id: Pid, v: usize) {
        let season = self.season();
        let day = self.day;
        let c = self.villages[v].c;
        let me = self.p(id).pos;
        let door = |s: &Self, k: BKind| s.building(v, k).map(|b| s.buildings[b as usize].door()).unwrap_or(c);
        if self.town(v).guard {
            // A few keep watch once there are walls to do it from, and one in four helps to raise them.
            let (job, w) = (self.p(id).job, self.town(v).wall.as_ref());
            let gates: Vec<usize> = w.filter(|w| w.whole()).map_or(vec![], |w| w.gates().collect());
            if !gates.is_empty() {
                // One at every gate, a different neighbour each day.
                let able: Vec<Pid> = self.villages[v].folk.iter().copied().filter(|&p| {
                    let p = self.p(p);
                    p.host.is_none() && p.health > 60.0 && !matches!(p.job, Job::Child | Job::Elder | Job::Keeper)
                }).collect();
                let turn = able.iter().position(|&p| p == id).map(|k| (k + day as usize * gates.len()) % able.len());
                if let Some(&g) = turn.and_then(|k| gates.get(k)) {
                    return self.stand_guard(id, v, g, 45.0);
                }
            }
            let spare = match job {
                Job::Builder => id % 2 == 0 || !self.villages[v].buildings.iter().any(|&b| self.buildings[b as usize].built < 1.0),
                Job::Farmer => id % 3 == 0 && season != Season::Autumn || season == Season::Winter,
                Job::Woodcutter | Job::Hunter | Job::Miller => id % 3 == 0,
                _ => false,
            };
            if spare && self.wall_work(id, v) {
                return;
            }
        }
        match self.p(id).job {
            Job::Farmer => {
                let fs = self.villages[v].fields.clone();
                if !fs.is_empty() && season != Season::Winter {
                    for k in 0..fs.len() {
                        let f = fs[(id as usize + k) % fs.len()];
                        let fl = &self.fields[f as usize];
                        let (kind, ok) = match season {
                            Season::Spring => (Kind::Sow, fl.sown < 1.0),
                            Season::Summer => (Kind::Tend, fl.tended < 1.0),
                            _ => (Kind::Harvest, fl.crop > 0.0),
                        };
                        if ok {
                            let (p, d, hf) = (fl.p, fl.dir, fl.half);
                            // Work along the rows, moving on a little each time.
                            let row = if kind == Kind::Harvest { fl.crop } else { self.rng.f() };
                            let a = self.rng.range(-0.9, 0.9) * hf.x;
                            let b = (row * 1.8 - 0.9) * hf.y;
                            let t = self.rng.range(6.0, 10.0);
                            return self.go(id, kind, p + d.perp() * a + d * b, t, f);
                        }
                    }
                }
                let to = door(self, BKind::Barn);
                let to = self.around(to, 0.5, 3.0);
                self.go(id, Kind::Mend, to, 14.0, 0)
            }
            Job::Woodcutter if self.villages[v].wood < 160.0 => {
                let mut r = self.rng.clone();
                let t = self.world.find_tree(me.lerp(c, 0.4), c, 110.0, day, &mut r);
                self.rng = r;
                match t {
                    Some(t) if self.world.connected(c, self.world.trees[t as usize].p) => {
                        let tp = self.world.trees[t as usize].p;
                        let to = tp + (me - tp).normalize_or(Vec2::X) * 1.0;
                        self.go(id, Kind::Chop, to, 15.0, t)
                    }
                    _ => self.leisure(id, v, 12.0),
                }
            }
            Job::Fisher => match self.villages[v].jetty {
                Some((shore, d)) if self.world.connected(c, shore) => {
                    if id % 3 != 0 && self.sky != Sky::Mist {
                        self.go(id, Kind::Boat, shore, 26.0, 0)
                    } else {
                        let to = self.around(shore - d * 1.0, 0.0, 9.0);
                        self.go(id, Kind::Fish, to, 20.0, 0)
                    }
                }
                _ => {
                    let j = self.wanted_job(v);
                    self.set_job(id, if j == Job::Fisher { Job::Farmer } else { j });
                    self.leisure(id, v, 12.0)
                }
            },
            Job::Shepherd => {
                let c = self.villages[v].pasture;
                let to = self.around(c, 2.0, if season == Season::Winter { 7.0 } else { 26.0 });
                self.go(id, Kind::Herd, to, 30.0, 0)
            }
            Job::Hunter => match self.quarry(id, c) {
                Some((a, p)) => {
                    let to = p + (me - p).normalize_or(Vec2::X) * 14.0;
                    let to = if self.world.walkable(to) { to } else { p };
                    self.go(id, Kind::Hunt, to, 2.5, a)
                }
                None => {
                    // Nothing to spare: walk the woods, set snares and leave the herds alone.
                    let to = self.around(c, 40.0, 90.0);
                    self.go(id, Kind::Stroll, to, 8.0, 0)
                }
            },
            Job::Smith => {
                let to = door(self, BKind::Smithy);
                let to = self.around(to, 0.2, 1.8);
                self.go(id, Kind::Smith, to, 18.0, 0)
            }
            Job::Miner => match self.town(v).mine {
                Some(_) if self.town(v).iron >= 120.0 => self.leisure(id, v, 12.0),
                Some(b) => {
                    let to = self.buildings[b as usize].door();
                    let to = self.around(to, 0.2, 1.6);
                    self.go(id, Kind::Dig, to, 14.0, 0)
                }
                None => {
                    let j = self.wanted_job(v);
                    self.set_job(id, j);
                    self.leisure(id, v, 12.0)
                }
            },
            Job::Miller => {
                let to = door(self, BKind::Mill);
                let to = self.around(to, 0.2, 1.8);
                self.go(id, Kind::Mill, to, 18.0, 0)
            }
            Job::Builder => {
                let site = self.villages[v].buildings.iter().copied().find(|&b| self.buildings[b as usize].built < 1.0);
                let (b, kind) = match site {
                    Some(b) => (b, Kind::Build),
                    None => {
                        let l = &self.villages[v].buildings;
                        (l[self.rng.below(l.len())], Kind::Mend)
                    }
                };
                let bd = &self.buildings[b as usize];
                let r = bd.kind.half().length() + 0.9;
                let to = if bd.kind == BKind::Jetty { c } else { bd.p };
                let to = self.around(to, r, r + 0.8);
                self.go(id, kind, to, 12.0, if kind == Kind::Build { b } else { 0 })
            }
            Job::Trader if self.hour() < 11.0 => {
                let near = self.villages[v].near.clone();
                if near.is_empty() {
                    return self.leisure(id, v, 12.0);
                }
                let to = near[self.rng.below(near.len())] as usize;
                let p = self.villages[to].c;
                self.pm(id).carry = Item::Cart;
                let p = self.around(p, 5.0, 9.0);
                self.go(id, Kind::Trade, p, 14.0, to as u32);
                if self.p(id).task.kind != Kind::Trade {
                    self.pm(id).carry = Item::None;
                }
            }
            Job::Trader => {
                let to = door(self, BKind::Stall);
                self.pm(id).carry = Item::None;
                self.go(id, Kind::Talk, to, 16.0, 0)
            }
            Job::Keeper => {
                let k = if self.rng.chance(0.3) { self.villages[v].yard } else { door(self, BKind::Hall) };
                let to = self.around(k, 0.5, 3.0);
                self.go(id, Kind::Keep, to, 14.0, 0)
            }
            Job::Healer => {
                let to = self.around(c, 26.0, 75.0);
                self.go(id, Kind::Herbs, to, 14.0, 0)
            }
            _ => self.leisure(id, v, 12.0),
        }
    }

    fn leisure(&mut self, id: Pid, v: usize, h: f32) {
        let c = self.villages[v].c;
        let p = self.p(id);
        let elder = p.job == Job::Elder;
        let watcher = p.is(Trait::Curious) || p.is(Trait::Dreamy) || p.is(Trait::Kind);
        if self.wet < 0.5 && h < 19.5 && self.rng.chance(if watcher { 0.22 } else { 0.07 }) && self.go_and_see(id, c, if elder { 40.0 } else { 75.0 }) {
            return;
        }
        let p = self.p(id);
        let mut w = [4.0, 1.2, 1.6, 1.2, 1.2]; // talk, stroll, sit, home, visit
        if p.is(Trait::Talkative) || p.is(Trait::Cheerful) { w[0] *= 2.0 }
        if p.is(Trait::Quiet) || p.is(Trait::Timid) { w[0] *= 0.4 }
        if p.is(Trait::Dreamy) || p.is(Trait::Curious) { w[1] *= 3.0 }
        if p.is(Trait::Gloomy) || p.is(Trait::Gruff) { w[3] *= 1.8 }
        if elder { w[1] *= 0.5; w[2] *= 3.0 }
        if self.wet > 0.5 || (self.season() == Season::Winter && h > 18.5) { w[3] *= 6.0; w[4] *= 2.0 }
        let mut k = self.rng.f() * w.iter().sum::<f32>();
        let mut i = 0;
        while i < 4 && k > w[i] {
            k -= w[i];
            i += 1;
        }
        let t = self.rng.range(9.0, 18.0);
        match i {
            0 => {
                let to = self.around(c, 5.0, 10.0);
                self.go(id, Kind::Talk, to, t, 0)
            }
            1 => {
                let to = self.around(c, 18.0, 55.0);
                self.go(id, Kind::Stroll, to, 5.0, 0)
            }
            2 if elder && h > 16.5 => {
                let to = self.around(c, 2.2, 3.4);
                self.go(id, Kind::Tale, to, t * 1.5, 1)
            }
            2 => {
                let to = self.around(c, 6.0, 11.0);
                self.go(id, Kind::Sit, to, t, 0)
            }
            3 => self.send_home(id, Kind::Rest, t * 1.6),
            _ => {
                let friend = self.p(id).bonds.iter().filter(|b| b.1 > 12.0 && self.p(b.0).dead.is_none() && self.p(b.0).village as usize == v).map(|b| b.0).next();
                match friend {
                    Some(f) => {
                        let d = self.buildings[self.p(f).home as usize].door();
                        self.bond(id, f, 1.5);
                        self.go(id, Kind::Visit, d, t, f + 1)
                    }
                    None => self.send_home(id, Kind::Rest, t),
                }
            }
        }
    }

    /// Walk over to an animal near the village, to feed it or just to look.
    fn go_and_see(&mut self, id: Pid, c: Vec2, r: f32) -> bool {
        let Some((a, at, sp)) = self.sight(c, r) else { return false };
        let me = self.p(id).pos;
        let feed = matches!(sp, Sp::Duck | Sp::Hen);
        let gap = match sp { Sp::Hen => 1.5, Sp::Duck => 3.0, Sp::Dolphin => 6.0, _ => 7.5 };
        let to = (0..10).map(|k| at + Vec2::from_angle((me - at).to_angle() + k as f32 * 0.63) * (gap + k as f32 * 0.35)).find(|&p| self.world.walkable(p) && self.world.connected(c, p));
        let Some(to) = to else { return false };
        self.go(id, if feed { Kind::Feed } else { Kind::Watch }, to, 13.0, a);
        true
    }
    /// A place at the water's edge, sea or river.
    fn bank(&mut self, c: Vec2, r: f32) -> Option<Vec2> {
        for _ in 0..24 {
            let p = c + Vec2::from_angle(self.rng.f() * 6.283) * self.rng.range(12.0, r);
            if self.world.walkable(p) && self.world.connected(c, p) && (0..8).any(|i| self.world.is_water(p + Vec2::from_angle(i as f32 * 0.785) * 3.0)) {
                return Some(p);
            }
        }
        None
    }
    /// Try for a basket of fish. The thinner the shoal, the poorer the luck.
    fn land_fish(&mut self, at: Vec2, reach: f32) -> bool {
        match self.wild.shoal_near(at, reach) {
            Some(i) => {
                let s = &mut self.wild.shoals[i];
                let ok = self.rng.chance(0.4 + 0.58 * (s.n / s.room).min(1.0));
                if ok {
                    s.n -= 1.6;
                }
                ok
            }
            None => self.rng.chance(0.4), // crabs and mussels
        }
    }

    // ----------------------------------------------------------------- words
    pub fn doing(&self, id: Pid) -> String {
        let p = self.p(id);
        if let Some(d) = p.dead {
            return format!("Buried in {} ({}).", self.villages[p.village as usize].name, self.date(d));
        }
        let going = !p.task.doing;
        let r = p.task.r;
        let nm = |i: u32| self.people.get(i as usize).map(|p| p.name.clone()).unwrap_or_default();
        if let Some(h) = p.host.and_then(|h| self.host(h)) {
            let cap = self.p(h.captain).name.clone();
            return match (p.captain, h.fighting) {
                (true, true) => "Leading a skirmish.".into(),
                (true, _) => h.describe(self),
                (_, true) => format!("Fighting beside {cap}."),
                _ if h.path.is_empty() => format!("Resting in {cap}'s camp."),
                _ => format!("On the march with {cap}."),
            };
        }
        match (p.task.kind, going) {
            (Kind::Sleep, true) => "Heading home to bed.".into(),
            (Kind::Sleep, _) => "Asleep.".into(),
            (Kind::Eat, true) => "Going home for a meal.".into(),
            (Kind::Eat, _) => "Eating with the family.".into(),
            (Kind::Rest, true) => "Heading home.".into(),
            (Kind::Rest, _) => if p.health < 60.0 { "In bed, mending.".into() } else { "Resting by the hearth.".into() },
            (Kind::Sow, true) | (Kind::Tend, true) | (Kind::Harvest, true) => "Walking out to the fields.".into(),
            (Kind::Sow, _) => "Sowing the spring furrows.".into(),
            (Kind::Tend, _) => "Weeding between the rows.".into(),
            (Kind::Harvest, _) => "Cutting the ripe corn.".into(),
            (Kind::Haul, _) => match p.carry {
                Item::Log => "Hauling timber back to the village.".into(),
                Item::FishBasket => "Carrying home the catch.".into(),
                Item::Game => "Bringing home a deer.".into(),
                Item::Boar => "Bringing home a wild boar.".into(),
                Item::SmallGame => "Bringing home something for the pot.".into(),
                Item::Pelt => "Bringing home a wolfskin.".into(),
                Item::Ore => "Carrying ore to the smithy.".into(),
                Item::Stone => "Hauling stone for the wall.".into(),
                _ => "Carrying a sheaf to the barn.".into(),
            },
            (Kind::Chop, true) => "Off to the woods with an axe.".into(),
            (Kind::Chop, _) => "Felling a tree.".into(),
            (Kind::Fish, true) => "Walking down to the shore.".into(),
            (Kind::Fish, _) => "Fishing from the shore.".into(),
            (Kind::Boat, _) => match (p.afloat, r) {
                (true, 2) => "Rowing home with the catch.".into(),
                (true, _) if going => "Rowing out to the fishing grounds.".into(),
                (true, _) => "Hauling nets, out on the water.".into(),
                _ => "Walking down to the boats.".into(),
            },
            (Kind::Herd, _) => "Minding the flock.".into(),
            (Kind::Hunt, _) => match self.wild.get(r) {
                Some(a) if going => format!("Stalking {}.", a.sp.spec().many),
                Some(a) => format!("Taking aim at a {}.", a.sp.spec().name),
                None => "Reading tracks.".into(),
            },
            (Kind::Fetch, _) => "Fetching the kill.".into(),
            (Kind::Angle, true) => "Off to the water with a fishing rod.".into(),
            (Kind::Angle, _) => "Fishing with a rod and a worm.".into(),
            (Kind::Feed, going) => {
                let a = self.wild.get(r).map_or("birds", |a| a.sp.spec().many);
                if going { format!("Going to feed the {a}.") } else { format!("Feeding the {a}.") }
            }
            (Kind::Watch, going) => {
                let a = self.wild.get(r).map_or("wildlife", |a| a.sp.spec().many);
                if going { format!("Going to look at the {a}.") } else { format!("Watching the {a}.") }
            }
            (Kind::Smith, _) => match self.town(p.village as usize).order.filter(|_| self.forge_wants(p.village as usize).is_none()) {
                Some(m) => format!("Making {} at the smithy.", m.spec().many),
                None => "Working at the anvil.".into(),
            },
            (Kind::Dig, true) => "Walking up to the mine.".into(),
            (Kind::Dig, _) => "Digging for iron.".into(),
            (Kind::Quarry, true) => "Off to break stone for the wall.".into(),
            (Kind::Quarry, _) => "Breaking stone for the wall.".into(),
            (Kind::Raise, _) => "Laying stone on the village wall.".into(),
            (Kind::Guard, true) => "Hurrying to the gate.".into(),
            (Kind::Guard, _) => "Keeping watch from the wall.".into(),
            (Kind::Mill, _) => "Grinding flour.".into(),
            (Kind::Build, _) if self.buildings.get(r as usize).is_some_and(|b| b.kind == BKind::Monument) => "Raising a monument.".into(),
            (Kind::Build, _) => "Raising a new house.".into(),
            (Kind::Mend, _) if p.job == Job::Child => format!("Helping {} at work.", nm(r.saturating_sub(1))),
            (Kind::Mend, _) => "Mending tools and thatch.".into(),
            (Kind::Trade, true) => format!("On the road to {} with a cart.", self.villages[r as usize].name),
            (Kind::Trade, _) => format!("Haggling in {}.", self.villages[r as usize].name),
            (Kind::TradeHome, _) => "On the road home with a cart.".into(),
            (Kind::Keep, _) => "Tending the hall and the graves.".into(),
            (Kind::Herbs, _) => "Gathering herbs.".into(),
            (Kind::Talk, false) if r > 0 => format!("Talking with {}.", nm(r - 1)),
            (Kind::Talk, _) => "Looking for company on the green.".into(),
            (Kind::Stroll, _) => "Out for a walk.".into(),
            (Kind::Sit, _) => "Sitting and watching the world.".into(),
            (Kind::Play, _) => "Playing.".into(),
            (Kind::Tale, _) if r == 1 => "Telling old stories by the fire.".into(),
            (Kind::Tale, _) => "Listening to stories by the fire.".into(),
            (Kind::Visit, _) => format!("Visiting {}.", nm(r.saturating_sub(1))),
            (Kind::Feast, true) => "Hurrying to the feast.".into(),
            (Kind::Feast, _) => if r == 1 { "Dancing round the fire.".into() } else { "Enjoying the feast.".into() },
            (Kind::Mourn, _) => "Standing by a grave.".into(),
            (Kind::Limp, _) => "Limping home, wounded.".into(),
            (Kind::Move, _) => "Moving to a new home.".into(),
            _ => "Lingering.".into(),
        }
    }

    /// Something on this person's mind, built from their own circumstances.
    pub fn thought(&self, id: Pid) -> String {
        let p = self.p(id);
        if p.dead.is_some() {
            return String::new();
        }
        let v = &self.villages[p.village as usize];
        let mut t: Vec<String> = vec![];
        let day = self.day;
        for &c in p.children.iter().chain(p.spouse.iter()).chain(p.parents.iter().flatten()) {
            let q = self.p(c);
            if let Some(h) = q.host.and_then(|h| self.host(h)) {
                if p.host != q.host {
                    t.push(format!("I hope {} is safe with {}.", q.name, self.p(h.captain).name));
                }
            }
            if q.dead.is_some_and(|d| day - d < 6.0) {
                t.push(format!("The house is quiet without {}.", q.name));
            }
        }
        let mut b = p.bonds.clone();
        b.sort_by(|a, b| b.1.total_cmp(&a.1));
        if let Some(&(f, k)) = b.first() {
            let q = self.p(f);
            if q.dead.is_none() && k > 25.0 {
                let age = p.age(day);
                if p.spouse.is_none() && q.spouse.is_none() && age > 17.0 && q.female != p.female && self.may_wed(id, f) {
                    t.push(format!("I keep thinking about {}.", q.name));
                } else if Some(f) != p.spouse {
                    t.push(format!("{} is good company.", q.name));
                }
            }
        }
        if v.food < v.folk.len() as f32 {
            t.push("The barn is nearly empty.".into());
        } else if v.food > v.folk.len() as f32 * 8.0 {
            t.push("We shall eat well this year.".into());
        }
        t.push(match self.season() {
            Season::Spring => "The birches are turning green.",
            Season::Summer => "These evenings go on for ever.",
            Season::Autumn => "Smell that? Woodsmoke and apples.",
            Season::Winter => "Cold enough to hear the ice sing.",
        }.into());
        if self.wet > 0.5 && self.season() != Season::Winter {
            t.push("Rain again. Good for the barley.".into());
        }
        if let Some(a) = self.wild.animals.iter().find(|a| a.owner == Some(id)) {
            t.push(match a.sp {
                Sp::Dog => "That dog is worth two men with sticks.".into(),
                s => format!("My {} follows me everywhere.", s.spec().young),
            });
        }
        match p.job {
            Job::Fisher => {
                let (n, room) = self.wild.shoals.iter().filter(|s| s.river.is_none() && (s.pos - v.c).length() < 160.0).fold((0.0, 0.1), |a, s| (a.0 + s.n, a.1 + s.room));
                t.push(if n / room < 0.4 { "The shoals are thin this year. We should let them be." } else { "Follow the gulls and you will find the fish." }.into());
            }
            Job::Hunter => t.push(if self.wild.count(Sp::Deer) <= 115 { "Too few deer. We leave them alone until they are more." } else { "Upwind and slowly. That is all there is to it." }.into()),
            Job::Shepherd => t.push("I heard something howl last night. I'll stay near the flock.".into()),
            Job::Farmer if matches!(self.season(), Season::Spring | Season::Autumn) => t.push("Those crows eat more than my children do.".into()),
            _ => {}
        }
        if v.hearts[v.realm as usize] < 30.0 && v.realm > 0 {
            t.push("Our lord asks too much of us.".into());
        }
        if let Some(l) = p.log.last() {
            if day - l.0 < 3.0 {
                t.push(format!("Still thinking: \"{}\"", l.1));
            }
        }
        let tr = match p.traits[0] {
            Trait::Cheerful => "What a day to be alive.",
            Trait::Gloomy => "It will get worse, you'll see.",
            Trait::Diligent => "No sense in standing about.",
            Trait::Idle => "That can surely wait until tomorrow.",
            Trait::Brave => "I'd follow a good captain over those hills.",
            Trait::Timid => "I don't like the look of strangers.",
            Trait::Kind => "Someone ought to look in on the old folk.",
            Trait::Gruff => "Folk talk too much.",
            Trait::Curious => "I wonder what lies past the river.",
            Trait::Dreamy => "That cloud looks just like a whale.",
            Trait::Talkative => "Have you heard the latest?",
            Trait::Quiet => "I like it best when the wind does the talking.",
        };
        t.push(tr.into());
        t[((day * 3.0) as usize + id as usize) % t.len()].clone()
    }
}
