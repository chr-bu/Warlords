//! The interface, drawn over the land with egui.
use crate::game::*;
use crate::sim::*;
use egui::{Align, Align2, Color32, CornerRadius, FontId, Frame, Margin, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};
use glam::Vec2 as V2;

const INK: Color32 = Color32::from_rgb(238, 226, 200);
const DIM: Color32 = Color32::from_rgb(178, 162, 134);
const GOLD: Color32 = Color32::from_rgb(230, 188, 104);
const PANEL: Color32 = Color32::from_rgba_premultiplied(26, 21, 17, 224);
const EDGE: Color32 = Color32::from_rgb(98, 78, 50);

pub fn setup(ctx: &egui::Context) {
    let mut f = egui::FontDefinitions::default();
    f.font_data.insert("a".into(), std::sync::Arc::new(egui::FontData::from_static(include_bytes!("../assets/fonts/Alegreya.ttf"))));
    f.families.get_mut(&egui::FontFamily::Proportional).unwrap().insert(0, "a".into());
    ctx.set_fonts(f);
    ctx.set_theme(egui::Theme::Dark);
    ctx.style_mut_of(egui::Theme::Dark, |s| {
        use egui::TextStyle::*;
        s.text_styles = [(Small, 15.0), (Body, 18.0), (Button, 18.0), (Heading, 26.0), (Monospace, 15.0)].into_iter().map(|(t, z)| (t, FontId::proportional(z))).collect();
        s.spacing.item_spacing = vec2(8.0, 5.0);
        s.spacing.button_padding = vec2(11.0, 4.0);
        s.interaction.selectable_labels = false;
        let v = &mut s.visuals;
        v.override_text_color = Some(INK);
        v.panel_fill = PANEL;
        v.window_fill = PANEL;
        v.window_stroke = Stroke::new(1.0_f32, EDGE);
        v.extreme_bg_color = Color32::from_rgb(16, 13, 10);
        v.hyperlink_color = GOLD;
        v.selection.bg_fill = Color32::from_rgb(112, 82, 40);
        v.selection.stroke = Stroke::new(1.0_f32, GOLD);
        for (w, c) in [(&mut v.widgets.inactive, (58, 46, 33)), (&mut v.widgets.hovered, (86, 67, 43)), (&mut v.widgets.active, (112, 84, 48)), (&mut v.widgets.open, (86, 67, 43))] {
            w.weak_bg_fill = Color32::from_rgb(c.0, c.1, c.2);
            w.bg_fill = w.weak_bg_fill;
            w.corner_radius = CornerRadius::same(4);
            w.bg_stroke = Stroke::new(1.0_f32, EDGE);
        }
    });
}

fn frame() -> Frame {
    Frame::new().fill(PANEL).stroke(Stroke::new(1.0_f32, EDGE)).corner_radius(CornerRadius::same(6)).inner_margin(Margin::symmetric(16, 12))
}
fn realm_col(r: u8) -> Color32 {
    let c = REALM_RGB[r as usize];
    Color32::from_rgb(c[0], c[1], c[2])
}
fn link(ui: &mut egui::Ui, s: impl Into<String>) -> bool {
    let r = ui.add(egui::Label::new(RichText::new(s.into()).color(GOLD)).sense(Sense::click()));
    r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}
fn bar(ui: &mut egui::Ui, name: &str, v: f32, c: Color32) {
    ui.horizontal(|ui| {
        let (l, _) = ui.allocate_exact_size(vec2(64.0, 18.0), Sense::hover());
        let font = egui::TextStyle::Small.resolve(ui.style());
        ui.painter().text(l.left_center(), Align2::LEFT_CENTER, name, font, DIM);
        let (r, _) = ui.allocate_exact_size(vec2(200.0, 8.0), Sense::hover());
        ui.painter().rect_filled(r, 3.0, Color32::from_rgb(52, 42, 32));
        ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(200.0 * (v / 100.0).clamp(0.0, 1.0), 8.0)), 3.0, c);
    });
}

/// The part of the screen that holds the interface: 3:2 in the middle, so that nothing sits far out on a wide screen.
/// Laptop screens a touch wider than that are used in full.
fn middle(ctx: &egui::Context) -> Rect {
    let r = ctx.content_rect();
    let w = if r.width() <= r.height() * 1.62 { r.width() } else { r.height() * 1.5 };
    Rect::from_center_size(r.center(), vec2(w, r.height()))
}
/// How far in from the screen's sides, and how far down, the side panels start.
fn sides(ctx: &egui::Context) -> Vec2 {
    let m = middle(ctx);
    // On small screens or with large text they go below the bar at the top instead of beside it.
    let down = if m.width() < 1660.0 { 122.0 } else { 12.0 };
    vec2(m.left() - ctx.content_rect().left() + 12.0, down)
}

pub fn draw(ctx: &egui::Context, g: &mut Game) {
    match g.mode {
        Mode::Title => return title(ctx, g),
        Mode::Menu => menu(ctx, g),
        Mode::Play => {}
    }
    labels(ctx, g);
    top(ctx, g);
    card(ctx, g);
    captains(ctx, g);
    minimap(ctx, g);
    // With very large text there is room for only one of the two side panels.
    if g.news && (g.sel == Sel::None || middle(ctx).width() > 900.0) {
        chronicle(ctx, g);
    }
    ask(ctx, g);
    if g.help {
        help(ctx, g);
    }
    if g.voyage.is_some() {
        voyage(ctx, g);
    }
    if let Some((t, left)) = &g.toast {
        egui::Area::new("toast".into()).anchor(Align2::CENTER_TOP, vec2(0.0, 118.0)).interactable(false).show(ctx, |ui| {
            ui.set_opacity(left.min(1.0));
            frame().show(ui, |ui| ui.label(t));
        });
    }
}

/// "Gorm Fairbank, 41, renowned fighter, with 3 of the family"
fn mate(s: &Sim, c: Pid) -> String {
    let home = s.household(c).len();
    let kin = match home { 0 => String::new(), n => format!(", and {n} of the family") };
    format!("{}, {}, {}{kin}", s.p(c).full(), s.p(c).age(s.day) as u32, s.repute(c))
}

fn voyage(ctx: &egui::Context, g: &mut Game) {
    let Some(mut v) = g.voyage else { return };
    let (go, stay) = g.sim.retinue();
    let peace = g.sim.saga.peace || g.sim.rivals == Rivals::None;
    let (mut sail, mut rest) = (false, false);
    egui::Area::new("voyage".into()).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).order(egui::Order::Foreground).show(ctx, |ui| {
        frame().fill(PANEL.to_opaque()).inner_margin(Margin::symmetric(40, 26)).show(ui, |ui| {
            ui.set_width(520.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("The balance has tipped").size(38.0).color(GOLD));
                ui.label("Most of this land looks to you. Beyond the horizon lies another.");
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Next land:").color(DIM));
                ui.label(crate::isle::Shape::of(v.seed).title());
                if ui.button("Another course").clicked() {
                    v.tack += 1;
                    v.seed = g.sim.course(v.tack);
                }
            });
            ui.horizontal(|ui| {
                for (r, n, t) in RIVALS {
                    ui.radio_value(&mut v.rivals, r, n).on_hover_text(t);
                }
            });
            ui.add_space(8.0);
            ui.label(RichText::new("Who goes ashore first?").color(DIM));
            for &c in &go {
                ui.radio_value(&mut v.lead, Some(c), mate(&g.sim, c));
            }
            if !stay.is_empty() {
                ui.add_space(4.0);
                ui.label(RichText::new("Staying here to grow old in peace").color(DIM));
                for &c in &stay {
                    ui.label(format!("{}, {}, {}", g.sim.p(c).full(), g.sim.p(c).age(g.sim.day) as u32, g.sim.repute(c)));
                }
            }
            ui.add_space(12.0);
            ui.vertical_centered(|ui| {
                sail = ui.add_sized([340.0, 40.0], egui::Button::new(RichText::new("Sail on").size(22.0))).clicked();
                rest = ui.add_sized([340.0, 34.0], egui::Button::new(if peace { "Stay a while" } else { "Stay a while, and make peace" })).on_hover_text("You can sail later from the menu.").clicked();
            });
        });
    });
    g.voyage = Some(v);
    if rest {
        g.stay();
    }
    if sail {
        // The land as it was left is kept beside the save.
        g.save(true);
        Game::keep_old_save();
        g.sail();
        g.save(false);
    }
}

fn retinue(ui: &mut egui::Ui, g: &mut Game, next: &mut Option<Sel>) {
    let s = &g.sim;
    ui.label(RichText::new("Your retinue").heading().color(GOLD));
    let n = s.saga.isles.len();
    ui.label(RichText::new(match n { 0 => "On your first island.".into(), n => format!("On your {} island.", nth(n + 1)) }).small().color(DIM));
    egui::ScrollArea::vertical().max_height(520.0).show(ui, |ui| {
        ui.set_width(380.0);
        let head = |ui: &mut egui::Ui, t: &str| {
            ui.add_space(6.0);
            ui.label(RichText::new(t).color(DIM));
        };
        let mut one = |ui: &mut egui::Ui, c: Pid| {
            if link(ui, s.p(c).full()) {
                *next = Some(Sel::Person(c));
            }
            ui.label(RichText::new(format!("{}, {}", s.p(c).age(s.day) as u32, s.repute(c))).small());
        };
        head(ui, "In command");
        for h in s.hosts.iter().filter(|h| h.realm == PLAYER && h.militia.is_none()) {
            one(ui, h.captain);
        }
        if !s.saga.waiting.is_empty() {
            head(ui, "Waiting for your call");
            for &c in &s.saga.waiting {
                one(ui, c);
            }
            ui.label(RichText::new("Call them from a village that is loyal to you.").small().color(DIM));
        }
        if !s.watch.spies.is_empty() {
            head(ui, "Spies");
            for x in &s.watch.spies {
                if link(ui, s.p(x.id).full()) {
                    *next = Some(Sel::Person(x.id));
                }
                ui.label(RichText::new(s.doing(x.id)).small());
            }
        }
        if !s.saga.roll.is_empty() {
            head(ui, "Roll of honour");
            for l in s.saga.roll.iter().rev() {
                ui.label(RichText::new(&l.name).color(INK));
                let how = match l.end { End::Fell => "Fell in battle at", End::Died => "Died at", End::Settled => "Settled at" };
                let place = if l.isle as usize == n { String::new() } else { format!(" on the {} island", nth(l.isle as usize + 1)) };
                let mut what = l.what.clone();
                what[..1].make_ascii_uppercase();
                ui.label(RichText::new(format!("{what}. {how} {}{place}, aged {}.", l.place, l.age)).small().color(DIM));
            }
        }
        if n > 0 {
            head(ui, "Lands you have left");
            for i in &s.saga.isles {
                ui.label(RichText::new(format!("The land of {}, after {:.1} years", i.home, i.years)).small());
            }
        }
    });
}
fn nth(n: usize) -> String {
    ["first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth", "tenth"].get(n - 1).map_or(format!("{n}th"), |s| s.to_string())
}

