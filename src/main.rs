#![cfg_attr(windows, windows_subsystem = "windows")] // no console window beside the game
mod app;
mod audio;
mod game;
mod gfx;
mod isle;
mod sim;
mod ui;
mod util;
#[cfg(windows)]
mod windows;
mod world;

/// Reads `--name value` from the command line.
fn arg(name: &str) -> Option<String> {
    let a: Vec<String> = std::env::args().collect();
    a.iter().position(|x| x == name).and_then(|i| a.get(i + 1).cloned())
}
fn num(name: &str, or: f32) -> f32 {
    arg(name).and_then(|s| s.parse().ok()).unwrap_or(or)
}

fn main() {
    #[cfg(windows)]
    windows::prepare();
    let flag = |n: &str| std::env::args().any(|a| a == n);
    let clock = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.as_secs() as u32 % 100_000);
    if flag("--simulate") {
        return simulate(num("--seed", 7.0) as u32, num("--years", 1.0));
    }
    if flag("--atlas") {
        return atlas(&arg("--atlas").unwrap(), arg("--seed").and_then(|s| s.parse().ok()).unwrap_or(1));
    }
    if flag("--shots") {
        return shots(num("--seed", 7.0) as u32);
    }
    let seed = num("--seed", clock as f32) as u32;
    // The title screen shows the land you left, or a fresh one.
    let sim = game::Game::load().unwrap_or_else(|_| sim::Sim::new(seed, sim::Rivals::Neighbourly));
    let mut g = game::Game::new(sim);
    g.new_seed = seed;
    if let Ok(s) = std::fs::read_to_string(app::settings_path()) {
        g.use_settings(&s);
    }
    g.scale = num("--scale", g.scale);
    g.sharp = num("--sharp", g.sharp);
    if flag("--mute") {
        g.music = false;
        g.sound = false;
    }
    let test = arg("--test-seconds").and_then(|s| s.parse().ok());
    app::run(g, flag("--windowed"), test);
}

