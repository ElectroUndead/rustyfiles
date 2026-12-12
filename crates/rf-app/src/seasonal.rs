//! The New Year's decorations (the owner, 2026-12-12: "snow on the Dock, frost on the search bars, not in the way, and a switch to turn
//! them off"): a cap of snow resting on the top edge of each Dock island's glass, and frost in the corners of the search fields.
//!
//! WHAT IT COSTS. Nothing moves: both are drawn in the frames the views draw anyway, from numbers that depend only on the shape they
//! sit on, so no frame is asked for and no timer runs. A view that grows (the middle island under the pointer) redraws its snow with
//! the same pattern, anchored at the island's centre, so the snow does not crawl while the island widens.
//!
//! WHEN. Settings > General > Seasonal > "New Year's decorations" (`seasonal_decor`, on), and only while [`SEASON`] holds today. The season
//! is a flag in the code (the owner: "a flag, so that we can turn it on with an update"): an update sets it for the next season, and its
//! last day ends it by itself in a copy that is never updated.

use gpui_kit::*;

use crate::settings::Settings;

/// A season of decorations: its first and its last day (year, month, day), both included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Season {
    pub first: (i32, u32, u32),
    pub last: (i32, u32, u32),
}

impl Season {
    /// Whether `date` is one of the season's days.
    pub fn holds(&self, date: chrono::NaiveDate) -> bool {
        let day = |(y, m, d): (i32, u32, u32)| chrono::NaiveDate::from_ymd_opt(y, m, d);
        matches!((day(self.first), day(self.last)), (Some(a), Some(b)) if a <= date && date <= b)
    }
}

/// THE FLAG: the season an update turned on, or `None`. Set it for the next one in the update that should bring it.
pub const SEASON: Option<Season> = Some(Season { first: (2026, 12, 10), last: (2027, 1, 7) });

/// The season that holds today, if any.
pub fn season_now() -> Option<Season> {
    SEASON.filter(|s| s.holds(chrono::Local::now().date_naive()))
}

/// Once a season, in the main process: a notification that the decorations are on, where they are turned off, and a button that turns
/// them off at once (the owner: "on by default, with a notification that says where to turn it off, and a button to turn it off").
/// Nothing when no season holds, the switch is off, this season's notice was shown, or Windows cannot show our notifications (a build
/// without the Start menu shortcut, or notifications turned off): it is tried again at the next start then.
pub fn notice_once(cx: &mut App) {
    use futures::StreamExt;
    let Some(season) = season_now() else { return };
    let stamp = format!("{}-{:02}-{:02}", season.first.0, season.first.1, season.first.2);
    let Some(s) = cx.try_global::<Settings>() else { return };
    if !s.seasonal_decor || s.seasonal_notice == stamp {
        return;
    }
    if !dirs::data_dir().is_some_and(|d| d.join(r"Microsoft\Windows\Start Menu\Programs\rustyfiles.lnk").exists()) {
        return;
    }
    let (tx, mut rx) = futures::channel::mpsc::unbounded::<String>();
    let lines = [crate::t!("Dock'un adalarında kar, arama kutularında buz var. İstersen Ayarlar › Genel › Sezonsal'dan kapatabilirsin.")];
    let buttons = [
        rf_win::toast_post::Button { label: crate::t!("Süsleri kapat").to_string(), argument: "seasonal:off".into() },
        rf_win::toast_post::Button { label: crate::t!("Ayarlar").to_string(), argument: "seasonal:settings".into() },
    ];
    let toast = rf_win::toast_post::Toast { tag: "seasonal", title: crate::t!("Yılbaşı süsleri açık"), lines: &lines, launch: "seasonal:settings", buttons: &buttons, stays: false };
    match rf_win::toast_post::show(crate::installer::APP_ID, &toast, move |arg| {
        let _ = tx.unbounded_send(arg);
    }) {
        Ok(()) => {
            crate::settings::update(cx, |s| s.seasonal_notice = stamp);
            cx.spawn(async move |cx| {
                while let Some(arg) = rx.next().await {
                    cx.update(|cx| on_notice(&arg, cx));
                }
            })
            .detach();
        }
        Err(e) => log::info!("seasonal: no notification ({e}); it is tried again at the next start"),
    }
}

