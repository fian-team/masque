//! Declared interaction states: `states: { hover, pressed, selected,
//! disabled, focused }` on a `Flex` (and `hover`, `selected`, `disabled` on
//! a `Text`), with the `selected:` and `disabled:` properties.
//!
//! Each fixture can disagree with the rule it checks: two states that set
//! the same key to different values, so the precedence order is what picks
//! the colour, and a widget beside it that declares nothing, so a state
//! that leaked onto everything fails.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use masque::runtime::config::RuntimeConfig;
use masque::runtime::value::Value;
use masque::widget::event::Event;
use masque::widget::flex_widget::FlexWidget;
use masque::widget::point::Point;
use masque::widget::style::Color;
use masque::widget::text_widget::TextWidget;
use masque::widget::vocabulary::scan_source;
use masque::widget::WidgetRef;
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

fn mounted(src: &str, state: &[(&str, Value)], presses: &Arc<AtomicUsize>) -> Masque {
    let counted = presses.clone();
    let config = RuntimeConfig::new()
        .with_host_state(
            state
                .iter()
                .map(|(k, v)| (k.to_string(), v.clone()))
                .collect::<HashMap<_, _>>(),
        )
        .with_event_handler("press", move |_| {
            counted.fetch_add(1, Ordering::SeqCst);
            Ok(Value::Boolean(true))
        });
    let mut o = Masque::from_source(src, config).expect("the document mounts");
    frames(&mut o, 3);
    o
}

fn frames(o: &mut Masque, n: usize) {
    for _ in 0..n {
        o.frame(W, H, DT).expect("frame");
    }
}

fn pointer(o: &mut Masque, name: &str, x: f32, y: f32) {
    o.get_ui_mut()
        .call_event(&Event::with_point(name.to_string(), Point::new(x, y)));
}

fn background(o: &Masque, key: &str) -> Option<Color> {
    let node = find_keyed(&o.get_ui().root, key).unwrap_or_else(|| panic!("no widget keyed {key}"));
    let g = node.lock().unwrap();
    g.downcast_ref::<FlexWidget>()
        .expect("a Flex")
        .style
        .background_color
        .clone()
}

const RED: Color = Color {
    r: 200,
    g: 0,
    b: 0,
    a: 255,
};
const GREEN: Color = Color {
    r: 0,
    g: 200,
    b: 0,
    a: 255,
};
const BLUE: Color = Color {
    r: 0,
    g: 0,
    b: 200,
    a: 255,
};
const GREY: Color = Color {
    r: 90,
    g: 90,
    b: 90,
    a: 255,
};
const GOLD: Color = Color {
    r: 200,
    g: 160,
    b: 0,
    a: 255,
};

/// A button at (0, 0)-(200, 40) declaring every state, and a plain box
/// below it that declares none. `selected` and `disabled` come from host
/// state so one document is every case.
const BUTTON: &str = r#"
host_state { chosen: bool, off: bool };
events { press() };
let main = fn () {
  Flex { style: { width: "grow", height: "grow", direction: "column" }, children: [
    Flex {
      key: "button",
      selected: chosen,
      disabled: off,
      mouse_down: fn () { event("press"); },
      style: { width: 200, height: 40, background_color: { r: 90, g: 90, b: 90, a: 255 } },
      states: {
        hover:    { background_color: { r: 0, g: 200, b: 0, a: 255 } },
        pressed:  { background_color: { r: 0, g: 0, b: 200, a: 255 } },
        selected: { background_color: { r: 200, g: 160, b: 0, a: 255 } },
        disabled: { background_color: { r: 200, g: 0, b: 0, a: 255 } },
      },
    },
    Flex { key: "plain", style: { width: 200, height: 40, background_color: { r: 90, g: 90, b: 90, a: 255 } } },
  ] }
};
"#;

fn button(chosen: bool, off: bool) -> (Masque, Arc<AtomicUsize>) {
    let presses = Arc::new(AtomicUsize::new(0));
    let o = mounted(
        BUTTON,
        &[
            ("chosen", Value::Boolean(chosen)),
            ("off", Value::Boolean(off)),
        ],
        &presses,
    );
    (o, presses)
}