fn pt(ctx: &egui::Context, p: V2) -> Pos2 {
    let k = ctx.pixels_per_point();
    pos2(p.x / k, p.y / k)
}

fn labels(ctx: &egui::Context, g: &mut Game) {
    let mut names = vec![];
    let over = ctx.pointer_hover_pos().filter(|_| g.mode == Mode::Play && !ctx.is_pointer_over_area());
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, "labels".into()));
    let ring = |c: V2, r: f32, col: Color32, w: f32| {
        let pts: Vec<Pos2> = (0..=40).filter_map(|k| {
            let q = c + V2::from_angle(k as f32 * 0.15708) * r;
            g.project(g.on_ground(q) + glam::Vec3::Y * 0.08).map(|q| pt(ctx, q))
        }).collect();
        if pts.len() == 41 {
            p.add(egui::Shape::line(pts, Stroke::new(w, col)));
        }
    };
    if let Some(h) = g.active.and_then(|a| g.sim.host(a)) {
        ring(h.pos, 3.2, realm_col(PLAYER).gamma_multiply(0.75), 2.0);
        for k in h.path.iter().step_by(3) {
            if let Some(q) = g.project(g.on_ground(*k) + glam::Vec3::Y * 0.2) {
                p.circle_filled(pt(ctx, q), 2.5, GOLD.gamma_multiply(0.7));
            }
        }
    }
    match g.sel {
        Sel::Person(i) if !g.sim.p(i).inside => ring(g.sim.p(i).pos, 0.8, GOLD, 2.0),
        Sel::Person(i) if g.sim.p(i).dead.is_none() => ring(g.sim.buildings[g.sim.p(i).home as usize].p, 4.0, GOLD, 2.0),
        Sel::House(b) => {
            let b = &g.sim.buildings[b as usize];
            ring(b.p, b.kind.half().length() + 0.5, GOLD, 2.0)
        }
        _ => {}
    }
    if let Some((c, t)) = g.ping {
        ring(c, 0.6 + (1.2 - t) * 2.5, GOLD.gamma_multiply(t / 1.2), 2.5);
    }
    // Names that would slide in under a panel are left out.
    let panels: Vec<Rect> = ctx.memory(|m| {
        let ids = ["top", "card", "news", "mini", "captains"].map(egui::Id::new);
        ids.into_iter().filter(|&i| m.areas().is_visible(&egui::LayerId::new(egui::Order::Middle, i))).filter_map(|i| m.area_rect(i)).collect()
    });
    let tag = |at: Pos2, s: &str, size: f32, r: u8, a: f32, link: bool| {
        let ga = p.layout_no_wrap(s.into(), FontId::proportional(size), INK.gamma_multiply(a));
        let rect = Rect::from_center_size(at, ga.size() + vec2(24.0, 5.0));
        if panels.iter().any(|p| p.intersects(rect)) {
            return None;
        }
        let edge = if link && over.is_some_and(|o| rect.contains(o)) {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            GOLD
        } else {
            EDGE
        };
        p.rect(rect, 4.0, PANEL.gamma_multiply(a * 0.85), Stroke::new(1.0_f32, edge.gamma_multiply(a)), StrokeKind::Inside);
        p.rect_filled(Rect::from_min_size(rect.min, vec2(6.0, rect.height())), 3.0, realm_col(r).gamma_multiply(a));
        p.galley(rect.min + vec2(15.0, 2.5), ga, INK);
        Some(rect)
    };
    if g.cam.dist > 45.0 {
        let a = ((g.cam.dist - 45.0) / 30.0).clamp(0.0, 1.0);
        for (i, v) in g.sim.villages.iter().enumerate() {
            if let Some(q) = g.project(g.on_ground(v.c) + glam::Vec3::Y * 14.0) {
                if let Some(r) = tag(pt(ctx, q), &v.name, 19.0, v.realm, a, a > 0.3).filter(|_| a > 0.3) {
                    let k = ctx.pixels_per_point();
                    names.push((V2::new(r.min.x, r.min.y) * k, V2::new(r.max.x, r.max.y) * k, i));
                }
            }
        }
    }
    let unseen = g.sim.unseen();
    for h in &g.sim.hosts {
        if h.militia.is_some() || unseen.contains(&h.id) || (h.realm != PLAYER && g.cam.dist > 380.0) {
            continue;
        }
        if let Some(q) = g.project(g.on_ground(g.sim.p(h.captain).pos) + glam::Vec3::Y * 4.4) {
            tag(pt(ctx, q), &format!("{} · {}", g.sim.p(h.captain).name, h.size()), 16.0, h.realm, 1.0, false);
        }
    }
    for s in &g.sim.watch.spies {
        if let Some(q) = g.project(g.on_ground(g.sim.p(s.id).pos) + glam::Vec3::Y * 3.2) {
            tag(pt(ctx, q), &format!("{}, your spy", g.sim.p(s.id).name), 14.0, PLAYER, 0.9, false);
        }
    }
    g.names = names;
}

fn top(ctx: &egui::Context, g: &mut Game) {
    egui::Area::new("top".into()).anchor(Align2::CENTER_TOP, vec2(0.0, 12.0)).show(ctx, |ui| {
        frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(170.0);
                    let h = g.sim.hour();
                    let part = match h as u32 { 0..=4 => "night", 5..=7 => "early morning", 8..=11 => "morning", 12..=16 => "afternoon", 17..=20 => "evening", _ => "night" };
                    ui.label(RichText::new(g.sim.date(g.sim.day)).size(23.0));
                    let sky = match g.sim.sky { Sky::Clear => "clear", Sky::Cloudy => "cloudy", Sky::Rain => "rain", Sky::Mist => "mist", Sky::Snow => "snow" };
                    let mut c = part.to_string();
                    c[..1].make_ascii_uppercase();
                    ui.label(RichText::new(format!("{c}, {sky}")).small().color(DIM));
                });
                balance(ui, g);
                ui.vertical(|ui| {
                    ui.set_width(270.0);
                    ui.horizontal(|ui| {
                        if ui.selectable_label(g.paused, "Pause").clicked() {
                            g.paused = !g.paused;
                        }
                        for (s, n) in [(1.0, "1×"), (3.0, "3×"), (8.0, "8×")] {
                            if ui.selectable_label(!g.paused && g.speed == s, n).clicked() {
                                g.speed = s;
                                g.paused = false;
                            }
                        }
                        if ui.button("Retinue").on_hover_text("Your captains, and those who are gone (R)").clicked() {
                            g.sel = if g.sel == Sel::Retinue { Sel::None } else { Sel::Retinue };
                        }
                    });
                    ui.horizontal(|ui| {
                        if ui.button("Meet someone").on_hover_text("Follow a villager for a while (N)").clicked() {
                            g.meet_someone();
                        }
                        if ui.button("Wildlife").on_hover_text("How the animals are getting on (V)").clicked() {
                            g.sel = if g.sel == Sel::Wildlife { Sel::None } else { Sel::Wildlife };
                        }
                        if ui.button("Menu").clicked() {
                            g.mode = Mode::Menu;
                        }
                    });
                });
            });
        });
    });
}

/// The scales: your villages against what is needed for peace.
fn balance(ui: &mut egui::Ui, g: &Game) {
    let n = g.sim.villages.len();
    let need = (n * 2).div_ceil(3);
    let mine = g.sim.holdings(PLAYER);
    let (r, resp) = ui.allocate_exact_size(vec2(212.0, 66.0), Sense::hover());
    let p = ui.painter();
    let c = pos2(r.center().x, r.top() + 13.0);
    let t = (0.24 - 0.48 * mine as f32 / need as f32).max(-0.24);
    let arm = vec2(t.cos(), t.sin()) * 82.0;
    let wood = Stroke::new(3.0_f32, GOLD);
    p.line_segment([c, pos2(c.x, r.bottom() - 4.0)], Stroke::new(4.0_f32, Color32::from_rgb(150, 116, 66)));
    p.line_segment([pos2(c.x - 18.0, r.bottom() - 3.0), pos2(c.x + 18.0, r.bottom() - 3.0)], wood);
    p.line_segment([c - arm, c + arm], wood);
    p.circle_filled(c, 5.0, GOLD);
    for (s, col, k) in [(-1.0, realm_col(PLAYER), mine), (1.0, Color32::from_rgb(150, 140, 124), n - mine)] {
        let e = c + arm * s;
        let pan = e + vec2(0.0, 24.0);
        for x in [-15.0, 15.0] {
            p.line_segment([e, pan + vec2(x, 0.0)], Stroke::new(1.0_f32, DIM));
        }
        p.rect_filled(Rect::from_center_size(pan + vec2(0.0, 2.0), vec2(38.0, 4.0)), 2.0, GOLD);
        p.text(pan + vec2(0.0, -10.0), Align2::CENTER_CENTER, k.to_string(), FontId::proportional(19.0), col.lerp_to_gamma(Color32::WHITE, 0.35));
    }
    resp.on_hover_text(format!("{mine} of {n} villages look to you. At {need} you can sail on, or make peace."));
}

fn card(ctx: &egui::Context, g: &mut Game) {
    if g.sel == Sel::None {
        return;
    }
    let mut next = None;
    let mut close = false;
    egui::Area::new("card".into()).anchor(Align2::LEFT_TOP, sides(ctx)).show(ctx, |ui| {
        frame().show(ui, |ui| {
            ui.set_width(390.0);
            match g.sel {
                Sel::Person(p) => person(ui, g, p, &mut next),
                Sel::Village(v) => village(ui, g, v, &mut next),
                Sel::House(b) => house(ui, g, b, &mut next),
                Sel::Host(h) => host(ui, g, h, &mut next),
                Sel::Animal(a) => animal(ui, g, a, &mut next),
                Sel::Shoal(k) => shoal(ui, g, k),
                Sel::Wildlife => wildlife(ui, g, &mut next),
                Sel::Retinue => retinue(ui, g, &mut next),
                Sel::Trade => trade(ui, g, &mut next),
                Sel::None => {}
            }
            ui.add_space(4.0);
            if ui.button("Close").clicked() {
                close = true;
            }
        });
    });
    if close {
        g.sel = Sel::None;
        g.follow = false;
    }
    if let Some(n) = next {
        let was = g.follow;
        g.sel = n;
        match n {
            Sel::Person(p) if g.sim.out_of_sight(p) => g.follow = false,
            Sel::Person(p) => {
                g.goal.at = g.sim.p(p).pos;
                g.follow = was && g.sim.p(p).dead.is_none();
            }
            Sel::Village(v) => g.look_at(g.sim.villages[v].c, 110.0),
            Sel::Animal(a) => {
                if let Some(a) = g.sim.wild.get(a) {
                    g.goal.at = a.pos;
                    g.goal.dist = g.goal.dist.min(if a.sp == Sp::Whale { 60.0 } else { 24.0 });
                    g.follow = true;
                }
            }
            Sel::Shoal(k) => g.look_at(g.sim.wild.shoals[k].pos, 28.0),
            _ => {}
        }
    }
}

