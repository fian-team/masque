//! Light on a surface, and a surface that answers the pointer:
//!
//! - gradients (`background_gradient:`, `border: { gradient }`) in CSS's
//!   three kinds and CSS's conventions, a conic edge that can spin;
//! - `shadow:` as a list of layers, a negative spread, and a `shadow`
//!   transition that fades a layer present at only one end in place;
//! - `tilt:` — a box that turns toward the pointer in perspective, on
//!   `transform`'s new `rotate_x` / `rotate_y` / `perspective`;
//! - `cycle:` — a widget that breathes toward a peak and back, forever;
//! - `backdrop_filter: { saturate }` and the `medium` weight.

use std::collections::HashMap;

use masque::runtime::config::RuntimeConfig;
use masque::skia::SkiaEnv;
use masque::widget::event::Event;
use masque::widget::flex_widget::FlexWidget;
use masque::widget::point::Point;
use masque::widget::style::{
    BackdropFilter, Border, BorderSide, BorderStyle, Color, Corners, Gradient, GradientKind,
    GradientStop, Transform,
};
use masque::widget::vocabulary::scan_source;
use masque::widget::{RenderContext, Widget, WidgetRef};
use masque::Masque;

const W: f32 = 800.0;
const H: f32 = 600.0;
const DT: f32 = 1.0 / 60.0;

fn find_keyed(node: &WidgetRef, key: &str) -> Option<WidgetRef> {
    let children = {
        let g = node.lock().unwrap();
        if g.key() == Some(key) {
            return Some(node.clone());
        }
        g.get_children()
    };
    children.iter().find_map(|c| find_keyed(c, key))
}

fn mounted(src: &str) -> Masque {
    let config = RuntimeConfig::new().with_host_state(HashMap::new());
    let mut o = Masque::from_source(src, config).expect("the document mounts");
    frames(&mut o, 3);
    o
}

fn frames(o: &mut Masque, n: usize) {
    for _ in 0..n {
        o.frame(W, H, DT).expect("frame");
    }
}

fn hover(o: &mut Masque, x: f32, y: f32) {
    o.get_ui_mut()
        .call_event(&Event::with_point("mouse_move".to_string(), Point::new(x, y)));
}

fn with_card<R>(o: &Masque, f: impl FnOnce(&FlexWidget) -> R) -> R {
    let card = find_keyed(&o.get_ui().root, "card").expect("the card");
    let g = card.lock().unwrap();
    f(g.downcast_ref::<FlexWidget>().expect("a Flex"))
}

// ── tilt ────────────────────────────────────────────────────────────

const TILTED: &str = r#"
Flex {
  style: { width: "grow", height: "grow" },
  children: [
    Flex {
      key: "card",
      style: { width: 200, height: 100, tilt: { angle: 4 } },
    },
  ],
}
"#;

/// With the pointer at the card's right edge, mid-height, the card turns
/// about `y` so its right side recedes, by the full angle, seen through
/// the default perspective; about `x` it stays level. Once the pointer
/// leaves, it eases back to level and stops costing a transform.
#[test]
fn a_tilt_turns_the_side_under_the_pointer_away_and_settles_level() {
    let mut o = mounted(TILTED);
    assert!(with_card(&o, |c| c.render_effects()).is_none(), "level at rest");

    hover(&mut o, 199.0, 50.0);
    frames(&mut o, 90);
    let t = with_card(&o, |c| c.render_effects()).expect("tilted").transform;
    assert!((t.rotate_y - 4.0).abs() < 0.1, "rotate_y {}", t.rotate_y);
    assert!(t.rotate_x.abs() < 0.1, "rotate_x {}", t.rotate_x);
    assert_eq!(t.perspective, 1000.0);

    // Top edge: the top recedes, which is a positive turn about x.
    hover(&mut o, 100.0, 0.0);
    frames(&mut o, 90);
    let t = with_card(&o, |c| c.render_effects()).expect("tilted").transform;
    assert!((t.rotate_x - 4.0).abs() < 0.1, "rotate_x {}", t.rotate_x);

    hover(&mut o, 600.0, 500.0);
    frames(&mut o, 180);
    assert!(with_card(&o, |c| c.render_effects()).is_none(), "level again");
}

