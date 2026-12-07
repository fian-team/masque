//! OpenType features reach the shaper: from the runtime's defaults, from a
//! text's own `font_features`, and the second over the first by tag.
//!
//! Measured with `web/fonts/Geist-400.ttf`, whose figures are proportional
//! by default and tabular under `tnum`: "1111" and "0000" differ in width
//! until `tnum` makes every figure one width.

use masque::widget::style::{FontFeature, TextStyle};
use masque::widget::text_layout::{measure, TextDefaults};
use skia_safe::textlayout::{FontCollection, TypefaceFontProvider};

fn geist() -> FontCollection {
    let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/web/fonts/Geist-400.ttf"))
        .expect("the bundled Geist");
    let typeface = skia_safe::FontMgr::new()
        .new_from_data(&bytes, None)
        .expect("valid font");
    let mut provider = TypefaceFontProvider::new();
    provider.register_typeface(typeface, Some("Geist"));
    let mut fc = FontCollection::new();
    fc.set_asset_font_manager(Some(provider.into()));
    fc
}

fn style(own: &[(&str, i32)]) -> TextStyle {
    TextStyle {
        size: 40.0,
        font: Some("Geist".to_string()),
        font_features: own.iter().map(|(t, v)| (t.to_string(), *v)).collect(),
        ..TextStyle::default()
    }
}

/// How much wider "0000" is than "1111".
fn figure_spread(fc: &FontCollection, defaults: &[FontFeature], own: &[(&str, i32)]) -> f32 {
    let d = TextDefaults { font: None, features: defaults };
    let s = style(own);
    let w = |t: &str| measure(Some(fc), d, &s, t, f32::INFINITY).intrinsic_width;
    (w("0000") - w("1111")).abs()
}

fn tnum(on: i32) -> Vec<FontFeature> {
    vec![("tnum".to_string(), on)]
}

#[test]
fn the_fixture_has_proportional_figures() {
    assert!(figure_spread(&geist(), &[], &[]) > 4.0, "the test font's figures are already tabular");
}

#[test]
fn a_texts_own_feature_reaches_the_shaper() {
    assert!(figure_spread(&geist(), &[], &[("tnum", 1)]) < 0.5);
}

#[test]
fn a_default_feature_reaches_every_text() {
    assert!(figure_spread(&geist(), &tnum(1), &[]) < 0.5);
}

#[test]
fn a_texts_own_value_replaces_the_defaults_for_that_tag() {
    assert!(figure_spread(&geist(), &tnum(1), &[("tnum", 0)]) > 4.0);
}

#[test]
fn strict_vocabulary_knows_the_key() {
    let source = r#"
let main = fn () {
    Text { text: "x", style: { font_features: { tnum: 1 } } }
};
"#;
    assert!(masque::widget::vocabulary::scan_source("t.masque", source).is_empty());
}