/// What one of our spies has to tell, and where they could go from here.
fn spy_orders(ui: &mut egui::Ui, s: &Sim, id: Pid, next: &mut Option<Sel>) -> Option<Post> {
    let spy = s.spy(id)?;
    let mut post = None;
    ui.add_space(4.0);
    ui.label(RichText::new("Your spy").color(GOLD));
    bar(ui, "Cunning", spy.craft * 100.0, Color32::from_rgb(120, 130, 170));
    let l = s.within_reach(id);
    if spy.there && l.is_empty() {
        ui.label("No hosts about.");
    }
    for h in l.into_iter().filter_map(|h| s.host(h)).filter(|_| spy.there) {
        let n = &s.p(h.captain).name;
        ui.horizontal(|ui| {
            if link(ui, format!("{n}'s host")) {
                *next = Some(Sel::Person(h.captain));
            }
            ui.label(RichText::new(REALM_NAMES[h.realm as usize]).small().color(realm_col(h.realm).lerp_to_gamma(Color32::WHITE, 0.3)));
        });
        ui.label(format!("{}, {:.0} food", arms(s, h), h.food));
        if spy.post == Post::Host(h.id) {
            ui.label(h.describe(s));
        } else if ui.button(format!("Join {n}'s host")).on_hover_text("You will see it wherever it goes, and hear where it is going. The risk of being found out is greater.").clicked() {
            post = Some(Post::Host(h.id));
        }
    }
    if spy.post != Post::Home && ui.button("Call home").clicked() {
        post = Some(Post::Home);
    }
    ui.separator();
    post
}

fn person(ui: &mut egui::Ui, g: &mut Game, id: Pid, next: &mut Option<Sel>) {
    let s = &g.sim;
    let p = s.p(id);
    let v = p.village as usize;
    ui.label(RichText::new(p.full()).heading().color(GOLD));
    let role = if p.captain { "captain" } else if p.host.is_some() { "follower" } else { p.job.title() };
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.label(format!("{}, {role} of", p.age(s.day) as u32));
        if link(ui, &s.villages[v].name) {
            *next = Some(Sel::Village(v));
        }
    });
    let mut t = p.traits[0].word().to_string();
    t[..1].make_ascii_uppercase();
    ui.label(RichText::new(format!("{t} and {}", p.traits[1].word())).color(DIM));
    ui.add_space(4.0);
    ui.label(s.doing(id));
    if let Some(m) = s.gear(id).filter(|_| p.dead.is_none() && !s.out_of_sight(id)) {
        ui.label(format!("Carries a {}.", m.spec().one));
    }
    let post = spy_orders(ui, s, id, next);
    if p.dead.is_none() {
        ui.label(RichText::new(format!("“{}”", s.thought(id))).italics().color(Color32::from_rgb(214, 204, 178)));
        ui.add_space(4.0);
        bar(ui, "Mood", p.mood, Color32::from_rgb(206, 164, 78));
        bar(ui, "Health", p.health, Color32::from_rgb(164, 88, 70));
        bar(ui, "Skill", p.skill * 100.0, Color32::from_rgb(106, 142, 104));
    }
    ui.add_space(4.0);
    let mut pet = None;
    let mut kin = |ui: &mut egui::Ui, title: &str, l: Vec<Pid>| {
        if l.is_empty() {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 7.0;
            ui.label(RichText::new(title).color(DIM));
            for q in l {
                let o = s.p(q);
                let n = if o.dead.is_some() { format!("{} †", o.name) } else { o.name.clone() };
                if link(ui, n) {
                    *next = Some(Sel::Person(q));
                }
            }
        });
    };
    for a in s.wild.animals.iter().filter(|a| a.owner == Some(id)) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Looked up to by").color(DIM));
            let t = s.animal_title(a);
            if link(ui, t.replacen("A ", "a ", 1)) {
                pet = Some(a.id);
            }
        });
    }
    kin(ui, "Married to", p.spouse.into_iter().collect());
    let mut ps: Vec<Pid> = p.parents.into_iter().flatten().collect();
    ps.dedup();
    kin(ui, "Child of", ps);
    kin(ui, "Children", p.children.clone());
    let mut b: Vec<_> = p.bonds.iter().filter(|b| b.1 > 18.0 && Some(b.0) != p.spouse && s.p(b.0).dead.is_none()).collect();
    b.sort_by(|a, b| b.1.total_cmp(&a.1));
    kin(ui, "Friends", b.iter().take(5).map(|b| b.0).collect());
    if let Some(a) = pet {
        *next = Some(Sel::Animal(a));
    }
    if !p.log.is_empty() {
        ui.add_space(4.0);
        ui.separator();
        egui::ScrollArea::vertical().max_height(230.0).show(ui, |ui| {
            for (d, l) in p.log.iter().rev() {
                ui.label(RichText::new(s.date(*d)).small().color(DIM));
                ui.label(l);
            }
        });
    }
    let alive = p.dead.is_none();
    let foe = p.host.and_then(|h| s.host(h)).filter(|h| h.realm != PLAYER).map(|h| (h.id, s.p(h.captain).name.clone(), arms(s, h)));
    if alive {
        ui.checkbox(&mut g.follow, "Follow with the camera");
    }
    if let (Some((f, n, k)), Some(a)) = (foe, g.active) {
        if let Some((mine, ours)) = g.sim.host(a).map(|h| (g.sim.p(h.captain).name.clone(), arms(&g.sim, h))) {
            let t = RichText::new(format!("Send {mine} to attack {n}'s host")).color(Color32::from_rgb(232, 122, 92));
            if ui.button(t).on_hover_text(format!("Yours: {ours}. Theirs: {k}. Some may be hurt or killed.")).clicked() {
                g.give(a, Order::Attack(f));
            }
        }
    }
    if let Some(p) = post {
        g.sim.post_spy(id, p);
    }
}

fn village(ui: &mut egui::Ui, g: &mut Game, v: usize, next: &mut Option<Sel>) {
    let s = &g.sim;
    let vil = &s.villages[v];
    ui.label(RichText::new(&vil.name).heading().color(GOLD));
    ui.label(RichText::new(REALM_NAMES[vil.realm as usize]).color(realm_col(vil.realm).lerp_to_gamma(Color32::WHITE, 0.3)));
    let n = vil.folk.len();
    let kids = vil.folk.iter().filter(|&&p| s.p(p).age(s.day) < 14.0).count();
    let away = vil.folk.iter().filter(|&&p| s.p(p).host.is_some()).count();
    ui.label(format!("{n} people, {kids} of them children"));
    if away > 0 {
        ui.label(format!("{away} away with a captain"));
    }
    if let Some((d, k)) = vil.feast.filter(|f| f.0 >= s.day as u32) {
        let when = if d == s.day as u32 { "today" } else { "tomorrow" };
        let what = match k {
            FeastKind::SpringFair => "The Spring Fair is".into(),
            FeastKind::Midsummer => "Midsummer is".into(),
            FeastKind::HarvestHome => "Harvest Home is".into(),
            FeastKind::Yule => "Yule is".into(),
            FeastKind::Wedding(a, b) => format!("The wedding of {} and {} is", s.p(a).name, s.p(b).name),
        };
        ui.label(RichText::new(format!("{what} {when}.")).color(GOLD));
    }
    ui.add_space(4.0);
    let days = vil.food / (n as f32 * 0.9 + 0.1);
    ui.label(format!("Food {:.0} (lasts {days:.0} days)   Timber {:.0}   Wares {:.0}", vil.food, vil.wood, vil.wares));
    let t = s.town(v);
    let made: Vec<String> = Make::ALL.iter().filter(|&&m| t.has(m) > 0).map(|&m| count(t.has(m) as usize, m)).collect();
    if t.iron >= 1.0 || t.mine.is_some() || !made.is_empty() {
        let mine = if t.mine.is_some() { " (from its own mine)" } else { "" };
        ui.label(format!("Iron {:.0}{mine}{}{}", t.iron, if made.is_empty() { "" } else { "   At the smithy: " }, made.join(", ")));
    }
    let m = &s.market.stalls[v];
    let foreign: Vec<&str> = Good::ALL.into_iter().filter(|&k| k.special() && k != m.craft && s.store(v, k) >= 1.0).map(|k| k.spec().name).collect();
    ui.label(format!("Known for its {}. Silver {:.0}.", m.craft.spec().name, m.silver));
    if !foreign.is_empty() {
        ui.label(format!("From elsewhere: {}.", market::listing(&foreign)));
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 7.0;
        ui.label(RichText::new("Trades most with").color(DIM));
        for (o, _) in s.partners(v).into_iter().take(3) {
            if link(ui, &s.villages[o].name) {
                *next = Some(Sel::Village(o));
            }
        }
        if m.partners.is_empty() {
            ui.label("nobody yet");
        }
        if link(ui, "(all trade)") {
            *next = Some(Sel::Trade);
        }
    });
    if let Some(w) = &t.wall {
        ui.label(match (w.whole(), w.gate < 1.0) {
            (false, _) => format!("Walls {:.0} % built", w.share() * 100.0),
            (_, true) => format!("Walled, with its gates {:.0} % whole", w.gate * 100.0),
            _ => "Walled all round".into(),
        });
    }
    let mut stop = false;
    let mut guard = None;
    if vil.realm == PLAYER {
        if let Some(m) = t.order {
            ui.horizontal(|ui| {
                let wants = s.forge_wants(v).map_or(String::new(), |w| format!(", when there is {w}"));
                ui.label(format!("The smith makes {}{wants}.", m.spec().many));
                stop = ui.small_button("Stop").on_hover_text("Back to tools and household wares.").clicked();
            });
        }
        let (text, tip) = if t.guard {
            ("Stand down", "The gates open to everybody and the watch goes home. Walls stay where they are.")
        } else if t.wall.is_some() {
            ("Put the village on its guard", "The gates shut against hosts that come to force or fight, and a watch is set.")
        } else {
            ("Put the village on its guard", "They break stone and raise a wall with gates round their homes, which leaves fewer hands for other work. A host that comes to take the village must break the gates first.")
        };
        if ui.button(text).on_hover_text(tip).clicked() {
            guard = Some(!t.guard);
        }
    }
    ui.add_space(4.0);
    if vil.realm == PLAYER {
        let l = s.loyalty(v);
        ui.label(if l >= loyal::LOYAL {
            RichText::new("Loyal to you.").color(DIM)
        } else if l >= loyal::SULLEN {
            RichText::new("Still getting used to you. No followers yet.").color(GOLD)
        } else {
            RichText::new("Sullen. They may rise unless a captain stays.").color(Color32::from_rgb(232, 122, 92))
        });
    }
    ui.label(RichText::new("Whom they look to").color(DIM));
    for r in 0..REALMS {
        if vil.hearts[r] > 1.0 && (r > 0 || vil.realm == 0) {
            bar(ui, ["Themselves", "You", "Red", "Amber", "Violet"][r], vil.hearts[r], realm_col(r as u8));
        }
    }
    ui.add_space(4.0);
    ui.separator();
    let folk = vil.folk.clone();
    egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
        ui.set_width(380.0);
        for p in folk {
            let q = s.p(p);
            ui.horizontal(|ui| {
                if link(ui, q.full()) {
                    *next = Some(Sel::Person(p));
                }
                let role = if q.host.is_some() { "away" } else { q.job.title() };
                ui.label(RichText::new(format!("{}, {role}", q.age(s.day) as u32)).small().color(DIM));
            });
        }
    });
    let ours = vil.realm == PLAYER;
    let mut send = false;
    if !ours && s.foggy() {
        let from = s.spymaster(v);
        let r = ui.add_enabled(from.is_ok(), egui::Button::new(format!("Send a spy ({:.0} wares)", crate::sim::watch::FEE)));
        send = match from {
            Ok(f) => r.on_hover_text(format!("Somebody from {} walks there dressed as a trader, and tells you of every host in the place. Now and then one is found out.", s.villages[f].name)).clicked(),
            Err(e) => {
                r.on_disabled_hover_text(e);
                false
            }
        };
        for x in s.watch.spies.iter().filter(|x| x.post == Post::Village(v as u16) && x.there) {
            ui.horizontal(|ui| {
                if link(ui, s.p(x.id).full()) {
                    *next = Some(Sel::Person(x.id));
                }
                ui.label(RichText::new("is here for you").small().color(DIM));
            });
        }
    }
    if send {
        if let Some(id) = g.sim.send_spy(v) {
            *next = Some(Sel::Person(id));
        }
    }
    if stop {
        g.sim.craft.towns[v].order = None;
    }
    if let Some(on) = guard {
        g.sim.set_guard(v, on);
    }
    let s = &g.sim;
    if ours {
        let (have, lim) = (s.captains(PLAYER), s.captain_limit(PLAYER));
        let ready = have < lim && s.loyal(v);
        let mut call = None;
        for &c in &s.saga.waiting {
            let hurt = if s.fit_to_lead(c) { "" } else { ", recovering" };
            if ui.add_enabled(ready && s.fit_to_lead(c), egui::Button::new(format!("Call on {}, {}{hurt}", s.p(c).name, s.repute(c)))).on_disabled_hover_text("Every second village that is loyal to you gives room for another captain.").clicked() {
                call = Some(c);
            }
        }
        let r = ui.add_enabled(ready, egui::Button::new("Name a new captain")).on_disabled_hover_text("Every second village that is loyal to you lets you name another captain.");
        if call.is_some() || r.clicked() {
            if let Some(h) = match call { Some(c) => g.sim.call_up(c, v), None => g.sim.raise_captain(v, PLAYER) } {
                g.sim.muster(h, v, 5);
                g.active = Some(h);
                g.sel = Sel::Host(h);
            }
        }
    }
}