/// The tilt composes with whatever the hover's own transform says: a
/// card that rises on hover rises *and* turns.
#[test]
fn a_tilt_turns_on_top_of_a_hover_rise() {
    let mut o = mounted(
        r#"
Flex {
  style: { width: "grow", height: "grow" },
  children: [
    Flex {
      key: "card",
      style: {
        width: 200, height: 100, tilt: { angle: 4, perspective: 600 },
        transition: { transform: "spring" },
      },
      hover_style: { transform: { translate_y: -4, scale: 1.02 } },
    },
  ],
}
"#,
    );
    hover(&mut o, 1.0, 50.0);
    frames(&mut o, 120);
    let t = with_card(&o, |c| c.render_effects()).expect("lifted").transform;
    assert!((t.translate_y + 4.0).abs() < 0.05, "translate_y {}", t.translate_y);
    assert!((t.scale_x - 1.02).abs() < 0.001);
    assert!(t.rotate_y < -3.9, "left edge recedes: rotate_y {}", t.rotate_y);
    assert_eq!(t.perspective, 600.0);
}

// ── shadows ─────────────────────────────────────────────────────────

const LIFTED: &str = r#"
Flex {
  style: { width: "grow", height: "grow" },
  children: [
    Flex {
      key: "card",
      style: {
        width: 200, height: 100,
        shadow: [
          { color: { r: 0, g: 0, b: 0, a: 10 }, blur: 2, offset_y: 1 },
          { color: { r: 0, g: 0, b: 0, a: 40 }, blur: 40, offset_y: 16, spread: -16 },
        ],
        transition: { shadow: "spring" },
      },
      hover_style: {
        shadow: [
          { color: { r: 0, g: 0, b: 0, a: 10 }, blur: 2, offset_y: 1 },
          { color: { r: 0, g: 0, b: 0, a: 40 }, blur: 40, offset_y: 16, spread: -16 },
          { color: { r: 0, g: 0, b: 0, a: 46 }, blur: 18, offset_y: 8, spread: -6 },
        ],
      },
    },
  ],
}
"#;

/// A list is every layer, and a negative spread is kept as written.
#[test]
fn a_shadow_list_is_every_layer_and_keeps_a_negative_spread() {
    let o = mounted(LIFTED);
    let shadows = with_card(&o, |c| c.style.shadows.clone());
    assert_eq!(shadows.len(), 2);
    assert_eq!(shadows[1].spread, -16.0);
}

/// A hover that adds a layer fades it in where it will sit: its geometry
/// is the raise's from the first frame, only its ink moves. Leaving fades
/// it out the same way, and the stack ends as declared.
#[test]
fn a_layer_present_at_one_end_fades_in_place() {
    let mut o = mounted(LIFTED);
    hover(&mut o, 100.0, 50.0);
    frames(&mut o, 2);
    let raise = with_card(&o, |c| c.style.shadows.clone());
    assert_eq!(raise.len(), 3, "the raise joins the stack at once");
    assert_eq!(raise[2].offset_y, 8.0, "at its own offset, not grown from nothing");
    assert!(raise[2].color.a > 0 && raise[2].color.a < 46, "fading in: {}", raise[2].color.a);

    frames(&mut o, 120);
    assert_eq!(with_card(&o, |c| c.style.shadows[2].color.a), 46);

    hover(&mut o, 600.0, 500.0);
    frames(&mut o, 2);
    let leaving = with_card(&o, |c| c.style.shadows.clone());
    assert_eq!(leaving.len(), 3, "the raise fades rather than vanishing");
    assert!(leaving[2].color.a < 46);
    frames(&mut o, 120);
    assert_eq!(with_card(&o, |c| c.style.shadows.len()), 2, "back to the lift");
}

// ── cycle and spin ──────────────────────────────────────────────────

/// A cycle starts at the declared style, reaches its peak at half its
/// period and comes back by the end of it.
#[test]
fn a_cycle_breathes_to_its_peak_and_back() {
    let mut o = mounted(
        r#"
Flex {
  style: { width: "grow", height: "grow" },
  children: [
    Flex {
      key: "card",
      cycle: { period: 2, to: { opacity: 0.5, transform: { scale: 1.1 } } },
      style: { width: 200, height: 100 },
    },
  ],
}
"#,
    );
    // Three frames in from `mounted`; walk to the half-period.
    let to_half = (1.0 / DT) as usize - 3;
    frames(&mut o, to_half);
    let peak = with_card(&o, |c| c.render_effects()).expect("breathing");
    assert!((peak.opacity - 0.5).abs() < 0.01, "opacity {}", peak.opacity);
    assert!((peak.transform.scale_x - 1.1).abs() < 0.002);

    frames(&mut o, (1.0 / DT) as usize);
    let back = with_card(&o, |c| c.render_effects());
    assert!(
        back.map(|e| e.opacity > 0.99 && (e.transform.scale_x - 1.0).abs() < 0.002)
            .unwrap_or(true),
        "back at rest after a whole period"
    );
}

