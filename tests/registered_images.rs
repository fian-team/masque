//! Host-registered images: pixels the host hands over by key, drawn by
//! `Image { path: key }` exactly as a file at that path would be. The
//! case being served is a platform avatar — bytes in memory, never a
//! file — arriving some frames after the document first named it.

use std::collections::HashMap;

use masque::runtime::config::RuntimeConfig;
use masque::skia::SkiaEnv;
use masque::widget::image::{ImageCache, RegisterImageError};
use masque::Masque;

const W: f32 = 200.0;
const H: f32 = 100.0;

const DOC: &str = r#"
let main = fn () {
  Flex {
    style: { width: "grow", height: "grow" },
    children: [ Image { path: "steam:42", width: 20, height: 20 } ],
  }
};
main()
"#;

fn mounted() -> Masque {
    let config = RuntimeConfig::new().with_host_state(HashMap::new());
    let mut o = Masque::from_source(DOC, config).expect("the document mounts");
    o.frame(W, H, 1.0 / 60.0).expect("frame");
    o
}

/// The `(r, g, b)` at `(x, y)` of the document painted over white.
fn painted(o: &mut Masque, x: i32, y: i32) -> (u8, u8, u8) {
    let surface =
        masque::skia_safe::surfaces::raster_n32_premul((W as i32, H as i32)).expect("surface");
    let mut env = SkiaEnv::new_with_dpi_scale(surface, 1.0);
    env.surface.canvas().clear(masque::skia_safe::Color::WHITE);
    masque::widget::Surface::draw(&mut env, o.get_ui_mut());
    let info = env.surface.image_info();
    let mut px = vec![0u8; (info.width() * info.height() * 4) as usize];
    assert!(env.surface.read_pixels(&info, &mut px, (info.width() * 4) as usize, (0, 0)));
    let i = ((y * info.width() + x) * 4) as usize;
    (px[i + 2], px[i + 1], px[i])
}

fn solid(w: u32, h: u32, rgba: [u8; 4]) -> Vec<u8> {
    rgba.iter().copied().cycle().take((w * h * 4) as usize).collect()
}

#[test]
fn an_unknown_key_draws_nothing_and_a_registered_one_draws_its_pixels() {
    let mut o = mounted();
    assert_eq!(painted(&mut o, 10, 10), (255, 255, 255), "nothing registered yet");
    o.register_image("steam:42", 4, 4, &solid(4, 4, [255, 0, 0, 255])).unwrap();
    assert!(o.get_ui().needs_repaint(), "registering asks for the frame that shows it");
    let (r, g, b) = painted(&mut o, 10, 10);
    assert!(r > 200 && g < 60 && b < 60, "red expected, got {:?}", (r, g, b));
    // Outside the 20×20 box the page is untouched.
    assert_eq!(painted(&mut o, 40, 40), (255, 255, 255));
}

#[test]
fn a_second_registration_replaces_the_first_and_unregistering_clears_it() {
    let mut o = mounted();
    o.register_image("steam:42", 2, 2, &solid(2, 2, [255, 0, 0, 255])).unwrap();
    o.register_image("steam:42", 2, 2, &solid(2, 2, [0, 0, 255, 255])).unwrap();
    let (r, _, b) = painted(&mut o, 10, 10);
    assert!(b > 200 && r < 60, "the later pixels win");
    assert!(o.unregister_image("steam:42"));
    assert!(!o.has_registered_image("steam:42"));
    assert_eq!(painted(&mut o, 10, 10), (255, 255, 255));
}

/// Straight alpha, as platforms hand it out: a half-transparent black
/// over white is mid grey, not black (which is what reading it as
/// premultiplied would draw).
#[test]
fn registered_pixels_are_straight_alpha() {
    let mut o = mounted();
    o.register_image("steam:42", 2, 2, &solid(2, 2, [0, 0, 0, 128])).unwrap();
    let (r, g, b) = painted(&mut o, 10, 10);
    assert!((90..=200).contains(&r) && r == g && g == b, "grey expected, got {:?}", (r, g, b));
}

#[test]
fn a_registered_image_survives_a_new_root() {
    let mut o = mounted();
    o.register_image("steam:42", 2, 2, &solid(2, 2, [255, 0, 0, 255])).unwrap();
    o.set_image_root("/nonexistent");
    let (r, g, _) = painted(&mut o, 10, 10);
    assert!(r > 200 && g < 60);
}

#[test]
fn a_registered_image_survives_a_recompile() {
    let mut o = mounted();
    o.register_image("steam:42", 2, 2, &solid(2, 2, [255, 0, 0, 255])).unwrap();
    o.recompile_from_source(DOC).expect("recompiles");
    o.frame(W, H, 1.0 / 60.0).expect("frame");
    let (r, g, _) = painted(&mut o, 10, 10);
    assert!(r > 200 && g < 60, "the fresh UI's cache was handed the image");
}

#[test]
fn a_buffer_that_does_not_fit_its_size_is_refused() {
    let mut cache = ImageCache::new();
    assert_eq!(
        cache.register_rgba("k", 2, 2, &[0; 15]),
        Err(RegisterImageError::WrongLength { expected: 16, got: 15 })
    );
    assert_eq!(cache.register_rgba("k", 0, 2, &[]), Err(RegisterImageError::Empty));
    assert!(!cache.is_registered("k"));
    cache.register_rgba("k", 1, 1, &[1, 2, 3, 4]).unwrap();
    assert!(cache.is_registered("k") && cache.get("k").is_some());
}