/// "1 sword", "4 swords"
fn count(n: usize, m: Make) -> String {
    format!("{n} {}", if n == 1 { m.spec().one } else { m.spec().many })
}
/// "14 people, 3 bows, 5 swords"
fn arms(s: &Sim, h: &Host) -> String {
    let l = Make::ALL.iter().map(|&m| (s.armed(h, m), m)).filter(|a| a.0 > 0).map(|(n, m)| format!(", {}", count(n, m)));
    format!("{} people{}", h.size(), l.collect::<String>())
}

fn house(ui: &mut egui::Ui, g: &mut Game, b: u32, next: &mut Option<Sel>) {
    let s = &g.sim;
    let h = &s.buildings[b as usize];
    ui.label(RichText::new(h.kind.title()).heading().color(GOLD));
    if link(ui, &s.villages[h.village as usize].name) {
        *next = Some(Sel::Village(h.village as usize));
    }
    if h.built < 1.0 {
        bar(ui, "Built", h.built * 100.0, GOLD);
    }
    let vil = &s.villages[h.village as usize];
    match h.kind {
        BKind::Barn => { ui.label(format!("{:.0} food put by.", vil.food)); }
        BKind::Smithy => {
            let t = s.town(h.village as usize);
            ui.label(format!("{:.0} timber, {:.0} iron and {:.0} wares.", vil.wood, t.iron, vil.wares));
            ui.label(match t.order {
                Some(m) => match s.forge_wants(h.village as usize) {
                    Some(w) => format!("Would be making {}, but there is no {w}.", m.spec().many),
                    None => format!("Making {}.", m.spec().many),
                },
                None => "Making tools and household wares. A captain can ask for something else.".into(),
            });
            for m in Make::ALL.into_iter().filter(|&m| t.has(m) > 0) {
                ui.label(format!("{} ready.", count(t.has(m) as usize, m)));
            }
        }
        BKind::Mine => {
            ui.label(format!("{:.0} iron at the smithy.", s.town(h.village as usize).iron));
            ui.label("Traders carry iron on to villages that have none.");
        }
        BKind::Hall => { ui.label("Where the village meets and the stories are kept."); }
        BKind::Monument => {
            if let Some(&p) = h.folk.first() {
                let q = s.p(p);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.label("In memory of");
                    if link(ui, q.full()) {
                        *next = Some(Sel::Person(p));
                    }
                });
                ui.label(format!("Renowned {}. Fell in battle in {}, aged {}.", s.renown(p).unwrap_or("captain".into()), s.date(q.dead.unwrap_or(s.day)).to_lowercase(), q.age(s.day) as u32));
            }
        }
        BKind::Mill => { ui.label("Turns when there is wind and grain."); }
        BKind::Jetty => { ui.label("The boats go out from here every morning."); }
        k if k.is_home() && h.folk.is_empty() => { ui.label("Nobody lives here yet."); }
        _ => {}
    }
    for &p in h.folk.iter().filter(|_| h.kind != BKind::Monument) {
        let q = s.p(p);
        ui.horizontal(|ui| {
            if link(ui, q.full()) {
                *next = Some(Sel::Person(p));
            }
            ui.label(RichText::new(format!("{}, {}{}", q.age(s.day) as u32, q.job.title(), if q.inside { ", at home" } else { "" })).small().color(DIM));
        });
    }
}

fn animal(ui: &mut egui::Ui, g: &mut Game, id: u32, next: &mut Option<Sel>) {
    let s = &g.sim;
    let Some(a) = s.wild.get(id).copied() else { return };
    ui.label(RichText::new(s.animal_title(&a)).heading().color(GOLD));
    let age = a.age(s.day);
    let years = age as u32;
    ui.label(RichText::new(if age < 0.6 { "Born this year".into() } else if years == 0 { "Not yet a year old".into() } else { format!("{years} year{} old", if years == 1 { "" } else { "s" }) }).color(DIM));
    ui.add_space(4.0);
    ui.label(s.animal_doing(&a));
    if let Some(o) = a.owner {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Belongs with").color(DIM));
            if link(ui, s.p(o).full()) {
                *next = Some(Sel::Person(o));
            }
        });
    } else if !a.sp.tame() {
        bar(ui, "Fed", a.food, Color32::from_rgb(164, 138, 74));
        let kin: Vec<&Animal> = s.wild.animals.iter().filter(|b| b.herd == a.herd).collect();
        if kin.len() > 1 {
            let young = kin.iter().filter(|b| b.age(s.day) < 0.6).count();
            let word = match a.sp { Sp::Wolf => "pack", Sp::Deer => "herd", Sp::Boar => "sounder", Sp::Seal => "colony", Sp::Dolphin => "pod", Sp::Crow | Sp::Gull | Sp::Duck => "flock", _ => "family" };
            let sp = a.sp.spec();
            ui.label(format!("One of a {word} of {}{}.", kin.len(), if young > 0 { format!(", {young} of them {}", if young == 1 { sp.young.to_string() } else { sp.young.to_string() + "s" }) } else { String::new() }));
        }
        let n = s.wild.count(a.sp);
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("{n} on the whole island.")).color(DIM));
            if link(ui, "All wildlife") {
                *next = Some(Sel::Wildlife);
            }
        });
    }
    ui.checkbox(&mut g.follow, "Follow with the camera");
}

fn shoal(ui: &mut egui::Ui, g: &mut Game, k: usize) {
    let s = &g.sim.wild.shoals[k];
    let n = match s.river { Some(_) => ["trout", "salmon"][k % 2], None => ["herring", "mackerel", "cod"][k % 3] };
    ui.label(RichText::new(format!("A shoal of {n}")).heading().color(GOLD));
    let f = s.n / s.room;
    ui.label(if f < 0.3 { "Nearly fished out. It needs to be left alone for a while." } else if f < 0.65 { "Thinned out, but it will grow again." } else { "Thick with fish." });
    bar(ui, "Fish", f * 100.0, Color32::from_rgb(96, 148, 164));
    ui.checkbox(&mut g.follow, "Follow with the camera");
}

/// How every kind of animal is getting on, with a line for the last few years.
/// What is made where, where it is dear, and who deals with whom.
fn trade(ui: &mut egui::Ui, g: &mut Game, next: &mut Option<Sel>) {
    let s = &g.sim;
    let n = s.villages.len();
    ui.label(RichText::new("Trade").heading().color(GOLD));
    let road = s.market.carts.len();
    ui.label(RichText::new(format!("{road} trader{} on the road. Villages with the same lord rather deal with each other.", if road == 1 { "" } else { "s" })).small().color(DIM));
    ui.add_space(4.0);
    egui::ScrollArea::vertical().max_height(560.0).show(ui, |ui| {
        ui.set_width(380.0);
        egui::Grid::new("goods").num_columns(3).spacing([12.0, 5.0]).show(ui, |ui| {
            for t in ["", "Cheapest", "Dearest"] {
                ui.label(RichText::new(t).small().color(DIM));
            }
            ui.end_row();
            for k in Good::ALL {
                let by = |a: &usize, b: &usize| s.worth(*a, k).total_cmp(&s.worth(*b, k));
                let (lo, hi) = ((0..n).min_by(by).unwrap(), (0..n).max_by(by).unwrap());
                let mut name = k.spec().name.to_string();
                name[..1].make_ascii_uppercase();
                ui.label(name);
                for v in [lo, hi] {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        if link(ui, &s.villages[v].name) {
                            *next = Some(Sel::Village(v));
                        }
                        ui.label(RichText::new(format!("{:.1}", s.worth(v, k))).small().color(DIM));
                    });
                }
                ui.end_row();
            }
        });
        let mut roads: Vec<(f32, usize, usize)> = (0..n).flat_map(|v| s.partners(v).into_iter().filter(move |p| p.0 > v).map(move |(o, k)| (k, v, o))).collect();
        roads.sort_by(|a, b| b.0.total_cmp(&a.0));
        if !roads.is_empty() {
            ui.add_space(8.0);
            ui.label(RichText::new("Busiest lately").color(DIM));
        }
        for (_, a, b) in roads.into_iter().take(6) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                if link(ui, &s.villages[a].name) {
                    *next = Some(Sel::Village(a));
                }
                ui.label("and");
                if link(ui, &s.villages[b].name) {
                    *next = Some(Sel::Village(b));
                }
            });
        }
    });
}