/// A button of the season's notification, or a click on it.
fn on_notice(arg: &str, cx: &mut App) {
    match arg {
        "seasonal:off" => crate::settings::update(cx, |s| s.seasonal_decor = false),
        "seasonal:settings" => crate::settings_view::open_place(crate::settings_nav::Place::sub(crate::settings_nav::Sub::GeneralSeasonal), cx),
        _ => {}
    }
}

/// Whether the decorations are drawn now: the switch is on and a season holds today.
pub fn on(cx: &App) -> bool {
    cx.try_global::<Settings>().is_some_and(|s| s.seasonal_decor) && season_now().is_some()
}

// ------------------------------------------------------------------------------------------------ snow on the Dock

/// A cap of snow on the top edge of a glass. `glass`: the glass in the element's own coordinates (logical px: x, y, width, height);
/// `None`: the glass is the element itself (a side island's box, which is exactly as big as its glass). `radius`: the glass's corner
/// radius, logical px. `dark`: the glass's tone is dark (the snow's shade under it is lighter there).
pub fn snow_cap(glass: Option<[f32; 4]>, radius: f32, dark: bool) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let (ox, oy) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
            let [gx, gy, gw, gh] = glass.unwrap_or([0.0, 0.0, f32::from(bounds.size.width), f32::from(bounds.size.height)]);
            let Some((top, bottom)) = snow_outline(gw, gh, radius) else { return };
            let at = |p: &(f32, f32), dy: f32| point(px(ox + gx + p.0), px(oy + gy + p.1 + dy));
            // the shade under the snow: the same shape a little lower, bluish grey, so the cap reads on a light glass too
            let shade: Vec<Point<Pixels>> = top.iter().map(|p| at(p, 0.0)).chain(bottom.iter().rev().map(|p| at(p, 1.3))).collect();
            let body: Vec<Point<Pixels>> = top.iter().map(|p| at(p, 0.0)).chain(bottom.iter().rev().map(|p| at(p, 0.0))).collect();
            let shade_colour = if dark { hsla(210. / 360., 0.30, 0.78, 0.32) } else { hsla(212. / 360., 0.32, 0.58, 0.38) };
            if let Some(path) = fill(&shade) {
                window.paint_path(path, shade_colour);
            }
            if let Some(path) = fill(&body) {
                window.paint_path(path, hsla(200. / 360., 0.30, 0.985, if dark { 0.90 } else { 0.96 }));
            }
            // a thin brighter line along the top: light caught by the snow's crest, only where the snow has some depth (over the thin
            // ends at the corners it read as a white outline of the glass)
            let deep = |t: &(f32, f32), b: &(f32, f32)| ((b.0 - t.0).powi(2) + (b.1 - t.1).powi(2)).sqrt() > 1.6;
            let crest: Vec<Point<Pixels>> = top.iter().zip(&bottom).filter(|(t, b)| deep(t, b)).map(|(t, _)| at(t, 0.4)).collect();
            if let Some(path) = stroke(&crest, 0.8) {
                window.paint_path(path, hsla(0., 0., 1., 0.85));
            }
        },
    )
    .absolute()
    .left(px(0.))
    .top(px(0.))
    .size_full()
    .into_any_element()
}