/// A spinning conic edge is the gradient turned by its share of a turn,
/// and its widget keeps the clock that turns it.
#[test]
fn a_spinning_edge_turns_with_its_clock() {
    let mut o = mounted(
        r#"
Flex {
  style: { width: "grow", height: "grow" },
  children: [
    Flex {
      key: "card",
      style: {
        width: 200, height: 100,
        border: {
          width: 1,
          gradient: {
            kind: "conic", angle: 290, spin: 4,
            stops: [
              { at: 0, color: { r: 67, g: 56, b: 160, a: 150 } },
              { at: 1, color: { r: 67, g: 56, b: 160, a: 150 } },
            ],
          },
        },
      },
    },
  ],
}
"#,
    );
    frames(&mut o, 57);
    let (clock, gradient) = with_card(&o, |c| (c.clock, c.style.border.gradient.clone()));
    assert!((clock - 1.0).abs() < 0.02, "clock {clock}");
    let turned = gradient.expect("an edge").at_time(1.0);
    match turned.kind {
        GradientKind::Conic { from, .. } => assert!((from - 20.0).abs() < 1e-3, "from {from}"),
        _ => panic!("still conic"),
    }
}

// ── pixels ──────────────────────────────────────────────────────────

fn env(w: i32, h: i32) -> SkiaEnv {
    let surface = masque::skia_safe::surfaces::raster_n32_premul((w, h)).expect("raster surface");
    let mut env = SkiaEnv::new_with_dpi_scale(surface, 1.0);
    env.surface.canvas().clear(masque::skia_safe::Color::WHITE);
    env
}

fn pixels(env: &mut SkiaEnv) -> (Vec<u8>, i32) {
    let info = env.surface.image_info();
    let mut px = vec![0u8; (info.width() * info.height() * 4) as usize];
    assert!(env.surface.read_pixels(&info, &mut px, (info.width() * 4) as usize, (0, 0)));
    (px, info.width())
}

/// `(b, g, r, a)` as the raster stores it, read back as `(r, g, b)`.
fn rgb(px: &[u8], width: i32, x: i32, y: i32) -> (u8, u8, u8) {
    let i = ((y * width + x) * 4) as usize;
    (px[i + 2], px[i + 1], px[i])
}

const BLACK: Color = Color { r: 0, g: 0, b: 0, a: 255 };

/// Turned about `y` with the right side receding, a square is drawn
/// shorter on its right than on its left: perspective, not a squash.
#[test]
fn a_turn_out_of_the_plane_foreshortens_the_receding_side() {
    let mut e = env(200, 200);
    let turn = Transform {
        rotate_y: 40.0,
        perspective: 300.0,
        ..Transform::IDENTITY
    };
    e.push_effects(1.0, &turn, 100.0, 100.0);
    e.fill_rect(50.0, 50.0, 100.0, 100.0, &BLACK);
    e.pop_effects();
    let (px, w) = pixels(&mut e);
    let painted_height = |x: i32| (0..200).filter(|y| rgb(&px, w, x, *y).0 < 128).count();
    let (mut left, mut right) = (None, None);
    for x in 0..200 {
        if painted_height(x) > 0 {
            left.get_or_insert(x);
            right = Some(x);
        }
    }
    let (left, right) = (left.unwrap(), right.unwrap());
    assert!(
        painted_height(left + 1) > painted_height(right - 1) + 10,
        "left {} vs right {}",
        painted_height(left + 1),
        painted_height(right - 1)
    );
}

fn red_to_blue() -> Vec<GradientStop> {
    vec![
        GradientStop { at: 0.0, color: Color::new(255, 0, 0, 255) },
        GradientStop { at: 0.5, color: Color::new(0, 0, 255, 255) },
        GradientStop { at: 1.0, color: Color::new(255, 0, 0, 255) },
    ]
}