fn wildlife(ui: &mut egui::Ui, g: &mut Game, next: &mut Option<Sel>) {
    let w = &g.sim.wild;
    ui.label(RichText::new("Wildlife").heading().color(GOLD));
    ui.label(RichText::new("Choose a kind to go and see one.").small().color(DIM));
    ui.add_space(4.0);
    let row = |ui: &mut egui::Ui, name: &str, n: usize, k: usize| -> bool {
        let mut hit = false;
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(100.0, 20.0), Sense::hover());
            let mut u = ui.new_child(egui::UiBuilder::new().max_rect(r));
            hit = link(&mut u, name);
            let (r, _) = ui.allocate_exact_size(vec2(60.0, 20.0), Sense::hover());
            ui.painter().text(r.right_center(), Align2::RIGHT_CENTER, n.to_string(), FontId::proportional(16.0), INK);
            let (r, _) = ui.allocate_exact_size(vec2(190.0, 20.0), Sense::hover());
            let l: Vec<f32> = w.past.iter().filter_map(|p| p.get(k)).map(|&v| v as f32).chain([n as f32]).collect();
            let top = l.iter().fold(1.0f32, |a, &b| a.max(b));
            if l.len() > 1 {
                let q = l.iter().enumerate().map(|(i, v)| pos2(r.left() + 14.0 + i as f32 / (l.len() - 1) as f32 * (r.width() - 14.0), r.bottom() - 3.0 - v / top * (r.height() - 6.0))).collect();
                ui.painter().add(egui::Shape::line(q, Stroke::new(1.5_f32, Color32::from_rgb(150, 204, 178))));
            }
        });
        hit
    };
    let at = g.goal.at;
    for sp in Sp::ALL.into_iter().filter(|s| !s.tame()) {
        let mut name = sp.spec().many.to_string();
        name[..1].make_ascii_uppercase();
        if row(ui, &name, w.count(sp), sp as usize) {
            let a = w.animals.iter().filter(|a| a.sp == sp && a.act != Act::Den).min_by(|a, b| (a.pos - at).length().total_cmp(&(b.pos - at).length()));
            match a {
                Some(a) => *next = Some(Sel::Animal(a.id)),
                None => g.toast = Some((format!("The {} are asleep for the winter.", sp.spec().many), 4.0)),
            }
        }
    }
    if row(ui, "Fish", w.fish() as usize, 16) {
        *next = w.shoal_near(at, 2000.0).map(Sel::Shoal);
    }
}

fn host(ui: &mut egui::Ui, g: &mut Game, h: u32, next: &mut Option<Sel>) {
    let Some(host) = g.sim.host(h).cloned() else { return };
    ui.label(RichText::new(format!("{}'s host", g.sim.p(host.captain).name)).heading().color(GOLD));
    ui.label(host.describe(&g.sim));
    ui.label(format!("{}, {:.0} food", arms(&g.sim, &host), host.food));
    ui.add_space(4.0);
    ui.label(RichText::new(format!("What {} has learned", g.sim.p(host.captain).name)).color(DIM));
    for k in Knack::ALL {
        let (s, v) = (k.spec(), g.sim.knack(host.captain, k));
        let r = ui.horizontal(|ui| {
            bar(ui, s.name, v * 100.0, GOLD.gamma_multiply(0.8));
            ui.label(RichText::new(crate::sim::captain::rank_name(v)).small().color(DIM));
        });
        r.response.on_hover_text(s.tip);
    }
    ui.separator();
    egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
        ui.set_width(380.0);
        for &p in [host.captain].iter().chain(&host.members) {
            let q = g.sim.p(p);
            ui.horizontal(|ui| {
                if link(ui, q.full()) {
                    *next = Some(Sel::Person(p));
                }
                let role = if q.captain { "captain" } else { q.job.title() };
                let with = g.sim.gear(p).map_or(String::new(), |m| format!(", with a {}", m.spec().one));
                ui.label(RichText::new(format!("{role} from {}{with}", g.sim.villages[q.village as usize].name)).small().color(DIM));
            });
        }
    });
    ui.checkbox(&mut g.follow, "Follow with the camera");
}

fn captains(ctx: &egui::Context, g: &mut Game) {
    let l: Vec<Host> = g.sim.hosts.iter().filter(|h| h.realm == PLAYER && h.militia.is_none()).cloned().collect();
    if l.is_empty() {
        return;
    }
    // As many side by side as fit left of the map, the rest in rows above; centred when there is room.
    let (each, map) = (372.0, 340.0);
    let m = middle(ctx);
    let per = (((m.width() - 14.0 - map + 8.0) / each) as usize).max(1);
    let row = l.len().min(per) as f32 * each - 8.0;
    let x = (m.width() * 0.5 - map - row * 0.5).min(0.0);
    egui::Area::new("captains".into()).anchor(Align2::CENTER_BOTTOM, vec2(x, -12.0)).show(ctx, |ui| {
        for l in l.chunks(per) {
            ui.horizontal(|ui| {
                for h in l {
                    let on = g.active == Some(h.id);
                    // The whole box chooses the captain, except where there is a button.
                    let whole = egui::UiBuilder::new().id_salt(("captain", h.id)).sense(Sense::click());
                    let pick = ui.scope_builder(whole, |ui| {
                        let edge = if on { Stroke::new(2.0_f32, GOLD) } else if ui.response().contains_pointer() { Stroke::new(2.0_f32, GOLD.gamma_multiply(0.45)) } else { Stroke::new(2.0_f32, EDGE) };
                        frame().stroke(edge).show(ui, |ui| {
                            ui.set_width(330.0);
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    let name = RichText::new(g.sim.p(h.captain).full()).size(21.0).color(if on { GOLD } else { INK });
                                    let r = ui.add(egui::Label::new(name).sense(Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand);
                                    if r.on_hover_text("Go to this captain").clicked() {
                                        g.active = Some(h.id);
                                        g.sel = Sel::Host(h.id);
                                        g.look_at(h.pos, 80.0);
                                    }
                                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                                        let low = h.food < h.size() as f32 * 1.5;
                                        ui.label(RichText::new(format!("{} strong, {:.0} food", h.size(), h.food)).small().color(if low { Color32::from_rgb(226, 120, 86) } else { DIM }));
                                    });
                                });
                                ui.label(RichText::new(h.describe(&g.sim)).small());
                                ui.horizontal(|ui| {
                                    for (p, n, t) in [
                                        (Posture::Gentle, "Gentle", "Ask kindly and take little. Slow, and nobody gets hurt. Gives way to a stronger host."),
                                        (Posture::Firm, "Firm", "Lean on people. Quicker if you outnumber them, but they remember. Rival hosts must leave or fight."),
                                        (Posture::Fierce, "Fierce", "Take what you came for. People will fight back, and some will die. Attacks rival hosts on sight."),
                                    ] {
                                        if ui.selectable_label(h.posture == p, n).on_hover_text(t).clicked() {
                                            g.sim.host_mut(h.id).unwrap().posture = p;
                                            g.active = Some(h.id);
                                        }
                                    }
                                    if !h.path.is_empty() && ui.button("Halt").clicked() {
                                        g.give(h.id, Order::Hold);
                                    }
                                });
                            });
                        });
                    });
                    let box_ = pick.response.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Double-click to go there");
                    // Two quick clicks on different captains only choose them.
                    let last = egui::Id::new("last captain clicked");
                    let again = ui.data(|d| d.get_temp::<u32>(last)) == Some(h.id);
                    if box_.clicked() {
                        g.active = Some(h.id);
                        ui.data_mut(|d| d.insert_temp(last, h.id));
                    }
                    if again && (box_.double_clicked() || box_.triple_clicked()) {
                        g.sel = Sel::Host(h.id);
                        g.look_at(h.pos, 80.0);
                    }
                }
            });
        }
    });
}

fn ask(ctx: &egui::Context, g: &mut Game) {
    let Some((v, at)) = g.ask else { return };
    let Some(h) = g.active.and_then(|a| g.sim.host(a)) else { return };
    let (id, name, posture) = (h.id, g.sim.p(h.captain).name.clone(), h.posture);
    let vil = &g.sim.villages[v];
    let own = vil.realm == PLAYER;
    let vn = vil.name.clone();
    let guard = g.sim.guard_might(v).ceil();
    let shut = g.sim.town(v).shut();
    let (smith, short) = (Make::suited(posture).spec(), g.sim.town(v).iron < Make::suited(posture).spec().iron);
    let foes: Vec<(u32, String, String)> = g.sim.strangers(v, PLAYER).iter().filter(|f| g.sim.sees_host(f)).map(|f| (f.id, g.sim.p(f.captain).name.clone(), arms(&g.sim, f))).collect();
    let ours = arms(&g.sim, h);
    let mut attack = None;
    let mut pick = None;
    egui::Area::new("ask".into()).fixed_pos(pt(ctx, at)).constrain_to(middle(ctx)).order(egui::Order::Foreground).show(ctx, |ui| {
        frame().show(ui, |ui| {
            ui.set_width(300.0);
            ui.label(RichText::new(format!("Send {name} to {vn}")).size(21.0).color(GOLD));
            let mut b = |ui: &mut egui::Ui, t: &str, d: Deed, tip: String| {
                if ui.add_sized([300.0, 30.0], egui::Button::new(t)).on_hover_text(tip).clicked() {
                    pick = Some(d);
                }
            };
            if !own {
                b(ui, "Win them over", Deed::WinOver, match posture {
                    Posture::Gentle => "Stay some days, talk and lend a hand until they choose you.".into(),
                    Posture::Firm => format!("Press them to join. Quicker, but they stay wary for long. Your host must be stronger than their {guard:.0}{}.", if shut { ", walls included, or the gates stay shut" } else { "" }),
                    Posture::Fierce => format!("Take the village by force against a strength of about {guard:.0}. They will be sullen, and may rise when you leave.{}", if shut { " The gates are shut and must be broken down first, under fire from the walls." } else { "" }),
                });
            }
            b(ui, "Ask for followers", Deed::Muster, "More people join if you are less gentle, but the village sours.".into());
            b(ui, "Ask for food", Deed::Provision, "Fill the packs from their barn.".into());
            b(ui, "Give food", Deed::Gift, "A gift goes a long way towards winning hearts.".into());
            b(ui, "Just visit", Deed::Visit, "Walk there and rest by the fire.".into());
            if own {
                b(ui, "Put the smithy to work", Deed::Smithy, format!("A {} captain asks for {}{}{}", ["gentle", "firm", "fierce"][posture as usize], smith.many, match Make::suited(posture) {
                    Make::Ploughs => ": richer harvests here.",
                    Make::Bows => ": your people shoot before the lines meet.",
                    Make::Swords => ": your people strike harder.",
                }, if short { " There is no iron here yet; traders bring it from villages with a mine." } else { "" }));
                b(ui, "Send everyone home", Deed::Settle, "The host breaks up and its people go back to their families.".into());
            }
            for (f, n, k) in &foes {
                let t = RichText::new(format!("Attack {n}'s host")).color(Color32::from_rgb(232, 122, 92));
                if ui.add_sized([300.0, 30.0], egui::Button::new(t)).on_hover_text(format!("Yours: {ours}. Theirs: {k}. Some may be hurt or killed.")).clicked() {
                    attack = Some(*f);
                }
            }
            if ui.button("Never mind").clicked() {
                g.ask = None;
            }
        });
    });
    if let Some(f) = attack {
        g.ask = None;
        g.give(id, Order::Attack(f));
    }
    if let Some(d) = pick {
        g.ask = None;
        g.give(id, Order::Village(v as u16, d));
    }
}