/// The snow's shape on a glass `w` x `h` with corners of `radius` (logical px, the glass's own coordinates): the top line (on the
/// glass's outline, from the left corner over the top to the right corner) and the bottom line (the same points moved inwards by the
/// snow's depth there), left to right. `None` for a glass too small to carry any.
pub fn snow_outline(w: f32, h: f32, radius: f32) -> Option<(Vec<(f32, f32)>, Vec<(f32, f32)>)> {
    if w < 24.0 || h < 12.0 {
        return None;
    }
    let r = radius.clamp(0.0, (w.min(h) / 2.0).max(0.0));
    // the depth at its fullest: about a tenth of the glass's height, never more than 5.5 px (a 48 px island carries ~4 px)
    let depth = (h * 0.09).clamp(2.5, 5.5);
    let centre = w / 2.0;
    let mut top: Vec<(f32, f32)> = Vec::new();
    let mut inward: Vec<(f32, f32)> = Vec::new();
    // The left corner from 205 degrees (a little down its side: snow slides off a steeper slope) to the top (270), the straight top, and
    // the right corner from 270 to 335. Angles in screen terms: y grows downwards.
    let corner = |cx_: f32, a0: f32, a1: f32, top: &mut Vec<(f32, f32)>, inward: &mut Vec<(f32, f32)>| {
        let steps = ((a1 - a0).abs() * r / 2.0).ceil().max(2.0) as usize;
        for k in 0..=steps {
            let a = (a0 + (a1 - a0) * k as f32 / steps as f32).to_radians();
            top.push((cx_ + r * a.cos(), r + r * a.sin()));
            inward.push((-a.cos(), -a.sin()));
        }
    };
    if r > 0.5 {
        corner(r, 205.0, 270.0, &mut top, &mut inward);
    }
    let (x0, x1) = (r, w - r);
    let mut x = x0;
    while x < x1 {
        top.push((x, 0.0));
        inward.push((0.0, 1.0));
        x += 2.0;
    }
    top.push((x1, 0.0));
    inward.push((0.0, 1.0));
    if r > 0.5 {
        corner(w - r, 270.0, 335.0, &mut top, &mut inward);
    }
    // how deep the snow is along its length: lumps measured from the centre (so a widening island keeps its pattern), a few drips, and
    // thinning out over the last stretch at both ends
    let first = top.first().map_or(0.0, |p| p.0);
    let last = top.last().map_or(w, |p| p.0);
    let span = (last - first).max(1.0);
    let bottom = top
        .iter()
        .zip(&inward)
        .map(|(&(x, y), &(nx, ny))| {
            let d = x - centre;
            let lumps = 0.78 + 0.16 * (d * 0.11 + 0.7).sin() + 0.10 * (d * 0.27 + 2.1).sin();
            let drips = drip(d);
            let u = ((x - first) / span).clamp(0.0, 1.0);
            let ends = smoothstep((u / 0.16).min((1.0 - u) / 0.16).clamp(0.0, 1.0));
            let t = (depth * lumps + drips) * ends;
            (x + nx * t, y + ny * t)
        })
        .collect();
    Some((top, bottom))
}

/// Snow along a bar's flat top edge (the one bar: `dock/snow_strip.rs`), drawn in the whole element: flat on the top line, lumps and
/// drips measured from the centre as the islands' caps are, no thinning at the ends (the bar runs off the screen's edges).
pub fn snow_strip(dark: bool) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let (ox, oy) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
            let w = f32::from(bounds.size.width);
            let (top, bottom) = flat_outline(w);
            let at = |p: &(f32, f32), dy: f32| point(px(ox + p.0), px(oy + p.1 + dy));
            let shade: Vec<Point<Pixels>> = top.iter().map(|p| at(p, 0.0)).chain(bottom.iter().rev().map(|p| at(p, 1.3))).collect();
            let body: Vec<Point<Pixels>> = top.iter().map(|p| at(p, 0.0)).chain(bottom.iter().rev().map(|p| at(p, 0.0))).collect();
            let shade_colour = if dark { hsla(210. / 360., 0.30, 0.78, 0.32) } else { hsla(212. / 360., 0.32, 0.58, 0.38) };
            if let Some(path) = fill(&shade) {
                window.paint_path(path, shade_colour);
            }
            if let Some(path) = fill(&body) {
                window.paint_path(path, hsla(200. / 360., 0.30, 0.985, if dark { 0.90 } else { 0.96 }));
            }
            let crest: Vec<Point<Pixels>> = top.iter().map(|p| at(p, 0.4)).collect();
            if let Some(path) = stroke(&crest, 0.8) {
                window.paint_path(path, hsla(0., 0., 1., 0.85));
            }
        },
    )
    .absolute()
    .left(px(0.))
    .top(px(0.))
    .size_full()
    .into_any_element()
}