/// Render still pictures without opening a window, for checking the look of the game:
/// (a village can also be a place, as metres east and south of yours, like -60:11)
/// --shots "day,village,distance,yaw,tilt,ui,file;..." where ui is none, play, person, village, ask, help or title.
fn shots(seed: u32) {
    let list = arg("--shots").unwrap();
    let size = arg("--size").unwrap_or_else(|| "5120x1440".into());
    let (w, h) = size.split_once('x').map(|(a, b)| (a.parse::<u32>().unwrap(), b.parse::<u32>().unwrap())).unwrap();
    let inst = gfx::wgpu_instance();
    let (mut gpu, _) = gfx::Gpu::new(&inst, None);
    let mut g = game::Game::new(sim::Sim::new(seed, sim::Rivals::Contested));
    g.size = glam::vec2(w as f32, h as f32);
    (gpu.sharp, gpu.light) = (num("--sharp", 1.0), std::env::args().any(|a| a == "--light"));
    g.light = gpu.light;
    g.log = num("--log", 0.0);
    let ctx = egui::Context::default();
    ui::setup(&ctx);
    for shot in list.split(';') {
        let p: Vec<&str> = shot.split(',').collect();
        let f = |i: usize| p[i].parse::<f32>().unwrap();
        while g.sim.day < f(0) {
            g.sim.tick();
        }
        let off = p[1].split_once(':').map(|(a, b)| glam::vec2(a.parse().unwrap(), b.parse().unwrap()));
        let v = if off.is_some() || f(1) < 0.0 { g.sim.villages.iter().position(|v| v.realm == 1).unwrap_or(0) } else { f(1) as usize };
        g.goal = gfx::scene::Camera { at: g.sim.villages[v].c + off.unwrap_or_default(), y: 0.0, yaw: f(3), dist: f(2), tilt: f(4) };
        g.mode = if p[5] == "title" { game::Mode::Title } else if p[5] == "menu" { game::Mode::Menu } else { game::Mode::Play };
        g.help = p[5] == "help";
        g.sel = if p[5] == "village" { game::Sel::Village(v) } else { game::Sel::None };
        if p[5] == "person" {
            g.meet_someone();
            g.goal.dist = f(2);
        }
        if p[5] == "voyage" || p[5] == "retinue" {
            let home = g.sim.villages.iter().position(|v| v.realm == sim::PLAYER).unwrap();
            for k in 0..3 {
                if let Some(h) = g.sim.raise_captain(home, sim::PLAYER) {
                    let c = g.sim.host(h).unwrap().captain;
                    g.sim.learn(c, sim::Knack::ALL[k], 0.3 + 0.25 * k as f32);
                }
            }
            let c = g.sim.hosts[0].captain;
            while g.sim.p(c).dead.is_none() {
                g.sim.hurt(c, 90.0, true);
            }
            g.plan_voyage();
            if p[5] == "retinue" {
                g.sail();
                (g.size, g.sel) = (glam::vec2(w as f32, h as f32), game::Sel::Retinue);
            }
        }
        if p[5] == "trade" {
            g.sel = game::Sel::Trade;
        }
        if p[5] == "spy" {
            // A spy in the Red Thane's village, with a host there to report on.
            let at = |g: &game::Game, r: u8| g.sim.villages.iter().position(|v| v.realm == r).unwrap();
            let (home, v) = (at(&g, sim::PLAYER), at(&g, 2));
            g.sim.villages[home].wares = 90.0;
            let id = g.sim.send_spy(v).unwrap();
            while g.sim.spy(id).is_some_and(|s| !s.there) {
                g.sim.tick();
            }
            g.goal.at = g.sim.villages[v].c;
            g.sel = game::Sel::Person(id);
        }
        if p[5] == "wildlife" {
            g.sel = game::Sel::Wildlife;
        }
        // "see-wolf" (or "only-wolf", without panels) follows the first wolf that is about, "see-fish" a shoal and "see-hunt" somebody hunting.
        if let Some(n) = p[5].strip_prefix("see-").or(p[5].strip_prefix("only-")) {
            let home = g.goal.at;
            let busy = [("hunt", sim::Kind::Hunt), ("feed", sim::Kind::Feed), ("angle", sim::Kind::Angle), ("watch", sim::Kind::Watch), ("boat", sim::Kind::Boat)].iter().find(|b| b.0 == n).map(|b| b.1);
            for _ in 0..3000 {
                if busy.is_none_or(|k| g.sim.live.iter().any(|&i| { let t = &g.sim.p(i).task; t.kind == k && t.doing })) {
                    break;
                }
                g.sim.tick();
            }
            if n == "standoff" {
                for _ in 0..60_000 {
                    if g.sim.hosts.iter().any(|h| h.facing.is_some_and(|f| f.1 > 10.0)) {
                        break;
                    }
                    g.sim.tick();
                }
            }
            if n == "smithy" || n == "mine" {
                // The first village with a mine, a full rack and an armed host by the fire.
                let v = if n == "mine" { g.sim.craft.towns.iter().position(|t| t.mine.is_some()).unwrap() } else { v };
                [sim::Make::Bows, sim::Make::Swords].iter().for_each(|&m| g.sim.craft.towns[v].add(m, 14));
                (0..300).for_each(|_| g.sim.tick());
                let k = if n == "mine" { sim::BKind::Mine } else { sim::BKind::Smithy };
                let b = g.sim.buildings.iter().find(|b| b.village as usize == v && b.kind == k).unwrap();
                g.goal.at = b.door();
                g.goal.yaw += b.dir.x.atan2(b.dir.y);
            }
            if n == "monument" || n == "mourning" {
                // One finished, or one with the builders still at it.
                let c = g.sim.hosts[0].captain;
                g.sim.learn(c, sim::Knack::Battle, 0.9);
                g.sim.learn(c, sim::Knack::March, 0.8);
                while g.sim.p(c).dead.is_none() {
                    g.sim.hurt(c, 90.0, true);
                }
                let b = g.sim.buildings.iter().position(|b| b.kind == sim::BKind::Monument).unwrap();
                for _ in 0..20 * 1920 {
                    let at = g.sim.buildings[b].built;
                    if at >= 1.0 || (n == "mourning" && at > 0.4) {
                        break;
                    }
                    g.sim.tick();
                }
                let b = &g.sim.buildings[b];
                g.goal.at = b.p;
                g.goal.yaw += b.dir.x.atan2(b.dir.y);
            }
            if n == "walls" || n == "siege" || n == "raising" {
                // A village with walls, or with a host at its gates.
                g.sim.set_guard(v, true);
                if n != "raising" {
                    g.sim.finish_wall(v);
                }
                for m in [sim::Make::Bows, sim::Make::Swords] {
                    g.sim.craft.towns[v].add(m, 6);
                }
                if n == "siege" {
                    let (at, id) = (g.sim.villages[v].c, g.sim.hosts.iter().find(|h| h.realm == 2).unwrap().id);
                    g.sim.host_mut(id).unwrap().posture = sim::Posture::Fierce;
                    g.sim.order(id, sim::Order::Village(v as u16, sim::Deed::WinOver));
                    for _ in 0..12_000 {
                        g.sim.tick();
                        if g.sim.town(v).siege > 0 && g.sim.ticks % 200 == 0 {
                            break;
                        }
                    }
                    let to = g.sim.host(id).map_or(at, |h| h.pos);
                    g.goal.at = to;
                } else {
                    for _ in 0..num("--wait", 60.0) as usize * 20 {
                        g.sim.tick();
                    }
                }
            }
            let w = &g.sim.wild;
            g.sel = if n == "monument" {
                game::Sel::House(g.sim.buildings.iter().position(|b| b.kind == sim::BKind::Monument).unwrap() as u32)
            } else if n == "captain" {
                g.active.map_or(game::Sel::None, game::Sel::Host)
            } else if n == "standoff" {
                g.sim.hosts.iter().find(|h| h.facing.is_some()).map_or(game::Sel::None, |h| game::Sel::Host(h.id))
            } else if let Some(k) = busy {
                g.sim.live.iter().find(|&&i| { let t = &g.sim.p(i).task; t.kind == k && t.doing }).map_or(game::Sel::None, |&i| game::Sel::Person(i))
            } else if n == "fish" {
                w.shoal_near(home, 2000.0).map_or(game::Sel::None, game::Sel::Shoal)
            } else {
                w.animals.iter().filter(|a| a.sp.spec().name == n && a.act != sim::Act::Den).min_by(|a, b| (a.pos - home).length().total_cmp(&(b.pos - home).length())).map_or(game::Sel::None, |a| game::Sel::Animal(a.id))
            };
            g.follow = true;
            if let game::Sel::Animal(a) = g.sel {
                g.goal.yaw += g.sim.wild.get(a).unwrap().yaw;
            }
            g.update(0.0);
        }
        g.cam = g.goal.clone();
        g.fresh_land = true;
        for _ in 0..40 {
            g.update(sim::DT);
        }
        g.cam = g.goal.clone();
        g.update(0.0001);
        g.ask = (p[5] == "ask").then(|| (g.sim.villages[v].near.first().map_or(v, |&n| n as usize), g.size * 0.35));
        app::prepare(&mut g, &mut gpu, 0.0);
        let mut ui = None;
        for k in 0..3 {
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w as f32, h as f32))), time: Some(ctx.cumulative_frame_nr() as f64 + k as f64), ..Default::default() };
            let out = ctx.run(input, |c| if p[5] != "none" && !p[5].starts_with("only-") { ui::draw(c, &mut g) });
            let jobs = ctx.tessellate(out.shapes, 1.0);
            let sc = app::picture(&mut g, (w, h), 0.01);
            if k < 2 {
                // Lets egui settle its layout and uploads its fonts.
                gpu.save_png(&sc, (w, h), Some((jobs, out.textures_delta, 1.0)), "");
            } else {
                ui = Some((jobs, out.textures_delta, 1.0));
            }
        }
        let t = std::time::Instant::now();
        let sc = app::picture(&mut g, (w, h), 0.01);
        let a = t.elapsed();
        gpu.save_png(&sc, (w, h), ui, p[6]);
        if std::env::args().any(|a| a == "--bench") {
            println!("{}: {:.2} ms a frame", p[6], gpu.bench(&sc, (w, h), 60));
        }
        println!("{}: {} hour {:.1} at {}, scene {a:?}, {} instances", p[6], g.sim.date(g.sim.day), g.sim.hour(), g.sim.villages[v].name, sc.batches.iter().map(|b| b.len()).sum::<usize>());
    }
}