fn chronicle(ctx: &egui::Context, g: &mut Game) {
    let mut go = None;
    let at = sides(ctx);
    let room = (middle(ctx).height() - at.y - 432.0).max(60.0); // leaves room for the map
    let tall = if g.log > 0.0 { g.log.clamp(60.0, room) } else { room.min(330.0) };
    egui::Area::new("news".into()).anchor(Align2::RIGHT_TOP, vec2(-at.x, at.y)).show(ctx, |ui| {
        frame().show(ui, |ui| {
            ui.set_width(400.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Chronicle").size(22.0).color(GOLD));
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    ui.checkbox(&mut g.all_news, "All realms");
                });
            });
            let list = egui::ScrollArea::vertical().max_height(tall).auto_shrink([true, g.log == 0.0]).show(ui, |ui| {
                ui.set_width(395.0);
                for e in g.sim.events.iter().rev().filter(|e| g.all_news || e.realm == PLAYER).take(200) {
                    let c = match e.what {
                        What::Birth => Color32::from_rgb(196, 214, 150),
                        What::Death => Color32::from_rgb(170, 164, 168),
                        What::Love => Color32::from_rgb(232, 170, 160),
                        What::Rule => Color32::from_rgb(150, 190, 236),
                        What::Clash => Color32::from_rgb(232, 122, 92),
                        What::Feast => GOLD,
                        What::Work => INK,
                        What::Wild => Color32::from_rgb(150, 204, 178),
                    };
                    let r = ui.add(egui::Label::new(RichText::new(&e.text).color(c)).wrap().sense(Sense::click()));
                    if r.on_hover_text(g.sim.date(e.day)).clicked() {
                        go = Some((e.pos, e.who));
                    }
                }
            });
            // A grip along the bottom edge.
            let (r, grip) = ui.allocate_exact_size(vec2(400.0, 12.0), Sense::click_and_drag());
            let c = if grip.hovered() || grip.dragged() { GOLD } else { DIM.gamma_multiply(0.7) };
            for y in [4.0, 8.0] {
                ui.painter().hline(r.center().x - 22.0..=r.center().x + 22.0, r.top() + y, Stroke::new(1.5_f32, c));
            }
            if let Some(p) = grip.interact_pointer_pos().filter(|_| grip.dragged()) {
                g.log = (p.y - list.inner_rect.top() - 12.0).clamp(60.0, room);
            }
            if grip.on_hover_cursor(egui::CursorIcon::ResizeVertical).on_hover_text("Drag to resize. Double-click to fit.").double_clicked() {
                g.log = 0.0;
            }
        });
    });
    if let Some((p, w)) = go {
        // The place where it happened, which says nothing about where they are now.
        g.look_at(p, 45.0);
        if let Some(w) = w {
            g.sel = Sel::Person(w);
        }
    }
}

/// A soft glow that fades towards its edge.
fn halo(p: &egui::Painter, c: Pos2, r: f32, col: Color32) {
    const N: u32 = 32;
    let mut m = egui::Mesh::default();
    m.colored_vertex(c, col);
    for (ring, (far, glow)) in [(0.4, 0.8), (0.65, 0.35), (1.0, 0.0)].into_iter().enumerate() {
        let first = 1 + ring as u32 * N;
        for i in 0..N {
            m.colored_vertex(c + Vec2::angled(i as f32 / N as f32 * std::f32::consts::TAU) * r * far, col.gamma_multiply(glow));
            let (a, b) = (first + i, first + (i + 1) % N);
            if ring == 0 {
                m.add_triangle(0, a, b);
            } else {
                m.add_triangle(a - N, a, b);
                m.add_triangle(a - N, b, b - N);
            }
        }
    }
    p.add(m);
}

/// North is up, as on the map. The needle points the way the camera looks.
fn compass(p: &egui::Painter, c: Pos2, yaw: f32) {
    p.circle(c, 22.0, PANEL, Stroke::new(1.0_f32, GOLD.gamma_multiply(0.6)));
    for d in [vec2(1.0, 0.0), vec2(0.0, 1.0), vec2(-1.0, 0.0)] {
        p.line_segment([c + d * 16.0, c + d * 19.0], Stroke::new(1.5_f32, DIM));
    }
    p.text(c - vec2(0.0, 15.5), Align2::CENTER_CENTER, "N", FontId::proportional(12.0), INK);
    let ahead = vec2(-yaw.sin(), -yaw.cos());
    let side = ahead.rot90() * 4.0;
    for (tip, col) in [(ahead * -8.0, DIM), (ahead * 11.0, GOLD)] {
        p.add(egui::Shape::convex_polygon(vec![c + tip, c + side, c - side], col, Stroke::NONE));
    }
}

fn minimap(ctx: &egui::Context, g: &mut Game) {
    if g.mini.is_none() {
        let n = 320usize;
        let w = &g.sim.world;
        let mut im = egui::ColorImage::filled([n, n], Color32::BLACK);
        for z in 0..n {
            for x in 0..n {
                let p = glam::vec2(x as f32 + 0.5, z as f32 + 0.5) * (1024.0 / n as f32);
                let h = w.h(p);
                let lit = 1.0 + (w.h(p + glam::vec2(2.0, 2.0)) - h) * 0.12;
                let c: [f32; 3] = if h < 0.0 {
                    let k = (h / -14.0).clamp(0.0, 1.0);
                    [70.0 - 44.0 * k, 122.0 - 60.0 * k, 138.0 - 48.0 * k]
                } else if w.river_at(p) > -900.0 {
                    [78.0, 132.0, 150.0]
                } else if h < 1.1 {
                    [196.0, 176.0, 128.0]
                } else if w.wear_at(p) > 0.3 {
                    [190.0, 164.0, 116.0]
                } else {
                    let k = (h / 34.0).clamp(0.0, 1.0);
                    [104.0 + 60.0 * k, 126.0 + 14.0 * k, 66.0 + 72.0 * k].map(|v| v * lit.clamp(0.6, 1.4))
                };
                im.pixels[z * n + x] = Color32::from_rgb(c[0] as u8, c[1] as u8, c[2] as u8);
            }
        }
        for t in &w.trees {
            let i = (t.p.y / 1024.0 * n as f32) as usize * n + (t.p.x / 1024.0 * n as f32) as usize;
            im.pixels[i] = Color32::from_rgb(58, 84, 46);
        }
        g.mini = Some(ctx.load_texture("mini", im, egui::TextureOptions::LINEAR));
    }
    let tex = g.mini.as_ref().unwrap().id();
    egui::Area::new("mini".into()).anchor(Align2::RIGHT_BOTTOM, vec2(-sides(ctx).x, -12.0)).show(ctx, |ui| {
        Frame::new().fill(PANEL).stroke(Stroke::new(1.0_f32, EDGE)).corner_radius(6).inner_margin(Margin::same(6)).show(ui, |ui| {
            let (r, resp) = ui.allocate_exact_size(Vec2::splat(300.0), Sense::click_and_drag());
            let p = ui.painter_at(r);
            p.image(tex, r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            let at = |w: V2| r.min + vec2(w.x, w.y) / 1024.0 * r.width();
            let chosen = g.active.and_then(|a| g.sim.host(a));
            if g.sim.foggy() {
                // Duller where nobody of ours can see.
                const Q: usize = 50;
                let k = r.width() / Q as f32;
                let mut m = egui::Mesh::default();
                for i in 0..Q * Q {
                    let c = vec2((i % Q) as f32, (i / Q) as f32);
                    if !g.sim.in_sight((V2::new(c.x, c.y) + 0.5) * (1024.0 / Q as f32)) {
                        m.add_colored_rect(Rect::from_min_size(r.min + c * k, Vec2::splat(k)), Color32::from_black_alpha(95));
                    }
                }
                p.add(egui::Shape::mesh(m));
            }
            if let Some(h) = chosen {
                // Swells and fades about every three seconds.
                let k = 0.5 + 0.5 * (ui.input(|i| i.time) * 2.1).sin() as f32;
                halo(&p, at(h.pos), 17.0 + 4.0 * k, Color32::from_rgb(255, 226, 140).gamma_multiply(0.75 + 0.25 * k));
            }
            for v in &g.sim.villages {
                p.rect(Rect::from_center_size(at(v.c), Vec2::splat(9.0)), 2.0, realm_col(v.realm), Stroke::new(1.5_f32, Color32::from_rgb(30, 24, 18)), StrokeKind::Outside);
            }
            // The chosen captain goes last, on top of any others in the same place.
            let unseen = g.sim.unseen();
            for q in g.sim.watch.seen.iter().filter(|q| unseen.contains(&q.host)) {
                // Seen here a while ago.
                p.circle(at(q.pos), 3.5, realm_col(q.realm).gamma_multiply(0.35), Stroke::new(1.0_f32, Color32::WHITE.gamma_multiply(0.7 * (1.0 - (g.sim.day - q.day)).clamp(0.2, 1.0))));
            }
            for x in &g.sim.watch.spies {
                p.circle(at(g.sim.p(x.id).pos), 2.8, Color32::from_rgb(20, 20, 26), Stroke::new(1.5_f32, realm_col(PLAYER).lerp_to_gamma(Color32::WHITE, 0.5)));
            }
            let others = g.sim.hosts.iter().filter(|h| h.militia.is_none() && Some(h.id) != g.active && !unseen.contains(&h.id));
            for h in others.chain(chosen) {
                p.circle(at(h.pos), 4.0, realm_col(h.realm), Stroke::new(1.5_f32, Color32::WHITE));
            }
            // The part of the land in view.
            let k = |x: f32, y: f32| g.ground_at(g.size * glam::vec2(x, y));
            let q: Vec<Pos2> = [(0.0, 0.12), (1.0, 0.12), (1.0, 1.0), (0.0, 1.0)].iter().filter_map(|&(x, y)| k(x, y)).map(at).collect();
            if q.len() == 4 {
                p.add(egui::Shape::closed_line(q, Stroke::new(1.5_f32, INK)));
            } else {
                p.circle_stroke(at(g.cam.at), 7.0, Stroke::new(1.5_f32, INK));
            }
            compass(&p, r.min + Vec2::splat(28.0), g.cam.yaw);
            if let Some(m) = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.clicked()) {
                let w = (m - r.min) / r.width() * 1024.0;
                g.goal.at = glam::vec2(w.x, w.y);
                g.follow = false;
            }
        });
    });
}