/// The flat snow's top line (y 0) and bottom line over a width `w`, every 2 px, with the islands' depth, lumps and drips.
pub fn flat_outline(w: f32) -> (Vec<(f32, f32)>, Vec<(f32, f32)>) {
    let depth = 4.0;
    let centre = w / 2.0;
    let mut top = Vec::new();
    let mut x = 0.0;
    while x < w {
        top.push((x, 0.0));
        x += 2.0;
    }
    top.push((w, 0.0));
    let bottom = top
        .iter()
        .map(|&(x, _)| {
            let d = x - centre;
            (x, depth * (0.78 + 0.16 * (d * 0.11 + 0.7).sin() + 0.10 * (d * 0.27 + 2.1).sin()) + drip(d.rem_euclid(420.0) - 210.0))
        })
        .collect();
    (top, bottom)
}

/// A little mound of snow on a square's top edge (the Start button's logo: its two top squares). `x`, `y`, `side`: the square in the
/// parent's coordinates, logical px. The mound rises about a third of the square above its edge, reaches a hair past its sides and hangs
/// a pixel over the edge in two places.
pub fn snow_on_square(x: f32, y: f32, side: f32, dark: bool) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let (ox, oy) = (f32::from(bounds.origin.x) + x, f32::from(bounds.origin.y) + y);
            let (top, bottom) = mound(side);
            let at = |p: &(f32, f32), dy: f32| point(px(ox + p.0), px(oy + p.1 + dy));
            let shape: Vec<Point<Pixels>> = top.iter().map(|p| at(p, 0.0)).chain(bottom.iter().rev().map(|p| at(p, 0.0))).collect();
            let shade: Vec<Point<Pixels>> = top.iter().map(|p| at(p, 0.0)).chain(bottom.iter().rev().map(|p| at(p, 0.9))).collect();
            if let Some(path) = fill(&shade) {
                window.paint_path(path, if dark { hsla(210. / 360., 0.30, 0.78, 0.35) } else { hsla(212. / 360., 0.32, 0.55, 0.45) });
            }
            if let Some(path) = fill(&shape) {
                window.paint_path(path, hsla(200. / 360., 0.30, 0.99, 0.97));
            }
        },
    )
    .absolute()
    .left(px(0.))
    .top(px(0.))
    .size_full()
    .into_any_element()
}

/// The mound's top line (above the square's edge, y < 0) and bottom line (on or a little under it), left to right, in the square's
/// coordinates.
pub fn mound(side: f32) -> (Vec<(f32, f32)>, Vec<(f32, f32)>) {
    let over = (side * 0.06).max(0.5);
    let (x0, x1) = (-over, side + over);
    let rise = (side * 0.30).max(1.5);
    let n = 14;
    let top = (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let x = x0 + (x1 - x0) * t;
            // a soft dome with two lumps, flattened to nothing at the ends
            let dome = (std::f32::consts::PI * t).sin().powf(0.7);
            let lumps = 1.0 + 0.12 * (t * 9.0 + 0.6).sin();
            (x, -rise * dome * lumps)
        })
        .collect();
    let bottom = (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let x = x0 + (x1 - x0) * t;
            // two drips over the edge
            let drip = 0.9 * (-((t - 0.28) / 0.07).powi(2)).exp() + 0.7 * (-((t - 0.71) / 0.06).powi(2)).exp();
            (x, drip * (side * 0.12).max(0.6))
        })
        .collect();
    (top, bottom)
}

/// Where the snow hangs a little lower: a soft bump every 37 to 61 px from the centre, at most 2.4 px deep.
fn drip(d: f32) -> f32 {
    const AT: [f32; 8] = [-118.0, -71.0, -34.0, 9.0, 47.0, 96.0, 141.0, 190.0];
    const DEEP: [f32; 8] = [1.6, 2.4, 1.1, 1.9, 2.2, 1.3, 2.0, 1.5];
    AT.iter().zip(DEEP).map(|(&c, deep)| deep * (-((d - c) / 3.2).powi(2)).exp()).sum()
}