fn simulate(seed: u32, years: f32) {
    let t = std::time::Instant::now();
    let r = match arg("--rivals").as_deref() {
        Some("none") => sim::Rivals::None,
        Some("neighbourly") => sim::Rivals::Neighbourly,
        _ => sim::Rivals::Contested,
    };
    let mut s = sim::Sim::new(seed, r);
    println!("land in {:?}: {} villages, {} people, {} trees, {} rivers, {} bridges, {} fields", t.elapsed(), s.villages.len(), s.live.len(), s.world.trees.len(), s.world.rivers.len(), s.world.bridges.len(), s.fields.len());
    let t = std::time::Instant::now();
    let end = s.day + years * sim::YEAR;
    let mut last = s.day as u32;
    let mut worst = 0u128;
    let bot = std::env::args().any(|a| a == "--stand-in");
    let (mut had, mut lost, mut won_at) = (1, 0, None);
    let mut fates = std::collections::BTreeMap::<String, u32>::new();
    let (mut led, mut fell): (Vec<(u32, u32)>, [usize; 3]) = (vec![], [0; 3]);
    while s.day < end {
        if s.ticks % 20 == 0 {
            // Captains killed in fights, dead of something else, or too badly hurt to go on.
            for &(h, c) in led.iter().filter(|l| s.host(l.0).is_none_or(|h| h.captain != l.1)) {
                let name = s.p(c).full();
                match s.p(c).dead {
                    Some(_) if s.events.iter().rev().take(60).any(|e| e.text.starts_with(&name) && e.text.contains("in a skirmish")) => fell[0] += 1,
                    Some(_) => fell[1] += 1,
                    None if s.host(h).is_some() => fell[2] += 1,
                    None => {}
                }
            }
            led = s.hosts.iter().filter(|h| h.militia.is_none()).map(|h| (h.id, h.captain)).collect();
        }
        if bot && s.ticks % 200 == 0 {
            stand_in(&mut s);
        }
        let q = std::time::Instant::now();
        s.tick();
        worst = worst.max(q.elapsed().as_micros());
        let now = s.holdings(sim::PLAYER);
        lost += usize::from(now < had);
        had = now;
        if s.won && won_at.is_none() {
            won_at = Some(s.day / sim::YEAR);
        }
        for (_, how) in s.wild.fates.drain(..) {
            *fates.entry(if let Some(i) = how.find(" fell to ") { how[..i].to_string() + " was shot." } else { how }).or_insert(0) += 1;
        }
        if s.day as u32 != last {
            last = s.day as u32;
            if last % 2 == 0 {
                let f: f32 = s.villages.iter().map(|v| v.food).sum::<f32>() / s.live.len() as f32;
                let w: f32 = s.villages.iter().map(|v| v.wood).sum::<f32>() / s.villages.len() as f32;
                let g: f32 = s.villages.iter().map(|v| v.wares).sum::<f32>() / s.villages.len() as f32;
                let low = s.villages.iter().filter(|v| v.food < 1.0).count();
                let m: f32 = s.live.iter().map(|&p| s.p(p).mood).sum::<f32>() / s.live.len() as f32;
                let r: Vec<usize> = (0..5).map(|r| s.holdings(r)).collect();
                println!("{:<18} pop {} food/head {f:.1} (empty {low}) wood {w:.0} wares {g:.0} mood {m:.0} realms {r:?} hosts {}\n     {}", s.date(s.day), s.live.len(), s.hosts.len(), sim::Sp::ALL.iter().map(|&a| format!("{} {}", a.spec().name, s.wild.count(a))).chain([format!("sheep {} fish {:.0} thin shoals {} grass {:.2}", s.sheep.len(), s.wild.fish(), s.wild.shoals.iter().filter(|h| h.n < h.room * 0.5).count(), s.wild.forage.iter().sum::<f32>() / s.wild.forage.iter().filter(|f| **f > 0.0).count().max(1) as f32)]).collect::<Vec<_>>().join(", "));
            }
        }
    }
    for h in &s.hosts {
        let v = s.villages.iter().min_by(|a, b| (a.c - h.pos).length().total_cmp(&(b.c - h.pos).length())).unwrap();
        println!("host realm {} size {} food {:.0} {:?} path {} think {:.0} note '{}' near {} ({:.0}) hearts {:?} connected {}", h.realm, h.size(), h.food, h.order, h.path.len(), h.think, h.note, v.name, (v.c - h.pos).length(), v.hearts, s.villages.iter().filter(|v| s.world.connected(h.pos, v.c)).count());
    }
    let n = |w: sim::What| s.events.iter().filter(|e| e.what == w).count();
    println!("{:.0} ticks/s, worst tick {worst} us; recent events: births {} deaths {} love {} rule {} clash {}", (years * sim::YEAR * sim::DAY / sim::DT) / t.elapsed().as_secs_f32(), n(sim::What::Birth), n(sim::What::Death), n(sim::What::Love), n(sim::What::Rule), n(sim::What::Clash));
    println!("player: won {}, lost a village {lost} times, holds {had}", won_at.map_or("never".into(), |y| format!("after {y:.1} years")));
    println!("captains: {} killed in fights, {} died otherwise, {} hurt and replaced", fell[0], fell[1], fell[2]);
    let deals: Vec<(bool, bool, f32)> = (0..s.villages.len()).flat_map(|v| s.partners(v).into_iter().map(move |(o, k)| (v, o, k))).map(|(v, o, k)| (s.kindred(v, o), s.villages[v].realm > 0 && s.villages[v].realm == s.villages[o].realm, k)).collect();
    println!("trade: {:.0} silver lately, {:.0} between villages loyal to one lord; purses {:.0?}; on the road {}", deals.iter().map(|d| d.2).sum::<f32>() * 0.5, deals.iter().filter(|d| d.0).map(|d| d.2).sum::<f32>() * 0.5, s.market.stalls.iter().map(|m| m.silver).collect::<Vec<_>>(), s.market.carts.len());
    println!("goods: {}", sim::Good::ALL.iter().map(|&k| { let l: Vec<f32> = (0..s.villages.len()).map(|v| s.store(v, k)).collect(); format!("{} {:.0}/{:.0}/{:.0}", k.spec().name, l.iter().copied().fold(f32::MAX, f32::min), l.iter().sum::<f32>() / l.len() as f32, l.iter().copied().fold(0.0, f32::max)) }).collect::<Vec<_>>().join(", "));
    println!("monuments: {}", s.buildings.iter().filter(|b| b.kind == sim::BKind::Monument).map(|b| format!("{} in {} ({:.0} %)", s.p(b.folk[0]).full(), s.villages[b.village as usize].name, b.built * 100.0)).collect::<Vec<_>>().join(", "));
    println!("learned: {}", s.hosts.iter().filter(|h| h.militia.is_none()).map(|h| format!("{}:{}", h.realm, sim::Knack::ALL.iter().map(|&k| format!("{:.0}", s.knack(h.captain, k) * 100.0)).collect::<Vec<_>>().join("/"))).collect::<Vec<_>>().join("  "));
    let told = |w: &str| s.events.iter().filter(|e| e.text.contains(w)).count();
    let (mut iron, mut made) = (0.0, [0usize; 3]);
    for (v, t) in s.craft.towns.iter().enumerate() {
        iron += t.iron;
        sim::Make::ALL.iter().for_each(|&m| made[m as usize] += t.has(m) as usize);
        if t.guard {
            println!("{} (realm {}) on its guard, walls {:.0} %, stone {:.0}", s.villages[v].name, s.villages[v].realm, t.wall.as_ref().map_or(0.0, |w| w.share()) * 100.0, t.stone);
        }
    }
    println!("mines {}, iron {iron:.0}, in stock {made:?} (ploughs, bows, swords), carried {}", s.craft.towns.iter().filter(|t| t.mine.is_some()).count(), s.hosts.iter().map(|h| format!("{}:{}/{}", h.realm, sim::Make::ALL.iter().map(|&m| s.armed(h, m)).sum::<usize>(), h.size())).collect::<Vec<_>>().join(" "));
    println!("turned away {}, sieges {}, gates broken {}", s.events.iter().filter(|e| e.text.contains("turned away")).count(), s.events.iter().filter(|e| e.text.contains("beating on")).count(), s.events.iter().filter(|e| e.text.contains("given way")).count());
    println!("stand-offs {}, backed down {}, attacks {}, driven off {}, laid down {}", told("drawn up their hosts"), told("backed down"), told("lost patience"), told("drove off"), told("laid down the banner"));
    println!("{}", fates.iter().map(|(k, n)| format!("{n} x {k}")).collect::<Vec<_>>().join("  "));
    for e in s.events.iter().filter(|e| e.what == sim::What::Wild).rev().take(24) {
        println!("  {}: {}", s.date(e.day), e.text);
    }
    for e in s.events.iter().filter(|e| e.realm < 5).rev().take(8) {
        println!("  {}: {}", s.date(e.day), e.text);
    }
}