/// A conic edge starts at twelve o'clock (CSS), not at three (Skia): with
/// `from: 0` its first stop is at the top of the box and its middle stop
/// at the bottom.
#[test]
fn a_conic_edge_starts_at_twelve_o_clock() {
    let mut e = env(120, 120);
    let mut border = Border::new(
        BorderSide::new(4.0, BLACK, BorderStyle::Solid),
        BorderSide::new(4.0, BLACK, BorderStyle::Solid),
        BorderSide::new(4.0, BLACK, BorderStyle::Solid),
        BorderSide::new(4.0, BLACK, BorderStyle::Solid),
    );
    border.gradient = Some(Gradient {
        kind: GradientKind::Conic { from: 0.0, center_x: 0.5, center_y: 0.5, spin: 0.0 },
        stops: red_to_blue(),
    });
    e.draw_border(&border, 10.0, 10.0, 100.0, 100.0, &Corners::identity());
    let (px, w) = pixels(&mut e);
    let top = rgb(&px, w, 60, 11);
    let bottom = rgb(&px, w, 60, 108);
    assert!(top.0 > 200 && top.2 < 60, "top {top:?}");
    assert!(bottom.2 > 200 && bottom.0 < 60, "bottom {bottom:?}");
}

/// A linear gradient's angle is CSS's: `90` runs left to right.
#[test]
fn a_linear_gradient_at_ninety_runs_left_to_right() {
    let mut e = env(120, 40);
    let g = Gradient {
        kind: GradientKind::Linear { angle: 90.0 },
        stops: vec![
            GradientStop { at: 0.0, color: BLACK },
            GradientStop { at: 1.0, color: Color::new(255, 255, 255, 255) },
        ],
    };
    e.fill_gradient(10.0, 10.0, 100.0, 20.0, &Corners::identity(), &g);
    let (px, w) = pixels(&mut e);
    assert!(rgb(&px, w, 12, 20).0 < 30, "dark on the left");
    assert!(rgb(&px, w, 107, 20).0 > 225, "light on the right");
}

/// A radial gradient is CSS's `closest-side`: full at the centre, its
/// last stop exactly at the box's nearest edges.
#[test]
fn a_radial_gradient_thins_to_its_last_stop_at_the_nearest_sides() {
    let mut e = env(220, 120);
    let g = Gradient {
        kind: GradientKind::Radial { center_x: 0.5, center_y: 0.5 },
        stops: vec![
            GradientStop { at: 0.0, color: BLACK },
            GradientStop { at: 1.0, color: Color::new(0, 0, 0, 0) },
        ],
    };
    e.fill_gradient(10.0, 10.0, 200.0, 100.0, &Corners::identity(), &g);
    let (px, w) = pixels(&mut e);
    assert!(rgb(&px, w, 110, 60).0 < 20, "solid at the centre");
    assert!(rgb(&px, w, 110, 11).0 > 245, "gone at the top edge");
    assert!(rgb(&px, w, 11, 60).0 > 245, "gone at the left edge");
}

/// **A corner larger than its box is fitted to it**, as CSS and Skia's
/// own rounded rect fit it: a pill's `corner_radius: 999` on a 100 × 30
/// box with an inner glow paints inside the box and nowhere else. The
/// glow strokes the corners path, which walked its arcs off the box
/// unscaled and drew lines across the screen.
#[test]
fn an_oversized_corner_is_fitted_to_its_box() {
    let mut e = env(200, 100);
    let glow = masque::widget::style::InnerGlow {
        color: BLACK,
        blur: 2.0,
        spread: 1.0,
        offset_x: 0.0,
        offset_y: 1.0,
    };
    e.draw_inner_glow(50.0, 35.0, 100.0, 30.0, &Corners::all_round(999.0), &glow);
    let (px, w) = pixels(&mut e);
    let mut inside = 0;
    for y in 0..100 {
        for x in 0..200 {
            let dark = rgb(&px, w, x, y).0 < 250;
            let in_box = (49..=151).contains(&x) && (34..=66).contains(&y);
            assert!(!dark || in_box, "painted outside the box at ({x}, {y})");
            inside += (dark && in_box) as usize;
        }
    }
    assert!(inside > 0, "and the glow is drawn");
}

/// `saturate: 0` behind a panel turns what is behind it grey.
#[test]
fn a_backdrop_that_desaturates_turns_what_is_behind_it_grey() {
    let mut e = env(60, 60);
    e.fill_rect(0.0, 0.0, 60.0, 60.0, &Color::new(220, 30, 30, 255));
    let filter = BackdropFilter { blur: 0.0, saturate: 0.0 };
    assert!(filter.is_active());
    e.push_backdrop_blur(10.0, 10.0, 40.0, 40.0, &Corners::identity(), &filter);
    e.pop_backdrop_blur();
    let (px, w) = pixels(&mut e);
    let (r, g, b) = rgb(&px, w, 30, 30);
    assert!(r.abs_diff(g) < 4 && g.abs_diff(b) < 4, "grey, got {:?}", (r, g, b));
    assert_eq!(rgb(&px, w, 2, 2).0, 220, "outside the panel untouched");
}