#[test]
fn a_box_rests_in_its_style_and_hovers_into_its_hover_state() {
    let (mut o, _) = button(false, false);
    assert_eq!(background(&o, "button"), Some(GREY), "resting");
    pointer(&mut o, "mouse_move", 100.0, 20.0);
    frames(&mut o, 1);
    assert_eq!(background(&o, "button"), Some(GREEN), "hovered");
    assert_eq!(
        background(&o, "plain"),
        Some(GREY),
        "a box with no states is untouched"
    );
    pointer(&mut o, "mouse_move", 100.0, 300.0);
    frames(&mut o, 1);
    assert_eq!(background(&o, "button"), Some(GREY), "unhovered");
}

#[test]
fn a_press_holds_its_state_until_the_release_wherever_the_pointer_is() {
    let (mut o, presses) = button(false, false);
    pointer(&mut o, "mouse_move", 100.0, 20.0);
    pointer(&mut o, "mouse_down", 100.0, 20.0);
    frames(&mut o, 1);
    assert_eq!(presses.load(Ordering::SeqCst), 1, "the press fired");
    assert_eq!(
        background(&o, "button"),
        Some(BLUE),
        "pressed outranks hover"
    );
    // Dragged off the button: no longer hovered, still pressed.
    pointer(&mut o, "mouse_move", 100.0, 300.0);
    frames(&mut o, 1);
    assert_eq!(
        background(&o, "button"),
        Some(BLUE),
        "still pressed off the box"
    );
    pointer(&mut o, "mouse_up", 100.0, 300.0);
    frames(&mut o, 1);
    assert_eq!(
        background(&o, "button"),
        Some(GREY),
        "released away from the box"
    );
}

#[test]
fn selected_is_the_resting_style_and_hover_still_shows_over_it() {
    let (mut o, _) = button(true, false);
    assert_eq!(
        background(&o, "button"),
        Some(GOLD),
        "selected rests in its state"
    );
    pointer(&mut o, "mouse_move", 100.0, 20.0);
    frames(&mut o, 1);
    assert_eq!(
        background(&o, "button"),
        Some(GREEN),
        "a selected control still shows that it is hovered"
    );
}

#[test]
fn disabled_outranks_every_other_state_and_fires_no_press() {
    let (mut o, presses) = button(true, true);
    assert_eq!(
        background(&o, "button"),
        Some(RED),
        "disabled outranks selected"
    );
    pointer(&mut o, "mouse_move", 100.0, 20.0);
    pointer(&mut o, "mouse_down", 100.0, 20.0);
    frames(&mut o, 1);
    assert_eq!(background(&o, "button"), Some(RED), "and hover and pressed");
    assert_eq!(
        presses.load(Ordering::SeqCst),
        0,
        "a disabled box fires no press"
    );
    pointer(&mut o, "mouse_up", 100.0, 20.0);
}

/// A disabled box swallows the press for its whole subtree and for the
/// ancestors above it, as a click on a disabled button does, while the
/// same press on an enabled sibling reaches the row's listener.
#[test]
fn a_disabled_box_is_inert_to_its_subtree_and_its_ancestors() {
    let src = r#"
host_state { off: bool };
events { press() };
let main = fn () {
  Flex { style: { width: "grow", height: "grow", direction: "column" }, children: [
    Flex {
      mouse_down: fn () { event("press"); },
      style: { width: 400, height: 40, direction: "row" },
      children: [
        Flex { disabled: off, style: { width: 200, height: 40 }, children: [
          Flex { mouse_down: fn () { event("press"); }, style: { width: 100, height: 40 } },
        ] },
        Flex { style: { width: 200, height: 40 } },
      ],
    },
  ] }
};"#;
    for (off, expected) in [(true, 0), (false, 1)] {
        let presses = Arc::new(AtomicUsize::new(0));
        let mut o = mounted(src, &[("off", Value::Boolean(off))], &presses);
        pointer(&mut o, "mouse_down", 50.0, 20.0);
        pointer(&mut o, "mouse_up", 50.0, 20.0);
        assert_eq!(presses.load(Ordering::SeqCst), expected, "disabled: {off}");
    }
    // The enabled half of the row still reaches the row.
    let presses = Arc::new(AtomicUsize::new(0));
    let mut o = mounted(src, &[("off", Value::Boolean(true))], &presses);
    pointer(&mut o, "mouse_down", 300.0, 20.0);
    assert_eq!(
        presses.load(Ordering::SeqCst),
        1,
        "the sibling is not disabled"
    );
}