/// Plays the player's side in simulations, about as well as a sensible person would: gather a good
/// host at home, arm it, and take the nearest village it can, by pressure when strong enough.
/// Two dozen lands on one sheet, to see what the seeds give.
fn atlas(file: &str, first: u32) {
    use rayon::prelude::*;
    const T: usize = 256;
    let lands: Vec<(Vec<u8>, String)> = (0..24u32).into_par_iter().map(|k| {
        let s = sim::Sim::new(first + k, sim::Rivals::Contested);
        let w = &s.world;
        let mut px = vec![0u8; T * T * 3];
        for i in 0..T * T {
            let p = glam::vec2((i % T) as f32 + 0.5, (i / T) as f32 + 0.5) * (world::SIZE / T as f32);
            let h = w.h(p);
            let c = if s.villages.iter().any(|v| (v.c - p).length() < 11.0) { [230, 60, 50] }
                else if h < 0.0 { [40, 86, 116] }
                else if w.river_at(p) > -900.0 { [90, 150, 190] }
                else if w.wear_at(p) > 0.3 { [214, 190, 130] }
                else { let k = (h / 40.0).clamp(0.0, 1.0); [(92.0 + 120.0 * k) as u8, (130.0 + 70.0 * k) as u8, (66.0 + 130.0 * k) as u8] };
            px[i * 3..i * 3 + 3].copy_from_slice(&c);
        }
        let cut = s.villages.iter().filter(|v| !w.connected(s.villages[0].c, v.c)).count();
        (px, format!("land {}: {:?}, {} villages ({cut} cut off), {} people, {} bridges", first + k, isle::Shape::of(first + k), s.villages.len(), s.live.len(), w.bridges.len()))
    }).collect();
    let (across, down) = (6, 4);
    let mut all = vec![0u8; across * down * T * T * 3];
    for (k, (px, text)) in lands.iter().enumerate() {
        println!("{text}");
        for y in 0..T {
            let to = (((k / across) * T + y) * across * T + (k % across) * T) * 3;
            all[to..to + T * 3].copy_from_slice(&px[y * T * 3..(y + 1) * T * 3]);
        }
    }
    image::save_buffer(file, &all, (across * T) as u32, (down * T) as u32, image::ColorType::Rgb8).expect("write png");
}

