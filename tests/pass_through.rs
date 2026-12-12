//! `pass_through: true` on a container: it and every descendant default to
//! `block_interactions: false`, so presses, hover-blocking and wheels pass
//! to whatever is under the document. A descendant that says
//! `block_interactions: true` blocks again, `pass_through: false` ends the
//! inheritance for a subtree, and a Portal's content does not inherit.
//!
//! Every fixture is paired with the same tree without `pass_through`, which
//! must block, so a pass-through that did nothing fails.

use masque::runtime::config::RuntimeConfig;
use masque::widget::event::Event;
use masque::widget::point::Point;
use masque::widget::vocabulary::{scan_source, Kind};
use masque::Masque;

const W: f32 = 800.0;
const H: f32 = 600.0;

fn mounted(src: &str) -> Masque {
    let mut o = Masque::from_source(src, RuntimeConfig::default()).expect("the document mounts");
    for _ in 0..3 {
        o.frame(W, H, 1.0 / 60.0).expect("frame");
    }
    o
}

/// Whether a press at `(x, y)` is claimed by the document, by both of the
/// questions a host asks: the dispatch, and the hover chain.
fn claims(o: &mut Masque, x: f32, y: f32) -> (bool, bool) {
    let ui = o.get_ui_mut();
    ui.call_event(&Event::with_point(
        "mouse_move".to_string(),
        Point::new(x, y),
    ));
    let hovered = ui.hovered_blocks();
    let pressed = ui.call_event(&Event::with_point(
        "mouse_down".to_string(),
        Point::new(x, y),
    ));
    ui.call_event(&Event::with_point("mouse_up".to_string(), Point::new(x, y)));
    (pressed, hovered)
}

/// A HUD-shaped tree: a full-screen column of nested boxes with no
/// listeners, one of them explicitly blocking, one ending the inheritance.
fn hud(pass: &str) -> String {
    format!(
        r#"
let main = fn () {{
  Flex {{ {pass} style: {{ width: "grow", height: "grow", direction: "column" }}, children: [
    Flex {{ style: {{ width: "grow", height: 100 }}, children: [
      Flex {{ style: {{ width: 200, height: 50 }} }},
    ] }},
    Flex {{ block_interactions: true, style: {{ width: "grow", height: 100 }} }},
    Flex {{ pass_through: false, style: {{ width: "grow", height: 100 }} }},
  ] }}
}};"#
    )
}

#[test]
fn a_pass_through_container_and_its_descendants_take_no_press() {
    let mut o = mounted(&hud("pass_through: true,"));
    assert_eq!(claims(&mut o, 50.0, 25.0), (false, false), "a nested box");
    assert_eq!(
        claims(&mut o, 50.0, 500.0),
        (false, false),
        "the container itself"
    );

    let mut plain = mounted(&hud(""));
    assert_eq!(
        claims(&mut plain, 50.0, 25.0),
        (true, true),
        "without it, the same box blocks"
    );
    assert_eq!(claims(&mut plain, 50.0, 500.0), (true, true));
}

#[test]
fn a_descendant_that_says_block_interactions_blocks_again() {
    let mut o = mounted(&hud("pass_through: true,"));
    assert_eq!(claims(&mut o, 50.0, 150.0), (true, true));
}

#[test]
fn pass_through_false_ends_the_inheritance_for_its_subtree() {
    let mut o = mounted(&hud("pass_through: true,"));
    assert_eq!(claims(&mut o, 50.0, 250.0), (true, true));
}

/// A listener still takes its press under pass-through, as it does under
/// `block_interactions: false`: the flag is about boxes that do nothing.
#[test]
fn a_listener_under_pass_through_still_takes_its_press() {
    let src = r#"
events { press() };
let main = fn () {
  Flex { pass_through: true, style: { width: "grow", height: "grow" }, children: [
    Flex { mouse_down: fn () { event("press"); }, style: { width: 100, height: 100 } },
  ] }
};"#;
    let mut o = Masque::from_source(
        src,
        RuntimeConfig::new()
            .with_event_handler("press", |_| Ok(masque::runtime::value::Value::Void)),
    )
    .expect("mounts");
    o.frame(W, H, 1.0 / 60.0).expect("frame");
    assert_eq!(claims(&mut o, 50.0, 50.0), (true, true), "the chip");
    assert_eq!(claims(&mut o, 300.0, 300.0), (false, false), "beside it");
}

/// A Presence passes it on: the HUD's outermost containers are stacking
/// Presences.
#[test]
fn a_presence_hands_pass_through_to_what_it_swaps() {
    for (pass, expected) in [("pass_through: true,", false), ("", true)] {
        let src = format!(
            r#"
let main = fn () {{
  Presence {{ key: "hud", {pass} stack: true, style: {{ width: "grow", height: "grow" }}, children: [
    Flex {{ style: {{ width: "grow", height: "grow" }} }},
  ] }}
}};"#
        );
        let mut o = mounted(&src);
        assert_eq!(claims(&mut o, 50.0, 50.0).0, expected, "{pass:?}");
    }
}

/// A Portal's content is seated in a layer of its own and does not inherit
/// the pass-through of the container it is declared in: a dialog opened
/// from a click-through HUD still takes its clicks.
#[test]
fn a_portals_content_does_not_inherit() {
    let src = r#"
let main = fn () {
  Flex { pass_through: true, style: { width: "grow", height: "grow" }, children: [
    Flex { key: "beside", style: { width: 10, height: 10 } },
    Portal { open: true, children: [
      Flex { key: "dialog", style: { width: "grow", height: "grow" } },
    ] },
  ] }
};"#;
    let o = mounted(src);
    let blocks = |key: &str| {
        fn find(node: &masque::widget::WidgetRef, key: &str) -> Option<masque::widget::WidgetRef> {
            let children = {
                let g = node.lock().unwrap();
                if g.key() == Some(key) {
                    return Some(node.clone());
                }
                g.get_children()
            };
            children.iter().find_map(|c| find(c, key))
        }
        let node = find(&o.get_ui().root, key).unwrap_or_else(|| panic!("no {key}"));
        let g = node.lock().unwrap();
        g.blocks_interactions()
    };
    assert!(!blocks("beside"), "the HUD's own box passes");
    assert!(blocks("dialog"), "the dialog's box blocks");
}

#[test]
fn the_vocabulary_knows_pass_through_as_a_property() {
    let clean = scan_source(
        "doc.masque",
        r#"let main = fn () { Presence { pass_through: true, children: [
             Flex { pass_through: false }, Grid { pass_through: true } ] } };"#,
    );
    assert!(clean.is_empty(), "{clean:#?}");
    let misplaced = scan_source(
        "doc.masque",
        r#"let main = fn () { Flex { style: { pass_through: true } } };"#,
    );
    assert_eq!(misplaced.len(), 1, "{misplaced:#?}");
    assert_eq!(misplaced[0].kind, Kind::Misplaced);
}