/// `hover_style` is the older spelling of `states.hover`: it still works
/// alone, and beside `states.hover` the state's keys win.
#[test]
fn hover_style_is_states_hover() {
    let src = r#"
let main = fn () {
  Flex { style: { width: "grow", height: "grow", direction: "column" }, children: [
    Flex { key: "old", style: { width: 200, height: 40 },
           hover_style: { background_color: { r: 0, g: 200, b: 0, a: 255 } } },
    Flex { key: "both", style: { width: 200, height: 40 },
           hover_style: { background_color: { r: 0, g: 200, b: 0, a: 255 }, opacity: 0.5 },
           states: { hover: { background_color: { r: 0, g: 0, b: 200, a: 255 } } } },
  ] }
};"#;
    let presses = Arc::new(AtomicUsize::new(0));
    let mut o = mounted(src, &[], &presses);
    pointer(&mut o, "mouse_move", 100.0, 20.0);
    frames(&mut o, 1);
    assert_eq!(background(&o, "old"), Some(GREEN));
    pointer(&mut o, "mouse_move", 100.0, 60.0);
    frames(&mut o, 1);
    assert_eq!(background(&o, "both"), Some(BLUE), "states.hover wins");
    let node = find_keyed(&o.get_ui().root, "both").unwrap();
    let opacity = node
        .lock()
        .unwrap()
        .downcast_ref::<FlexWidget>()
        .unwrap()
        .style
        .opacity;
    assert_eq!(opacity.0, 0.5, "hover_style's other keys still apply");
}

/// A state change springs exactly as a hover always has: with a declared
/// transition the colour is between the two ends a frame in, and settles
/// at the pressed colour.
#[test]
fn a_state_change_springs_on_the_declared_transition() {
    let src = r#"
let main = fn () {
  Flex { style: { width: "grow", height: "grow" }, children: [
    Flex {
      key: "button",
      style: { width: 200, height: 40, background_color: { r: 90, g: 90, b: 90, a: 255 },
               transition: { background_color: "spring" } },
      states: { pressed: { background_color: { r: 0, g: 0, b: 200, a: 255 } } },
    },
  ] }
};"#;
    let presses = Arc::new(AtomicUsize::new(0));
    let mut o = mounted(src, &[], &presses);
    pointer(&mut o, "mouse_down", 100.0, 20.0);
    frames(&mut o, 1);
    let mid = background(&o, "button").expect("a colour");
    assert!(mid != GREY && mid != BLUE, "mid-spring, got {mid:?}");
    frames(&mut o, 120);
    assert_eq!(
        background(&o, "button"),
        Some(BLUE),
        "settled at the pressed colour"
    );
}