fn stand_in(s: &mut sim::Sim) {
    use sim::*;
    let ours: Vec<usize> = (0..s.villages.len()).filter(|&v| s.villages[v].realm == PLAYER).collect();
    for &v in &ours {
        if s.craft.towns[v].order.is_none() && s.craft.towns[v].weapons() < 8 {
            s.craft.towns[v].order = Some(if s.craft.towns[v].iron > 4.0 { Make::Swords } else { Make::Bows });
        }
    }
    if s.captains(PLAYER) < s.captain_limit(PLAYER) {
        if let Some(&v) = ours.iter().filter(|&&v| s.loyal(v)).max_by_key(|&&v| s.villages[v].folk.len()) {
            if let Some(h) = s.raise_captain(v, PLAYER) {
                s.muster(h, v, 5);
            }
        }
    }
    let hosts: Vec<u32> = s.hosts.iter().filter(|h| h.realm == PLAYER && h.militia.is_none() && !h.fighting && h.path.is_empty() && h.order == Order::Hold).map(|h| h.id).collect();
    let mut aimed: Vec<usize> = s.hosts.iter().filter(|h| h.realm == PLAYER).filter_map(|h| match h.order { Order::Village(v, Deed::WinOver) => Some(v as usize), _ => None }).collect();
    for id in hosts {
        let h = s.host(id).unwrap();
        let (pos, size, food, might) = (h.pos, h.size(), h.food, s.might(h));
        let near = |l: Vec<usize>| l.into_iter().filter(|&v| s.world.connected(pos, s.villages[v].c)).min_by(|&a, &b| (s.villages[a].c - pos).length().total_cmp(&(s.villages[b].c - pos).length()));
        let home = near(ours.iter().copied().filter(|&v| size >= 15 || s.villages[v].hearts[1] > 60.0).collect());
        let goal = near((0..s.villages.len()).filter(|v| !ours.contains(v) && !aimed.contains(v)).collect());
        // Sit with the sullen until they come round.
        let restless = near(ours.iter().copied().filter(|&v| s.villages[v].hearts[1] < loyal::SULLEN && s.holdings(PLAYER) > 1 && !s.hosts.iter().any(|h| h.id != id && h.realm == PLAYER && (h.pos - s.villages[v].c).length() < 24.0)).collect());
        if let Some(v) = restless {
            if (pos - s.villages[v].c).length() > 24.0 {
                s.order(id, Order::Village(v as u16, Deed::Visit));
            }
            continue;
        }
        let (order, posture) = match (home, goal) {
            (Some(v), _) if size < 15 => (Order::Village(v as u16, Deed::Muster), Posture::Firm),
            (Some(v), _) if food < size as f32 * 2.0 => (Order::Village(v as u16, Deed::Provision), Posture::Firm),
            (_, Some(v)) => {
                aimed.push(v);
                (Order::Village(v as u16, Deed::WinOver), if might > s.guard_might(v) { Posture::Firm } else { Posture::Gentle })
            }
            _ => continue,
        };
        s.host_mut(id).unwrap().posture = posture;
        s.order(id, order);
    }
}