// ── vocabulary ──────────────────────────────────────────────────────

/// Every new key is known to the checker, down to a stop and a layer.
#[test]
fn the_vocabulary_knows_every_new_key() {
    let src = r#"
Flex {
  cycle: { period: 12, to: { opacity: 0.7, transform: { scale: 1.05 } } },
  style: {
    background_gradient: {
      kind: "radial", center: { x: 0.5, y: 0.5 },
      stops: [{ at: 0, color: { r: 0, g: 0, b: 0, a: 20 } }, { at: 1, color: { r: 0, g: 0, b: 0, a: 0 } }],
    },
    border: {
      width: 1,
      gradient: {
        kind: "conic", angle: 290, spin: 11,
        stops: [{ at: 0, color: { r: 1, g: 2, b: 3, a: 4 } }, { at: 1, color: { r: 1, g: 2, b: 3, a: 4 } }],
      },
    },
    shadow: [{ color: { r: 0, g: 0, b: 0, a: 10 }, blur: 2, spread: -1 }],
    tilt: { angle: 4, perspective: 1000 },
    transform: { rotate_x: 1, rotate_y: 2, perspective: 900 },
    backdrop_filter: { blur: 14, saturate: 1.3 },
    transition: { shadow: "spring", tilt: { stiffness: 300, damping: 30 } },
  },
  children: [Text { text: "x", style: { weight: "medium" } }],
}
"#;
    let violations = scan_source("ok.masque", src);
    assert!(violations.is_empty(), "{violations:#?}");
}

/// …and a slip inside one is still caught: a stop's misspelt key, a layer
/// of a list, an unknown kind.
#[test]
fn a_slip_inside_a_gradient_or_a_layer_is_caught() {
    let src = r#"
Flex {
  style: {
    border: { width: 1, gradient: { kind: "sweep", stops: [{ pos: 0, color: { r: 0, g: 0, b: 0, a: 0 } }] } },
    shadow: [{ color: { r: 0, g: 0, b: 0, a: 10 }, blurr: 2 }],
  },
}
"#;
    let found: Vec<String> = scan_source("bad.masque", src)
        .iter()
        .map(|v| v.found.clone())
        .collect();
    for slip in ["sweep", "pos", "blurr"] {
        assert!(found.iter().any(|f| f == slip), "{slip} not caught: {found:?}");
    }
}

// ── through the tree ────────────────────────────────────────────────

/// A gradient fill declared in a document reaches the canvas, on a box
/// that has nothing else to paint, placed out of the flow behind its
/// sibling with a negative offset and breathing: the title glow's shape.
#[test]
fn a_documents_gradient_paints_through_the_tree() {
    let src = r#"
let main = fn () {
  Flex {
    style: { width: "grow", height: "grow", main_alignment: "center", cross_alignment: "center" },
    children: [
      Flex {
        style: { width: "shrink", height: "shrink" },
        children: [
          Flex {
            key: "glow",
            cycle: { period: 12, to: { opacity: 0.7, transform: { scale: 1.05 } } },
            style: {
              width: 120, height: 80,
              position: { type: "absolute", x: 0 - 40, y: 0 - 30 },
              background_gradient: { kind: "radial", stops: [
                { at: 0, color: { r: 0, g: 0, b: 0, a: 255 } },
                { at: 1, color: { r: 0, g: 0, b: 0, a: 0 } },
              ] },
            },
          },
          Text { text: "Name", style: { size: 12, color: { r: 255, g: 255, b: 255, a: 255 } } },
        ],
      },
    ],
  }
};
main()
"#;
    let mut o = mounted(src);
    // Into the breath: a quarter period, then the peak.
    frames(&mut o, 180);
    let glow = find_keyed(&o.get_ui().root.clone(), "glow").expect("the glow is in the tree");
    let (gx, gy, gw, gh) = {
        let g = glow.lock().unwrap();
        let l = g.downcast_ref::<FlexWidget>().unwrap().layout.clone().expect("laid out");
        (l.x, l.y, l.width, l.height)
    };
    assert_eq!((gw, gh), (120.0, 80.0), "its own size");
    let mut e = env(W as i32, H as i32);
    masque::widget::Surface::draw(&mut e, o.get_ui_mut());
    let (px, w) = pixels(&mut e);
    // The canvas is white and the text is white: anything dark is the glow.
    let dark = px.chunks(4).filter(|p| p[0] < 128).count();
    assert!(dark > 400, "the glow painted {dark} dark pixels, at {:?}", (gx, gy));
}