/// `focused` on a container is focus within: a field's frame lights while
/// the field inside it has focus, and goes out when focus leaves.
#[test]
fn focused_is_focus_within_a_container() {
    let src = r#"
let main = fn () {
  Flex { style: { width: "grow", height: "grow", direction: "column" }, children: [
    Flex {
      key: "frame",
      style: { width: 300, height: 40, background_color: { r: 90, g: 90, b: 90, a: 255 } },
      states: { focused: { background_color: { r: 200, g: 160, b: 0, a: 255 } } },
      children: [ TextInput { value: "", style: { width: 280, height: 30 } } ],
    },
    Flex { style: { width: 300, height: 40 } },
  ] }
};"#;
    let presses = Arc::new(AtomicUsize::new(0));
    let mut o = mounted(src, &[], &presses);
    assert_eq!(background(&o, "frame"), Some(GREY));
    pointer(&mut o, "mouse_down", 20.0, 15.0);
    pointer(&mut o, "mouse_up", 20.0, 15.0);
    frames(&mut o, 1);
    assert_eq!(
        background(&o, "frame"),
        Some(GOLD),
        "the field inside has focus"
    );
    pointer(&mut o, "mouse_down", 20.0, 60.0);
    pointer(&mut o, "mouse_up", 20.0, 60.0);
    frames(&mut o, 1);
    assert_eq!(background(&o, "frame"), Some(GREY), "focus left");
}

#[test]
fn a_text_takes_hover_selected_and_disabled() {
    let src = r#"
host_state { chosen: bool, off: bool };
events { press() };
let main = fn () {
  Flex { style: { width: "grow", height: "grow" }, children: [
    Text { text: "Label", selected: chosen, disabled: off,
           style: { width: 200, height: 40, color: { r: 90, g: 90, b: 90, a: 255 } },
           states: {
             hover:    { color: { r: 0, g: 200, b: 0, a: 255 } },
             selected: { color: { r: 200, g: 160, b: 0, a: 255 } },
             disabled: { color: { r: 200, g: 0, b: 0, a: 255 } },
           } },
  ] }
};"#;
    let color = |o: &Masque| {
        fn find(node: &WidgetRef) -> Option<WidgetRef> {
            let children = {
                let g = node.lock().unwrap();
                if g.downcast_ref::<TextWidget>().is_some() {
                    return Some(node.clone());
                }
                g.get_children()
            };
            children.iter().find_map(find)
        }
        let node = find(&o.get_ui().root).unwrap();
        let g = node.lock().unwrap();
        g.downcast_ref::<TextWidget>()
            .unwrap()
            .effective_style()
            .color
            .clone()
    };
    for (chosen, off, resting, hovered) in [
        (false, false, GREY, GREEN),
        (true, false, GOLD, GREEN),
        (true, true, RED, RED),
    ] {
        let presses = Arc::new(AtomicUsize::new(0));
        let mut o = mounted(
            src,
            &[
                ("chosen", Value::Boolean(chosen)),
                ("off", Value::Boolean(off)),
            ],
            &presses,
        );
        assert_eq!(
            color(&o),
            resting,
            "resting, selected {chosen} disabled {off}"
        );
        pointer(&mut o, "mouse_move", 20.0, 20.0);
        frames(&mut o, 1);
        assert_eq!(
            color(&o),
            hovered,
            "hovered, selected {chosen} disabled {off}"
        );
    }
}

#[test]
fn the_vocabulary_knows_the_states_and_checks_inside_them() {
    let clean = scan_source(
        "doc.masque",
        r#"let main = fn () { Flex { selected: true, disabled: false,
             states: { hover: { opacity: 1 }, pressed: { opacity: 1 }, selected: { opacity: 1 },
                       disabled: { opacity: 1 }, focused: { opacity: 1 } } } };"#,
    );
    assert!(clean.is_empty(), "{clean:#?}");

    let found = scan_source(
        "doc.masque",
        r#"let main = fn () { Flex { states: { hovered: { opacity: 1 }, pressed: { colour: 1 } } } };"#,
    );
    let said: Vec<String> = found.iter().map(|v| v.to_string()).collect();
    assert_eq!(found.len(), 2, "{said:#?}");
    assert!(
        said[0].contains("states.hovered") && said[0].contains("`hover`"),
        "{said:#?}"
    );
    assert!(said[1].contains("states.pressed.colour"), "{said:#?}");

    let text = scan_source(
        "doc.masque",
        r#"let main = fn () { Text { text: "x", states: { pressed: { color: { r: 1, g: 1, b: 1, a: 1 } } } } };"#,
    );
    assert_eq!(text.len(), 1, "a text has no pressed state: {text:#?}");
}