fn smoothstep(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

fn fill(points: &[Point<Pixels>]) -> Option<Path<Pixels>> {
    let mut b = PathBuilder::fill();
    b.add_polygon(points, true);
    b.build().ok()
}

fn stroke(points: &[Point<Pixels>], width: f32) -> Option<Path<Pixels>> {
    if points.len() < 2 {
        return None;
    }
    let mut b = PathBuilder::stroke(px(width));
    b.add_polygon(points, false);
    b.build().ok()
}

// ------------------------------------------------------------------------------------------------ ice on the search fields

/// Frost on a search field (the owner did not like cracks: frost as it grows on a cold window pane): a pale icy sheet from each end and
/// fern-like frost that branches in from the corners, fine and soft, fading as it divides. Put it as a child of the field (which must be
/// `relative()`); it takes no clicks. `radius`: the field's corner radius.
pub fn frost(radius: f32, dark: bool) -> AnyElement {
    let ice = if dark { hsla(198. / 360., 0.45, 0.86, 0.16) } else { hsla(200. / 360., 0.55, 0.97, 0.70) };
    let sheet = |angle: f32| div().absolute().inset_0().rounded(px(radius)).bg(linear_gradient(angle, linear_color_stop(ice, 0.0), linear_color_stop(ice.opacity(0.0), 0.34)));
    let line = if dark { hsla(195. / 360., 0.45, 0.93, 1.0) } else { hsla(206. / 360., 0.40, 0.55, 1.0) };
    let strength = if dark { 0.50 } else { 0.42 };
    div()
        .absolute()
        .inset_0()
        .child(sheet(90.))
        .child(sheet(270.))
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    let (ox, oy) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
                    let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
                    for (stroke_pts, depth, from_right) in ferns(w, h) {
                        let pts: Vec<Point<Pixels>> = stroke_pts
                            .iter()
                            .map(|q| {
                                let x = if from_right { w - q.0 * h } else { q.0 * h };
                                point(px(ox + x), px(oy + q.1 * h))
                            })
                            .collect();
                        if let Some(path) = stroke(&pts, if depth == 0 { 0.75 } else { 0.55 }) {
                            window.paint_path(path, line.opacity(strength * [1.0, 0.72, 0.5][depth.min(2)]));
                        }
                    }
                },
            )
            .absolute()
            .inset_0(),
        )
        .into_any_element()
}

/// The frost's strokes: points in units of the field's height (x from the end it grows from, y from the top), how deep in the
/// branching each is (0 the stem), and whether it grows from the right end. Two ferns at each end (one at a short field), from the
/// corners inwards; measured in the height, so a wider field keeps the same frost at its ends.
fn ferns(w: f32, h: f32) -> Vec<(Vec<(f32, f32)>, usize, bool)> {
    if h <= 0.0 {
        return Vec::new();
    }
    let mut out = Vec::new();
    // (seed: corner, direction in degrees (0 = inwards along the field, positive = downwards), length)
    let left: [((f32, f32), f32, f32); 2] = [((0.30, 0.86), -32.0, 1.25), ((0.34, 0.12), 38.0, 0.95)];
    let right: [((f32, f32), f32, f32); 2] = [((0.32, 0.14), 30.0, 1.10), ((0.28, 0.88), -36.0, 0.80)];
    let short = w < 3.2 * h;
    for (i, &(at, dir, len)) in left.iter().enumerate() {
        if short && i > 0 {
            break;
        }
        grow(at, dir, if short { len * 0.6 } else { len }, 0, i as u32 * 7 + 1, false, &mut out);
    }
    if w > 4.0 * h {
        for (i, &(at, dir, len)) in right.iter().enumerate() {
            grow(at, dir, len, 0, i as u32 * 7 + 4, true, &mut out);
        }
    }
    out
}

