//! `spans` on a Text: inline runs laid as one paragraph, each in its own
//! colour and all in the text style's geometry. The pixel test drives a
//! real `SkiaEnv` over an offscreen raster surface, because what a span
//! promises is which glyphs carry its colour.

use masque::runtime::config::RuntimeConfig;
use masque::skia::SkiaEnv;
use masque::widget::style::Color;
use masque::widget::text_widget::{TextSpan, TextWidget};
use masque::widget::vocabulary::scan_source;
use masque::widget::{RenderContext, WidgetRef};
use masque::Masque;

fn find_text(node: &WidgetRef) -> Option<WidgetRef> {
    let children = {
        let g = node.lock().unwrap();
        if g.downcast_ref::<TextWidget>().is_some() {
            return Some(node.clone());
        }
        g.get_children()
    };
    children.iter().find_map(find_text)
}

/// The spans, the text and the laid-out width of the first Text in `src`.
fn built(src: &str) -> (Vec<TextSpan>, String, f32) {
    let mut o = Masque::from_source(src, RuntimeConfig::default()).expect("from_source");
    o.frame(800.0, 300.0, 1.0 / 60.0).expect("frame");
    let text = find_text(&o.get_ui().root).expect("a Text in the tree");
    let g = text.lock().unwrap();
    let t = g.downcast_ref::<TextWidget>().unwrap();
    (t.spans.clone(), t.text.clone(), t.layout.as_ref().map(|r| r.width).unwrap_or(0.0))
}

const TWO_SPANS: &str = r#"let main = fn () { Text {
    spans: [
      { text: "MMMM", color: { r: 220, g: 0, b: 0, a: 255 } },
      { text: "MMMM", color: { r: 0, g: 0, b: 220, a: 255 } },
    ],
    style: { size: 40 },
} };"#;

/// The document's spans reach the widget, and its text is their text
/// joined, measured as one paragraph: the same box as the joined text in
/// one colour.
#[test]
fn a_texts_spans_are_its_paragraph() {
    let (spans, text, width) = built(TWO_SPANS);
    assert_eq!(
        spans,
        [
            TextSpan { text: "MMMM".into(), color: Some(Color::new(220, 0, 0, 255)) },
            TextSpan { text: "MMMM".into(), color: Some(Color::new(0, 0, 220, 255)) },
        ]
    );
    assert_eq!(text, "MMMMMMMM");
    let (_, _, plain) = built(r#"let main = fn () { Text { text: "MMMMMMMM", style: { size: 40 } } };"#);
    assert!((width - plain).abs() < 0.5, "spans {width} against one run {plain}");
}

/// A span with no colour takes the style's, and a Text with spans needs no
/// `text`.
#[test]
fn a_span_without_a_colour_is_the_styles() {
    let (spans, text, _) = built(
        r#"let main = fn () { Text { spans: [{ text: "a" }, { text: "b" }], style: { size: 12 } } };"#,
    );
    assert_eq!(spans[0].color, None);
    assert_eq!(text, "ab");
}

/// The vocabulary knows `spans`, so a debug build does not refuse it.
#[test]
fn the_vocabulary_accepts_spans() {
    let found = scan_source("fixture.masque", TWO_SPANS);
    assert!(found.is_empty(), "{:?}", found.iter().map(|v| &v.path).collect::<Vec<_>>());
}

/// **Each span's colour lands in its own run**: the first four glyphs are
/// red and not blue, the last four blue and not red.
#[test]
fn a_two_span_paragraph_paints_each_span_in_its_colour() {
    let (spans, _, _) = built(TWO_SPANS);
    let surface = masque::skia_safe::surfaces::raster_n32_premul((400, 80)).expect("raster surface");
    let mut env = SkiaEnv::new_with_dpi_scale(surface, 1.0);
    env.surface.canvas().clear(masque::skia_safe::Color::WHITE);
    let style = masque::widget::style::TextStyle::builder().size(40.0).color(Color::new(0, 0, 0, 255)).build();
    env.draw_spans(&spans, &style, 0.0, 0.0, 400.0);
    let info = env.surface.image_info();
    let mut px = vec![0u8; (info.width() * info.height() * 4) as usize];
    assert!(env.surface.read_pixels(&info, &mut px, (info.width() * 4) as usize, (0, 0)));
    // `(b, g, r, a)` as the raster stores it.
    let rgb = |x: i32, y: i32| {
        let i = ((y * info.width() + x) * 4) as usize;
        (px[i + 2], px[i + 1], px[i])
    };
    let red = |c: (u8, u8, u8)| c.0 > 150 && c.1 < 80 && c.2 < 80;
    let blue = |c: (u8, u8, u8)| c.2 > 150 && c.0 < 80 && c.1 < 80;
    // Where the painted columns are: the ink's extent, split at its middle,
    // which is the run boundary for two runs of the same four glyphs.
    let inked: Vec<i32> = (0..400).filter(|x| (0..80).any(|y| rgb(*x, y) != (255, 255, 255))).collect();
    let (first, last) = (*inked.first().expect("ink"), *inked.last().unwrap());
    let middle = (first + last) / 2;
    let count = |x0: i32, x1: i32, f: &dyn Fn((u8, u8, u8)) -> bool| {
        (x0..x1).flat_map(|x| (0..80).map(move |y| (x, y))).filter(|(x, y)| f(rgb(*x, *y))).count()
    };
    assert!(count(first, middle - 2, &red) > 50, "the first run is red");
    assert_eq!(count(first, middle - 2, &blue), 0, "blue in the first run");
    assert!(count(middle + 2, last + 1, &blue) > 50, "the second run is blue");
    assert_eq!(count(middle + 2, last + 1, &red), 0, "red in the second run");
}
