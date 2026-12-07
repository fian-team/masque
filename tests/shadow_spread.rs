//! A box shadow's `spread` grows its silhouette on every side, CSS's
//! `box-shadow: 0 0 0 <n>px`: with no blur and no offset it is a solid ring
//! round the box, which is a chosen card's and a focused field's glow. A
//! shadow without one draws nothing past the box.

use masque::skia::SkiaEnv;
use masque::widget::style::{Color, Corners, Shadow};
use masque::widget::RenderContext;

/// Draw a 40 × 20 box's shadow at (20, 20) on white, and read whether the
/// pixel `(x, y)` was painted.
fn painted_at(shadow: Shadow, corners: Corners, x: i32, y: i32) -> bool {
    let surface = masque::skia_safe::surfaces::raster_n32_premul((80, 60)).expect("raster surface");
    let mut env = SkiaEnv::new_with_dpi_scale(surface, 1.0);
    env.surface.canvas().clear(masque::skia_safe::Color::WHITE);
    env.draw_shadow(20.0, 20.0, 40.0, 20.0, &corners, &shadow);
    let info = env.surface.image_info();
    let mut px = vec![0u8; (info.width() * info.height() * 4) as usize];
    assert!(env.surface.read_pixels(&info, &mut px, (info.width() * 4) as usize, (0, 0)));
    px[((y * info.width() + x) * 4) as usize] < 128
}

fn ring(spread: f32) -> Shadow {
    Shadow { color: Color::new(0, 0, 0, 255), spread, ..Default::default() }
}

#[test]
fn a_spread_draws_a_ring_past_every_edge() {
    let sharp = Corners::identity();
    for (x, y) in [(18, 30), (61, 30), (40, 18), (40, 41)] {
        assert!(painted_at(ring(3.0), sharp, x, y), "nothing past the box at ({x}, {y})");
    }
    assert!(!painted_at(ring(3.0), sharp, 15, 30), "the ring reached past its spread");
}

#[test]
fn without_a_spread_nothing_is_drawn_past_the_box() {
    assert!(!ring(0.0).is_active(), "an all-zero shadow is a no-op");
    assert!(!painted_at(ring(0.0), Corners::identity(), 18, 30));
}

/// A round corner grows with the spread rather than keeping the box's
/// radius, so the ring keeps one width round the bend. With radius 6 and
/// spread 3, (19, 19) is inside a silhouette whose corner stayed at 6
/// (centre (23, 23), 5.7 away) and outside one grown to 9 (centre
/// (26, 26), 9.9 away); a sharp corner paints it.
#[test]
fn a_round_corner_grows_with_the_spread() {
    assert!(painted_at(ring(3.0), Corners::identity(), 19, 19), "a sharp corner stays sharp");
    assert!(!painted_at(ring(3.0), Corners::all_round(6.0), 19, 19), "the corner kept the box's radius");
}