/// One stem of frost from `at` towards `dir` (degrees), `len` long, bending a little as it goes, with side branches at both hands that
/// are shorter and branch once more themselves.
fn grow(at: (f32, f32), dir: f32, len: f32, depth: usize, seed: u32, from_right: bool, out: &mut Vec<(Vec<(f32, f32)>, usize, bool)>) {
    let steps = 7;
    let step = len / steps as f32;
    let mut pts = vec![at];
    let (mut x, mut y, mut a) = (at.0, at.1, dir);
    for k in 1..=steps {
        // a gentle wander, the same every time (seeded): frost is never quite straight
        a += 6.0 * ((seed as f32 * 1.7 + k as f32 * 2.3).sin());
        let r = a.to_radians();
        x += r.cos() * step;
        y += r.sin() * step;
        pts.push((x, y.clamp(0.06, 0.94)));
        if depth < 2 && k >= 2 && k < steps {
            let side_len = len * if depth == 0 { 0.36 } else { 0.30 } * (1.0 - k as f32 / (steps as f32 + 2.0));
            let hand = if k % 2 == 0 { 1.0 } else { -1.0 };
            grow((x, y.clamp(0.06, 0.94)), a + hand * 58.0, side_len, depth + 1, seed + k as u32 * 3, from_right, out);
        }
    }
    out.push((pts, depth, from_right));
}

#[cfg(test)]
mod tests {
    use super::{Season, snow_outline};

    #[test]
    fn a_season_holds_from_its_first_day_to_its_last() {
        let s = Season { first: (2026, 12, 10), last: (2027, 1, 7) };
        let d = |y, m, d| chrono::NaiveDate::from_ymd_opt(y, m, d).unwrap();
        assert!(!s.holds(d(2026, 12, 9)));
        assert!(s.holds(d(2026, 12, 10)));
        assert!(s.holds(d(2026, 12, 31)));
        assert!(s.holds(d(2027, 1, 7)));
        assert!(!s.holds(d(2027, 1, 8)));
        // a copy that is never updated: next winter stays plain until an update sets the next season
        assert!(!s.holds(d(2027, 12, 20)));
        assert!(!Season { first: (2026, 2, 30), last: (2027, 1, 7) }.holds(d(2026, 12, 20)), "a day that does not exist holds nothing");
    }

    #[test]
    fn the_snow_stays_inside_the_glass_and_is_thin() {
        for (w, h, r) in [(600.0, 72.0, 24.0), (300.0, 48.0, 16.0), (40.0, 48.0, 24.0), (900.0, 36.0, 0.0)] {
            let (top, bottom) = snow_outline(w, h, r).expect("a cap");
            assert_eq!(top.len(), bottom.len());
            for (t, b) in top.iter().zip(&bottom) {
                assert!(t.0 >= -0.01 && t.0 <= w + 0.01 && t.1 >= -0.01, "{t:?} outside a {w}x{h} glass");
                assert!(b.1 >= t.1 - 0.01, "the snow's bottom is below its top");
                // (measured from its own top: on the corners the top itself is a little way down the glass's side)
                assert!(((b.0 - t.0).powi(2) + (b.1 - t.1).powi(2)).sqrt() <= 8.0, "never deeper than a few px ({t:?} -> {b:?} on {w}x{h})");
                assert!(b.0 >= -0.01 && b.0 <= w + 0.01);
            }
        }
        assert!(snow_outline(10.0, 48.0, 8.0).is_none(), "a sliver carries none");
    }

    #[test]
    fn a_widening_island_keeps_its_snow_pattern_around_the_centre() {
        let depth_at_centre = |w: f32| {
            let (top, bottom) = snow_outline(w, 72.0, 24.0).unwrap();
            let i = top.iter().position(|p| (p.0 - w / 2.0).abs() < 1.01).unwrap();
            bottom[i].1 - top[i].1
        };
        assert!((depth_at_centre(600.0) - depth_at_centre(640.0)).abs() < 0.05);
    }
}