const KEYS: &[(&str, &str)] = if MAC { MAC_KEYS } else { PC_KEYS };
const MAC_KEYS: &[(&str, &str)] = &[
    ("Click", "Get to know a person, animal, house or village"),
    ("Two-finger click", "Send the chosen captain there, or against a rival host"),
    ("Two fingers, WASD", "Move over the land"),
    ("Twist, Q, E", "Turn the view"),
    ("Shift + two fingers", "Turn and tilt the view"),
    ("Pinch", "Closer and further away"),
    ("N, V, T, R", "Meet someone, see the wildlife, the trade, your retinue"),
    ("F", "Follow whoever is chosen"),
    ("Tab", "Next captain, or click their box below"),
    ("H", "Back to your first village"),
    ("Space, 1, 2, 3", "Pause and speed"),
    ("B, C", "Borders, chronicle"),
    ("Cmd + S, F, P", "Save, full screen, take a picture"),
];
const PC_KEYS: &[(&str, &str)] = &[
    ("Left click", "Get to know a person, animal, house or village"),
    ("Right click", "Send the chosen captain there, or against a rival host"),
    ("Left drag, WASD", "Move over the land"),
    ("Right drag, Q, E", "Turn and tilt the view"),
    ("Wheel", "Closer and further away"),
    ("N, V, T, R", "Meet someone, see the wildlife, the trade, your retinue"),
    ("F", "Follow whoever is chosen"),
    ("Tab", "Next captain, or click their box below"),
    ("H", "Back to your first village"),
    ("Space, 1, 2, 3", "Pause and speed"),
    ("B, C", "Borders, chronicle"),
    ("+, −", "Larger or smaller text"),
    ("F5, F11, F12", "Save, full screen, take a picture"),
];

fn help(ctx: &egui::Context, g: &mut Game) {
    egui::Area::new("help".into()).anchor(Align2::CENTER_CENTER, vec2(0.0, -20.0)).order(egui::Order::Foreground).show(ctx, |ui| {
        frame().inner_margin(Margin::same(26)).show(ui, |ui| {
            ui.set_width(620.0);
            ui.label(RichText::new("Welcome").size(34.0).color(GOLD));
            ui.label("One village looks to you, and a captain is waiting by the fire. Everyone you see has a name, a family and work to do.");
            ui.label("Choose your captain below, then right-click another village to send them there. Win two villages in three and you can sail on to another land with your captains, or stay in peace. There is no hurry, and you cannot lose.");
            ui.add_space(8.0);
            egui::Grid::new("keys").num_columns(2).spacing([24.0, 5.0]).show(ui, |ui| {
                for (k, t) in KEYS {
                    ui.label(RichText::new(*k).color(GOLD));
                    ui.label(*t);
                    ui.end_row();
                }
            });
            ui.add_space(10.0);
            if ui.button("Begin").clicked() {
                g.help = false;
                g.paused = false;
            }
        });
    });
}

const RIVALS: [(Rivals, &str, &str); 3] = [
    (Rivals::None, "Alone", "No other lords. Every village is free to choose you."),
    (Rivals::Neighbourly, "Neighbours", "Three other lords, who only court free villages."),
    (Rivals::Contested, "Rivals", "Three other lords with plans of their own. They join forces, march on your villages and come to the aid of theirs. You only see their hosts near your own people."),
];
fn rivals(ui: &mut egui::Ui, g: &mut Game) {
    for (r, n, t) in RIVALS {
        ui.radio_value(&mut g.new_rivals, r, n).on_hover_text(t);
    }
}

fn title(ctx: &egui::Context, g: &mut Game) {
    egui::Area::new("title".into()).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(ctx, |ui| {
        frame().inner_margin(Margin::symmetric(56, 34)).show(ui, |ui| {
            ui.set_width(420.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("Warlords").size(76.0).color(GOLD));
                ui.label(RichText::new(concat!("Version ", env!("CARGO_PKG_VERSION"))).small().color(DIM));
                ui.add_space(12.0);
                if save_path().exists() && ui.add_sized([300.0, 42.0], egui::Button::new(RichText::new("Continue").size(23.0))).clicked() {
                    match Game::load() {
                        Ok(s) => g.enter(s),
                        Err(e) => g.say(format!("Could not open the saved land: {e}")),
                    }
                }
                if ui.add_sized([300.0, 42.0], egui::Button::new(RichText::new("New land").size(23.0))).clicked() {
                    Game::keep_old_save();
                    let s = Sim::new(g.new_seed, g.new_rivals);
                    g.enter(s);
                    g.help = true;
                    g.paused = true;
                }
                ui.horizontal(|ui| {
                    ui.add_space(40.0);
                    rivals(ui, g);
                });
                ui.horizontal(|ui| {
                    ui.add_space(110.0);
                    ui.label(RichText::new("Land number").color(DIM));
                    ui.add(egui::DragValue::new(&mut g.new_seed));
                });
                ui.label(RichText::new(crate::isle::Shape::of(g.new_seed).title()).small().color(DIM));
                ui.add_space(6.0);
                if ui.add_sized([300.0, 34.0], egui::Button::new("Quit")).clicked() {
                    g.quit = true;
                }
                if let Some((t, _)) = &g.toast {
                    ui.label(t);
                }
            });
        });
    });
}

fn menu(ctx: &egui::Context, g: &mut Game) {
    egui::Area::new("menu".into()).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).order(egui::Order::Foreground).show(ctx, |ui| {
        frame().inner_margin(Margin::symmetric(40, 28)).show(ui, |ui| {
            ui.set_width(300.0);
            ui.vertical_centered_justified(|ui| {
                ui.label(RichText::new("Resting").size(34.0).color(GOLD));
                if ui.button("Back to the land").clicked() {
                    g.mode = Mode::Play;
                }
                if g.sim.won && ui.button("Sail for a new land").clicked() {
                    g.mode = Mode::Play;
                    g.plan_voyage();
                }
                if ui.button("Save").clicked() {
                    g.save(true);
                }
                if ui.button("How to play").clicked() {
                    g.help = true;
                    g.mode = Mode::Play;
                }
                ui.checkbox(&mut g.music, "Music");
                ui.checkbox(&mut g.sound, "Sounds of the land");
                ui.checkbox(&mut g.borders, "Borders when seen from high up");
                ui.add_space(6.0);
                let mut pc = (g.sharp * 100.0).round();
                let now = if g.ease && g.sharp_now < g.sharp - 0.01 { format!(" (now {:.0}%)", g.sharp_now * 100.0) } else { String::new() };
                ui.label(format!("Sharpness of the scenery: {pc:.0}%{now}"));
                ui.spacing_mut().slider_width = 300.0;
                ui.visuals_mut().widgets.inactive.bg_fill = Color32::from_rgb(110, 92, 64);
                if ui.add(egui::Slider::new(&mut pc, 40.0..=100.0).step_by(5.0).show_value(false)).changed() {
                    g.sharp = pc / 100.0;
                }
                ui.checkbox(&mut g.ease, "Lower it by itself when slow");
                ui.checkbox(&mut g.light, "Lighter grass, shadows and distance");
                ui.columns(2, |c| {
                    if c[0].button("Smaller text").clicked() {
                        g.scale = (g.scale - 0.1).max(0.6);
                    }
                    if c[1].button("Larger text").clicked() {
                        g.scale = (g.scale + 0.1).min(2.5);
                    }
                });
                ui.add_space(6.0);
                if ui.button("Save and go to the title").clicked() {
                    g.save(true);
                    g.mode = Mode::Title;
                    g.sel = Sel::None;
                    g.follow = false;
                }
                if ui.button("Save and quit").clicked() {
                    g.save(true);
                    g.quit = true;
                }
            });
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::scene::Camera;

    const W: f32 = 2560.0;
    const H: f32 = 1440.0;

    fn game() -> (egui::Context, Game) {
        let mut g = Game::new(Sim::new(7, Rivals::None));
        g.size = glam::vec2(W, H);
        g.mode = Mode::Play;
        let ctx = egui::Context::default();
        setup(&ctx);
        (ctx, g)
    }
    fn pass(ctx: &egui::Context, g: &mut Game, events: Vec<egui::Event>) -> Vec<(String, Pos2)> {
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(W, H))), events, ..Default::default() };
        let out = ctx.run(input, |c| draw(c, g));
        out.shapes.iter().filter_map(|s| match &s.shape {
            egui::Shape::Text(t) => Some((t.galley.text().to_string(), t.pos + t.galley.size() * 0.5)),
            _ => None,
        }).collect()
    }
    /// Find a piece of text on the screen and click it.
    fn click(ctx: &egui::Context, g: &mut Game, what: &str) {
        pass(ctx, g, vec![]);
        let seen = pass(ctx, g, vec![]);
        let at = seen.iter().find(|s| s.0 == what).unwrap_or_else(|| panic!("no '{what}' among {seen:?}")).1;
        pass(ctx, g, vec![egui::Event::PointerMoved(at)]);
        for pressed in [true, false] {
            pass(ctx, g, vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }]);
        }
    }

    #[test]
    fn orders_through_the_menu_reach_the_captain() {
        let (ctx, mut g) = game();
        g.update(0.01);
        let home = g.sim.villages.iter().position(|v| v.realm == PLAYER).unwrap();
        let to = g.sim.villages[home].near[0] as usize;
        g.goal = Camera { at: g.sim.villages[to].c, y: 0.0, yaw: 0.5, dist: 200.0, tilt: 0.0 };
        g.cam = g.goal.clone();
        g.update(0.001);
        let px = g.project(g.on_ground(g.sim.villages[to].c)).unwrap();
        g.right_click(px);
        assert_eq!(g.ask.map(|a| a.0), Some(to));
        click(&ctx, &mut g, "Win them over");
        let h = g.sim.host(g.active.unwrap()).unwrap();
        assert_eq!(h.order, Order::Village(to as u16, Deed::WinOver));
        assert!(!h.path.is_empty());
        click(&ctx, &mut g, "Firm");
        assert_eq!(g.sim.host(g.active.unwrap()).unwrap().posture, Posture::Firm);
        click(&ctx, &mut g, "8×");
        assert_eq!(g.speed, 8.0);
    }

    #[test]
    fn a_rival_host_in_the_village_can_be_told_apart_and_attacked() {
        let (ctx, mut g) = game();
        g.sim = Sim::new(7, Rivals::Neighbourly);
        let home = g.sim.villages.iter().position(|v| v.realm == PLAYER).unwrap();
        let foe = g.sim.hosts.iter().find(|h| h.realm != PLAYER).unwrap().id;
        let c = g.sim.villages[home].c;
        let all: Vec<Pid> = { let h = g.sim.host(foe).unwrap(); h.members.iter().copied().chain([h.captain]).collect() };
        for p in &all {
            g.sim.pm(*p).pos = c + glam::vec2(6.0, 3.0);
        }
        let h = g.sim.host_mut(foe).unwrap();
        (h.pos, h.order, h.think) = (c + glam::vec2(4.0, 2.0), Order::Hold, 900.0);
        for _ in 0..600 {
            g.sim.tick();
        }
        let own: Vec<Pid> = { let h = g.sim.host(g.active.unwrap()).unwrap(); h.members.iter().copied().chain([h.captain]).collect() };
        let gap = all.iter().flat_map(|a| own.iter().map(move |b| (*a, *b))).map(|(a, b)| (g.sim.p(a).pos - g.sim.p(b).pos).length()).fold(99.0, f32::min);
        assert!(gap > 0.6, "the camps overlap: {gap}");
        g.ask = Some((home, glam::vec2(900.0, 500.0)));
        let n = g.sim.p(g.sim.host(foe).unwrap().captain).name.clone();
        click(&ctx, &mut g, &format!("Attack {n}'s host"));
        assert_eq!(g.sim.host(g.active.unwrap()).unwrap().order, Order::Attack(foe));
        for _ in 0..100 {
            g.sim.tick();
        }
        assert!(g.sim.host(foe).is_none_or(|h| h.fighting));
        // The card of a follower offers the same.
        g.sim = Sim::new(7, Rivals::Neighbourly);
        g.active = g.sim.hosts.iter().find(|h| h.realm == PLAYER).map(|h| h.id);
        let h = g.sim.hosts.iter().find(|h| h.realm != PLAYER).unwrap();
        g.sel = Sel::Person(h.captain);
        let t = format!("Send {} to attack {}'s host", g.sim.p(g.sim.host(g.active.unwrap()).unwrap().captain).name, g.sim.p(h.captain).name);
        click(&ctx, &mut g, &t);
        assert!(matches!(g.sim.host(g.active.unwrap()).unwrap().order, Order::Attack(_)));
    }

    fn press(ctx: &egui::Context, g: &mut Game, pos: Pos2, pressed: bool) {
        pass(ctx, g, vec![egui::Event::PointerMoved(pos), egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }]);
    }

    #[test]
    fn the_choice_after_a_victory() {
        let (ctx, mut g) = game();
        g.sim.rivals = Rivals::Contested;
        g.sim.won = true;
        g.update(0.01);
        let was = g.voyage.unwrap().seed;
        click(&ctx, &mut g, "Another course");
        assert!(g.voyage.unwrap().seed != was);
        // Time stands still while they think about it.
        let t = g.sim.ticks;
        (0..20).for_each(|_| g.update(0.1));
        assert_eq!(g.sim.ticks, t);
        click(&ctx, &mut g, "Stay a while, and make peace");
        assert!(g.voyage.is_none() && g.sim.saga.peace);
        (0..20).for_each(|_| g.update(0.1));
        assert!(g.voyage.is_none() && g.sim.ticks > t);
        // It can be had again from the menu, and the retinue has a page of its own.
        g.mode = Mode::Menu;
        click(&ctx, &mut g, "Sail for a new land");
        assert!(g.voyage.is_some() && g.mode == Mode::Play);
        g.voyage = None;
        click(&ctx, &mut g, "Retinue");
        assert!(g.sel == Sel::Retinue);
    }

    #[test]
    fn clicking_anywhere_in_a_captains_box_chooses_them() {
        let (ctx, mut g) = game();
        let mut h = g.sim.hosts.iter().find(|h| h.realm == PLAYER).unwrap().clone();
        let one = h.id;
        let two = g.sim.hosts.iter().map(|h| h.id).max().unwrap() + 1;
        h.id = two;
        g.sim.hosts.push(h);
        let (at, sel) = (g.goal.at, g.sel);
        for _ in 0..4 {
            pass(&ctx, &mut g, vec![]);
        }
        let r = ctx.memory(|m| m.area_rect("captains")).unwrap();
        assert_eq!(g.active, Some(one));
        // Bare panel, the line of text and the corner, on either box.
        for (x, who) in [(r.right() - 20.0, two), (r.left() + 20.0, one), (r.right() - 200.0, two), (r.left() + 5.0, one)] {
            for y in [r.top() + 5.0, r.center().y] {
                g.active = None;
                // Slowly, so that these are not double-clicks.
                (0..40).for_each(|_| drop(pass(&ctx, &mut g, vec![])));
                press(&ctx, &mut g, pos2(x, y), true);
                press(&ctx, &mut g, pos2(x, y), false);
                assert_eq!(g.active, Some(who), "at {x} {y} in {r:?}");
            }
        }
        // It neither moves the view nor opens anything, and the buttons inside still work.
        assert!(g.goal.at == at && g.sel == sel);
        // One after the other in haste only chooses. Twice the same goes there.
        g.sim.host_mut(two).unwrap().pos = at + glam::vec2(150.0, 0.0);
        (0..40).for_each(|_| drop(pass(&ctx, &mut g, vec![])));
        for (x, went) in [(r.left() + 5.0, false), (r.right() - 20.0, false), (r.right() - 20.0, true)] {
            for down in [true, false] {
                press(&ctx, &mut g, pos2(x, r.top() + 5.0), down);
            }
            assert_eq!(g.goal.at != at, went);
        }
        assert!(g.goal.at == at + glam::vec2(150.0, 0.0) && g.sel == Sel::Host(two) && g.active == Some(two));
        click(&ctx, &mut g, "Firm");
        assert_eq!(g.sim.hosts.iter().filter(|h| h.realm == PLAYER && h.posture == Posture::Firm).count(), 1);
    }

    #[test]
    fn the_chronicle_can_be_dragged_taller_and_shorter() {
        let (ctx, mut g) = game();
        for _ in 0..4 {
            pass(&ctx, &mut g, vec![]);
        }
        let area = || ctx.memory(|m| m.area_rect("news")).unwrap();
        for (by, more) in [(300.0, true), (-150.0, false), (3000.0, true)] {
            let was = area();
            let from = pos2(was.center().x, was.bottom() - 18.0);
            press(&ctx, &mut g, from, true);
            for k in 1..=5 {
                pass(&ctx, &mut g, vec![egui::Event::PointerMoved(from + vec2(0.0, by * k as f32 / 5.0))]);
            }
            press(&ctx, &mut g, from + vec2(0.0, by), false);
            pass(&ctx, &mut g, vec![]);
            pass(&ctx, &mut g, vec![]);
            assert!((area().height() > was.height() + 50.0) == more && (more || area().height() < was.height() - 50.0), "{was:?} by {by} gave {:?}", area());
            assert!(area().top() == was.top());
        }
        // However far it is dragged, the map stays clear, also on a small screen.
        assert!(area().bottom() < ctx.memory(|m| m.area_rect("mini")).unwrap().top());
        assert!(g.settings().contains(&format!("chronicle {:.0}", g.log)) && g.log > 300.0);
    }

    #[test]
    fn clicking_on_a_villager_selects_somebody_there() {
        let (ctx, mut g) = game();
        for _ in 0..2000 {
            g.sim.tick();
        }
        g.meet_someone();
        let Sel::Person(id) = g.sel else { panic!() };
        g.cam = g.goal.clone();
        g.update(0.001);
        let px = g.project(g.on_ground(g.sim.p(id).pos) + glam::Vec3::Y * 0.6).unwrap();
        match g.pick(px) {
            Sel::Person(p) => assert!((g.sim.p(p).pos - g.sim.p(id).pos).length() < 2.0),
            Sel::Host(_) => {}
            o => panic!("picked {o:?}"),
        }
        let name = g.sim.p(id).full();
        assert!(pass(&ctx, &mut g, vec![]).iter().any(|t| t.0 == name) || pass(&ctx, &mut g, vec![]).iter().any(|t| t.0 == name));
        click(&ctx, &mut g, "Menu");
        assert!(g.mode == Mode::Menu);
        click(&ctx, &mut g, "Back to the land");
        assert!(g.mode == Mode::Play);
    }

    /// On a very wide screen everything stays in the middle 3:2, on a laptop it uses the full width, and nothing covers anything else.
    #[test]
    fn panels_keep_to_the_middle_of_a_wide_screen() {
        let (ctx, mut g) = game();
        g.size = glam::vec2(5120.0, 1440.0);
        g.update(0.01);
        let first = g.sim.hosts.iter().find(|h| h.realm == PLAYER).unwrap().clone();
        g.sel = Sel::Person(first.captain);
        for captains in [1, 4] {
            // The second time with a Chronicle that was dragged as tall as it goes.
            g.log = if captains == 4 { 3000.0 } else { 0.0 };
            while g.sim.hosts.iter().filter(|h| h.realm == PLAYER).count() < captains {
                let mut h = first.clone();
                h.id = g.sim.hosts.iter().map(|h| h.id).max().unwrap() + 1;
                g.sim.hosts.push(h);
            }
            let wide = [1.0, 1.1, 1.3, 1.6, 2.0].map(|k| (vec2(5120.0, 1440.0) / k, 1.5));
            // MacBook Airs of 15 and 13 inches, below the notch, and one without.
            let small = [vec2(1710.0, 1073.0), vec2(1470.0, 924.0), vec2(1440.0, 900.0)].map(|s| (s, s.x / s.y));
            for (size, shape) in wide.into_iter().chain(small) {
                for right in [false, true] {
                    g.ask = Some((0, glam::vec2(if right { size.x - 5.0 } else { 5.0 }, 400.0)));
                    for _ in 0..4 {
                        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), ..Default::default() };
                        let _ = ctx.run(input, |c| draw(c, &mut g));
                    }
                    let at = |n: &'static str| ctx.memory(|m| m.area_rect(n)).unwrap_or_else(|| panic!("no {n}"));
                    let (l, r) = (size.x * 0.5 - size.y * shape * 0.5, size.x * 0.5 + size.y * shape * 0.5);
                    for n in ["top", "card", "news", "mini", "captains", "ask"] {
                        let q = at(n);
                        assert!(q.left() >= l - 1.0 && q.right() <= r + 1.0 && q.top() >= -1.0 && q.bottom() <= size.y + 1.0, "{n} at {q:?} leaves {l}..{r} on {size:?}");
                    }
                    assert!(at("card").left() < l + 14.0 && at("mini").right() > r - 14.0, "the sides are not used on {size:?}");
                    for (a, b) in [("top", "card"), ("top", "news"), ("card", "news"), ("news", "mini"), ("captains", "mini")] {
                        assert!(!at(a).shrink(1.0).intersects(at(b)), "{a} {:?} covers {b} {:?} on {size:?} with {captains}", at(a), at(b));
                    }
                }
            }
        }
    }
}
