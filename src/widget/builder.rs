use crate::runtime::{descriptor::WidgetDescriptor, error::VMError, value::Value, Runtime};
use crate::widget::animation::{TransitionConfig, TransitionSet};
use crate::widget::event::Event;
use crate::widget::{
    canvas_widget::CanvasWidget,
    flex_widget::FlexWidget,
    grid_widget::{GridPlacement, GridStyle, GridWidget},
    image_widget::ImageWidget,
    presence_widget::{PresenceMode, PresenceWidget},
    pad_widget::{PadShape, PadWidget},
    slider_widget::SliderWidget,
    style::*,
    text_input_widget::TextInputWidget,
    text_widget::{TextSpan, TextWidget},
    WidgetRef,
};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// A factory function that constructs a `WidgetRef` from a runtime descriptor.
pub type WidgetFactory = Arc<
    dyn Fn(
            &WidgetRegistry,
            &Arc<Mutex<Runtime>>,
            &WidgetDescriptor,
        ) -> Result<WidgetRef, BridgeError>
        + Send
        + Sync,
>;

/// Maps widget type names (lowercased) to their factory functions. Populated
/// with the built-in types by default; host applications can register
/// additional widgets via [`RuntimeConfig::with_widget`].
#[derive(Clone, Default)]
pub struct WidgetRegistry {
    pub(crate) factories: HashMap<String, WidgetFactory>,
    /// Where unrecognised keys and values are reported, when the host
    /// asked to hear about them. `None` — the default — is the language
    /// as it has always behaved: drop what is not recognised, silently.
    ///
    /// Held by the registry rather than the runtime because the registry
    /// is what a factory already has in hand, and because `Masque::update`
    /// clones it out of the runtime once per frame: a lock per widget to
    /// read a flag is a cost the default mode should not pay.
    pub(crate) vocabulary: Option<crate::widget::vocabulary::SinkHandle>,
}

impl WidgetRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a registry pre-populated with every built-in widget type.
    pub fn with_defaults() -> Self {
        let mut reg = Self::new();
        reg.register("flex", |reg, rt, desc| create_flex_widget(reg, rt, desc));
        reg.register("text", |_reg, rt, desc| create_text_widget(rt, desc));
        reg.register("textinput", |_reg, rt, desc| {
            create_text_input_widget(rt, desc)
        });
        reg.register("image", |_reg, rt, desc| create_image_widget(rt, desc));
        reg.register("grid", |reg, rt, desc| create_grid_widget(reg, rt, desc));
        reg.register("presence", |reg, rt, desc| {
            create_presence_widget(reg, rt, desc)
        });
        // Phase 2 Portal — built-in widget; consumer .masque writes
        // `Portal { open, focus_trap, children }`.
        reg.register("portal", |reg, rt, desc| {
            create_portal_widget(reg, rt, desc)
        });
        // Host-painted leaf — consumer .masque writes
        // `Canvas { painter: "name", props: { … }, style: { … } }`.
        reg.register("canvas", |_reg, rt, desc| create_canvas_widget(rt, desc));
        // Native slider — `Slider { value, min, max, step, on_change,
        // on_commit, style, track_color, fill_color, thumb_color }`.
        reg.register("slider", |_reg, rt, desc| create_slider_widget(rt, desc));
        // Native two-axis control — `Pad { x, y, x_min, x_max, y_min,
        // y_max, shape, rest, on_change, on_commit, style, dot_color,
        // ring_color }`.
        reg.register("pad", |_reg, rt, desc| create_pad_widget(rt, desc));
        reg
    }

    /// Register a widget factory under the given type name. Names are
    /// lowercased so that lookups are case-insensitive.
    pub fn register<S, F>(&mut self, name: S, factory: F)
    where
        S: Into<String>,
        F: Fn(
                &WidgetRegistry,
                &Arc<Mutex<Runtime>>,
                &WidgetDescriptor,
            ) -> Result<WidgetRef, BridgeError>
            + Send
            + Sync
            + 'static,
    {
        self.factories
            .insert(name.into().to_lowercase(), Arc::new(factory));
    }

    pub fn get(&self, name: &str) -> Option<&WidgetFactory> {
        self.factories.get(name)
    }

    /// Report every unrecognised key and value into `sink` from here on.
    pub fn check_vocabulary_into(&mut self, sink: crate::widget::vocabulary::SinkHandle) {
        self.vocabulary = Some(sink);
    }
}

#[derive(Debug)]
pub enum BridgeError {
    InvalidWidgetType(String),
    MissingProperty(String),
    InvalidPropertyType(String, String),
    VMError(VMError),
}

impl From<VMError> for BridgeError {
    fn from(err: VMError) -> Self {
        BridgeError::VMError(err)
    }
}

/// Create a boxed event-listener closure from a `Value::BytecodeClosure`.
/// Returns `None` if the value is not a callable.
fn make_event_listener(
    value: &Value,
    runtime: &Arc<Mutex<Runtime>>,
    event_name: &str,
) -> Option<Box<dyn Fn(&Event)>> {
    match value {
        Value::BytecodeClosure(closure) => {
            let rt = runtime.clone();
            let closure = closure.clone();
            let ename = event_name.to_string();
            Some(Box::new(move |_event: &Event| {
                let result = rt
                    .lock()
                    .expect("runtime lock poisoned")
                    .call_bytecode_closure(&closure, &[]);
                if let Err(err) = result {
                    eprintln!("[masque] {} handler error: {:?}", ename, err);
                }
            }))
        }
        _ => None,
    }
}

/// Like `make_event_listener` but for handlers that receive a single `Value`
/// argument (e.g. `on_change`).
fn make_event_listener_with_arg(
    value: &Value,
    runtime: &Arc<Mutex<Runtime>>,
    event_name: &str,
) -> Option<Box<dyn Fn(&Event)>> {
    match value {
        Value::BytecodeClosure(closure) => {
            let rt = runtime.clone();
            let closure = closure.clone();
            let ename = event_name.to_string();
            Some(Box::new(move |event: &Event| {
                let arg = Value::String(event.value.clone().unwrap_or_default());
                let result = rt
                    .lock()
                    .expect("runtime lock poisoned")
                    .call_bytecode_closure(&closure, &[arg]);
                if let Err(err) = result {
                    eprintln!("[masque] {} handler error: {:?}", ename, err);
                }
            }))
        }
        _ => None,
    }
}

/// Phase 3 M1: like `make_event_listener_with_arg`, but the
/// closure receives the payload (`Event.payload`) rather than
/// `Event.value`. Used for `drag_start` / `drag_move` /
/// `drag_end` listeners, and for the slider's numeric
/// `on_change` / `on_commit`.
fn make_drag_event_listener(
    value: &Value,
    runtime: &Arc<Mutex<Runtime>>,
    event_name: &str,
) -> Option<Box<dyn Fn(&Event)>> {
    match value {
        Value::BytecodeClosure(closure) => {
            let rt = runtime.clone();
            let closure = closure.clone();
            let ename = event_name.to_string();
            Some(Box::new(move |event: &Event| {
                let arg = event.payload.clone().unwrap_or(Value::Void);
                // A second parameter takes `drag_end`'s `at`, the drop point
                // in this widget's pixels (`drag_gesture` rule 4). One
                // parameter is the shape every listener had before, and
                // still gets just the payload.
                let args = match closure.proto.arity {
                    2 => vec![
                        arg,
                        event
                            .drop_at
                            .as_ref()
                            .map_or(Value::Void, crate::widget::drag_gesture::point_value),
                    ],
                    _ => vec![arg],
                };
                let result = rt
                    .lock()
                    .expect("runtime lock poisoned")
                    .call_bytecode_closure(&closure, &args);
                if let Err(err) = result {
                    eprintln!("[masque] {} handler error: {:?}", ename, err);
                }
            }))
        }
        _ => None,
    }
}

/// Phase 3 M1: register a drag event listener (`drag_start` /
/// `drag_move` / `drag_end`). Closure is invoked with the drag
/// payload as its sole argument.
fn register_drag_event_listener(
    listeners: &mut HashMap<String, Vec<Box<dyn Fn(&Event)>>>,
    properties: &HashMap<String, Value>,
    runtime: &Arc<Mutex<Runtime>>,
    event_name: &str,
) -> Result<(), BridgeError> {
    if let Some(value) = properties.get(event_name) {
        if let Some(listener) = make_drag_event_listener(value, runtime, event_name) {
            listeners
                .entry(event_name.to_string())
                .or_default()
                .push(listener);
        } else {
            return Err(BridgeError::InvalidPropertyType(
                event_name.to_string(),
                format!("Expected Closure, got {:?}", value),
            ));
        }
    }
    Ok(())
}

/// Phase 3 M1: build an `accepts_drop(payload) -> bool`
/// predicate from a `Value::BytecodeClosure`. Returns `None`
/// if the value is not a callable.
fn make_accepts_drop_predicate(
    value: &Value,
    runtime: &Arc<Mutex<Runtime>>,
) -> Option<Box<dyn Fn(&Value) -> bool>> {
    match value {
        Value::BytecodeClosure(closure) => {
            let rt = runtime.clone();
            let closure = closure.clone();
            Some(Box::new(move |payload: &Value| {
                let result = rt
                    .lock()
                    .expect("runtime lock poisoned")
                    .call_bytecode_closure(&closure, &[payload.clone()]);
                match result {
                    Ok(Value::Boolean(b)) => b,
                    Ok(_) => false,
                    Err(err) => {
                        eprintln!("[masque] accepts_drop predicate error: {:?}", err);
                        false
                    }
                }
            }))
        }
        _ => None,
    }
}

/// Register an event listener (no arguments) on a widget's listener map.
/// Does nothing if the property is absent; returns an error if it is present but not a closure.
fn register_event_listener(
    listeners: &mut HashMap<String, Vec<Box<dyn Fn(&Event)>>>,
    properties: &HashMap<String, Value>,
    runtime: &Arc<Mutex<Runtime>>,
    event_name: &str,
) -> Result<(), BridgeError> {
    if let Some(value) = properties.get(event_name) {
        if let Some(listener) = make_event_listener(value, runtime, event_name) {
            listeners
                .entry(event_name.to_string())
                .or_default()
                .push(listener);
        } else {
            return Err(BridgeError::InvalidPropertyType(
                event_name.to_string(),
                format!("Expected Closure, got {:?}", value),
            ));
        }
    }
    Ok(())
}

/// Register an event listener that receives a single `Value` argument (e.g. `on_change`).
/// Does nothing if the property is absent; returns an error if it is present but not a closure.
fn register_event_listener_with_arg(
    listeners: &mut HashMap<String, Vec<Box<dyn Fn(&Event)>>>,
    properties: &HashMap<String, Value>,
    runtime: &Arc<Mutex<Runtime>>,
    event_name: &str,
) -> Result<(), BridgeError> {
    if let Some(value) = properties.get(event_name) {
        if let Some(listener) = make_event_listener_with_arg(value, runtime, event_name) {
            listeners
                .entry(event_name.to_string())
                .or_default()
                .push(listener);
        } else {
            return Err(BridgeError::InvalidPropertyType(
                event_name.to_string(),
                format!("Expected Closure, got {:?}", value),
            ));
        }
    }
    Ok(())
}

/// Converts a `Value::Widget` from the Runtime to a `WidgetRef` for use in the
/// UI. The `registry` is used to look up the factory for the widget's type name.
pub fn widget_value_to_widget_ref(
    registry: &WidgetRegistry,
    runtime: &Arc<Mutex<Runtime>>,
    widget_value: &Value,
) -> Result<WidgetRef, BridgeError> {
    if let Value::Widget(runtime_widget) = widget_value {
        let identifier = runtime_widget.identifier.get().to_lowercase();
        // Every widget in the tree is built through here — the root from
        // `Masque::update`, every child from its parent's factory — so
        // this is the one place the check has to sit to be complete.
        // Diagnostics only: what the builder does with the descriptor
        // below is byte for byte what it did before.
        if let Some(sink) = registry.vocabulary.as_ref() {
            crate::widget::vocabulary::check_descriptor(
                sink,
                &identifier,
                &runtime_widget.owned_path,
                &runtime_widget.properties,
            );
        }
        let factory = registry.get(&identifier).ok_or_else(|| {
            BridgeError::InvalidWidgetType(format!("Unknown widget type: {}", identifier))
        })?;
        factory(registry, runtime, runtime_widget)
    } else {
        Err(BridgeError::InvalidPropertyType(
            "widget".to_string(),
            format!("Expected Widget, got {:?}", widget_value),
        ))
    }
}

fn optional_style_map<'a>(descriptor: &'a WidgetDescriptor) -> Option<&'a HashMap<String, Value>> {
    match descriptor.properties.get("style") {
        Some(Value::Map(map)) => Some(map),
        _ => None,
    }
}

fn optional_hover_style_map<'a>(
    descriptor: &'a WidgetDescriptor,
) -> Option<&'a HashMap<String, Value>> {
    match descriptor.properties.get("hover_style") {
        Some(Value::Map(map)) => Some(map),
        _ => None,
    }
}

fn optional_map_property<'a>(
    descriptor: &'a WidgetDescriptor,
    name: &str,
) -> Option<&'a HashMap<String, Value>> {
    match descriptor.properties.get(name) {
        Some(Value::Map(map)) => Some(map),
        _ => None,
    }
}

// ---------------------------------------------------------------------
// Inherited pass-through.
// ---------------------------------------------------------------------

thread_local! {
    /// Whether the widget being built is under a `pass_through: true`
    /// container. A widget tree is built depth-first on one thread, by one
    /// call, so the flag is set for exactly the duration of a container's
    /// children and restored after them (on an error too).
    static PASS_THROUGH: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether a widget built now inherits pass-through from an ancestor.
fn inherited_pass_through() -> bool {
    PASS_THROUGH.with(|c| c.get())
}

/// The pass-through a container passes to its children: its own
/// `pass_through:` when it says one, otherwise what it inherited.
/// `pass_through: false` ends an ancestor's for this subtree.
fn pass_through_of(descriptor: &WidgetDescriptor) -> bool {
    match descriptor.properties.get("pass_through") {
        Some(Value::Boolean(b)) => *b,
        _ => inherited_pass_through(),
    }
}

/// Build `children` with inherited pass-through set to `on`.
fn with_pass_through<T>(on: bool, build: impl FnOnce() -> T) -> T {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            PASS_THROUGH.with(|c| c.set(self.0));
        }
    }
    let _restore = Restore(PASS_THROUGH.with(|c| c.replace(on)));
    build()
}

/// A widget's `block_interactions`: what it says, or — when it says
/// nothing — `false` under pass-through and `true` otherwise.
fn block_interactions_of(descriptor: &WidgetDescriptor) -> bool {
    match descriptor.properties.get("block_interactions") {
        Some(Value::Boolean(b)) => *b,
        _ => !pass_through_of(descriptor),
    }
}

// ---------------------------------------------------------------------
// Interaction states.
// ---------------------------------------------------------------------

/// A boolean widget property, `false` when absent.
fn flag(descriptor: &WidgetDescriptor, name: &str) -> bool {
    matches!(descriptor.properties.get(name), Some(Value::Boolean(true)))
}

/// One state's style map out of `states:`.
fn state_map<'a>(
    descriptor: &'a WidgetDescriptor,
    state: &str,
) -> Option<&'a HashMap<String, Value>> {
    match descriptor.properties.get("states") {
        Some(Value::Map(states)) => match states.get(state) {
            Some(Value::Map(map)) => Some(map),
            _ => None,
        },
        _ => None,
    }
}

/// The style maps of the `hover` state: `hover_style`, then
/// `states.hover` over it. Empty when neither is written.
fn hover_maps(descriptor: &WidgetDescriptor) -> Vec<&HashMap<String, Value>> {
    optional_hover_style_map(descriptor)
        .into_iter()
        .chain(state_map(descriptor, "hover"))
        .collect()
}

/// The resting style a widget with `selected` / `disabled` rests at:
/// `base`, then `states.selected` if it is selected, then
/// `states.disabled` if it is disabled.
fn resting_style<S: Clone>(
    descriptor: &WidgetDescriptor,
    base: &S,
    apply: impl Fn(&mut S, &HashMap<String, Value>),
) -> S {
    let mut style = base.clone();
    for (property, state) in [("selected", "selected"), ("disabled", "disabled")] {
        if flag(descriptor, property) {
            if let Some(map) = state_map(descriptor, state) {
                apply(&mut style, map);
            }
        }
    }
    style
}

/// Apply flex style properties from a map onto a mutable `FlexStyle`.
fn apply_flex_style_from_map(style: &mut FlexStyle, map: &HashMap<String, Value>) {
    for (key, value) in map {
        match key.as_str() {
            "direction" => {
                if let Value::String(dir_str) = value {
                    match dir_str.to_lowercase().as_str() {
                        "row" => style.direction = Direction::Row,
                        "column" => style.direction = Direction::Column,
                        "row_reverse" => style.direction = Direction::RowReverse,
                        "column_reverse" => style.direction = Direction::ColumnReverse,
                        _ => {}
                    }
                }
            }
            "main_alignment" => {
                if let Value::String(v) = value {
                    if let Some(a) = parse_flex_alignment(v) {
                        style.main_alignment = a;
                    }
                }
            }
            "cross_alignment" => {
                if let Value::String(v) = value {
                    if let Some(a) = parse_flex_alignment(v) {
                        style.cross_alignment = a;
                    }
                }
            }
            "width" => {
                if let Some(sz) = parse_size_value(value) {
                    style.width = sz;
                }
            }
            "height" => {
                if let Some(sz) = parse_size_value(value) {
                    style.height = sz;
                }
            }
            "max_height" => {
                style.max_height = value_to_f32(value);
            }
            "max_width" => {
                style.max_width = value_to_f32(value);
            }
            "gap" => {
                if let Some(g) = value_to_f32(value) {
                    style.gap = g;
                }
            }
            "flex_wrap" => match value {
                Value::String(s) => style.flex_wrap = s == "wrap",
                Value::Boolean(b) => style.flex_wrap = *b,
                _ => {}
            },
            "padding" => {
                if let Some(p) = parse_spacing_value(value) {
                    style.padding = p;
                }
            }
            "margin" => {
                if let Some(m) = parse_spacing_value(value) {
                    style.margin = m;
                }
            }
            "background_color" => {
                if let Some(color) = parse_color_value(value) {
                    style.background_color = Some(color);
                }
            }
            "background_gradient" => {
                style.background_gradient = parse_gradient_value(value);
            }
            "border" => {
                if let Some(border) = parse_border_value(value) {
                    style.border = border;
                }
            }
            "corner_radius" => {
                if let Some(cr) = parse_corners_round_value(value) {
                    merge_round_corners(&mut style.corners, &cr);
                }
            }
            "corner_chamfer" => {
                if let Some(cc) = parse_corners_chamfer_value(value) {
                    merge_chamfer_corners(&mut style.corners, &cc);
                }
            }
            "inner_glow" => {
                if let Some(g) = parse_inner_glow_value(value) {
                    style.inner_glow = Some(g);
                }
            }
            // One shadow map, or a list of layers, first on top — CSS's
            // `box-shadow: a, b, c`.
            "shadow" => {
                style.shadows = match value {
                    Value::Array(items) => {
                        items.iter().filter_map(parse_shadow_value).collect()
                    }
                    _ => parse_shadow_value(value).into_iter().collect(),
                };
            }
            "tilt" => {
                style.tilt = parse_tilt_value(value);
            }
            "background_image" => {
                if let Value::String(path) = value {
                    style.background_image = Some(path.clone());
                }
            }
            "position" => match value {
                Value::String(s) if s == "static" => style.position = Position::Static,
                Value::Map(map) => {
                    let pos_type = map
                        .get("type")
                        .and_then(|v| {
                            if let Value::String(s) = v {
                                Some(s.as_str())
                            } else {
                                None
                            }
                        })
                        .unwrap_or("static");
                    let x = get_float_from_map(map, "x", 0.0);
                    let y = get_float_from_map(map, "y", 0.0);
                    match pos_type {
                        "absolute" => style.position = Position::Absolute(x, y),
                        "relative" => style.position = Position::Relative(x, y),
                        _ => {}
                    }
                }
                _ => {}
            },
            "overflow" => {
                if let Value::String(s) = value {
                    match s.as_str() {
                        "hidden" => style.overflow = Overflow::Hidden,
                        "scroll" => style.overflow = Overflow::Scroll,
                        _ => style.overflow = Overflow::Visible,
                    }
                }
            }
            "cursor" => {
                if let Value::String(s) = value {
                    style.cursor = match s.as_str() {
                        "pointer" => CursorRole::Pointer,
                        _ => CursorRole::Default,
                    };
                }
            }
            "scroll_follow_end" => {
                if let Value::Boolean(b) = value {
                    style.scroll_follow_end = *b;
                }
            }
            "opacity" => {
                if let Some(v) = value_to_f32(value) {
                    style.opacity = Opacity(v);
                }
            }
            "transform" => {
                if let Some(t) = parse_transform_value(value) {
                    style.transform = t;
                }
            }
            "transform_origin" => {
                if let Some(o) = parse_transform_origin_value(value) {
                    style.transform_origin = o;
                }
            }
            "backdrop_filter" => {
                if let Some(bf) = parse_backdrop_filter_value(value) {
                    style.backdrop_filter = Some(bf);
                }
            }
            "transition" => {
                if let Some(set) = parse_transition_value(value) {
                    style.transitions = set;
                }
            }
            "stagger" => {
                if let Some(cfg) = parse_stagger_value(value) {
                    style.stagger = Some(cfg);
                }
            }
            _ => {}
        }
    }
}

/// Parse a `stagger:` value — the per-child cascade declared on a
/// container (see [`StaggerConfig`]). Accepted shape:
/// `{ step, exit_step?, exit_order? }` where `step` (seconds, required)
/// spaces consecutive children's entry springs, `exit_step` spaces a
/// parent-initiated exit cascade (defaults to `step`; 0 disables exit
/// staggering), and `exit_order` is `"forward"` or `"reverse"`
/// (default reverse — the list peels away the way it arrived).
fn parse_stagger_value(value: &Value) -> Option<StaggerConfig> {
    let Value::Map(map) = value else {
        return None;
    };
    let step = map.get("step").and_then(value_to_f32)?.max(0.0);
    let exit_step = map
        .get("exit_step")
        .and_then(value_to_f32)
        .map(|v| v.max(0.0))
        .unwrap_or(step);
    let exit_order = match map.get("exit_order") {
        Some(Value::String(s)) if s == "forward" => StaggerOrder::Forward,
        _ => StaggerOrder::Reverse,
    };
    Some(StaggerConfig {
        step,
        exit_step,
        exit_order,
    })
}

/// Parse a `transform:` value.
///
/// Accepted shapes:
/// - number — uniform translate_x/translate_y? No — we treat a bare
///   number as meaningless for transforms and ignore it.
/// - `{ translate_x, translate_y, scale, scale_x, scale_y, rotate,
///   rotate_x, rotate_y, perspective }` —
///   missing fields default to identity values. `scale` sets both axes.
///   A translation is a number of logical pixels, or a string
///   percentage of the widget's own size on that axis (`"-100%"`).
fn parse_transform_value(value: &Value) -> Option<Transform> {
    match value {
        Value::Map(map) => {
            let mut t = Transform::IDENTITY;
            match map.get("translate_x").map(parse_translation) {
                Some(Some(Translation::Pixels(v))) => t.translate_x = v,
                Some(Some(Translation::Percent(v))) => t.translate_x_percent = v,
                _ => {}
            }
            match map.get("translate_y").map(parse_translation) {
                Some(Some(Translation::Pixels(v))) => t.translate_y = v,
                Some(Some(Translation::Percent(v))) => t.translate_y_percent = v,
                _ => {}
            }
            if let Some(v) = map.get("scale").and_then(value_to_f32) {
                t.scale_x = v;
                t.scale_y = v;
            }
            if let Some(v) = map.get("scale_x").and_then(value_to_f32) {
                t.scale_x = v;
            }
            if let Some(v) = map.get("scale_y").and_then(value_to_f32) {
                t.scale_y = v;
            }
            if let Some(v) = map.get("rotate").and_then(value_to_f32) {
                t.rotate = v;
            }
            if let Some(v) = map.get("rotate_x").and_then(value_to_f32) {
                t.rotate_x = v;
            }
            if let Some(v) = map.get("rotate_y").and_then(value_to_f32) {
                t.rotate_y = v;
            }
            if let Some(v) = map.get("perspective").and_then(value_to_f32) {
                t.perspective = v.max(0.0);
            }
            Some(t)
        }
        _ => None,
    }
}

/// Parse a `transform_origin:` value: a keyword
/// ([`TransformOrigin::from_keyword`]), or `{ x, y }` as fractions of the
/// widget's own box, either axis defaulting to the center.
fn parse_transform_origin_value(value: &Value) -> Option<TransformOrigin> {
    match value {
        Value::String(s) => TransformOrigin::from_keyword(s.trim()),
        Value::Map(map) => Some(TransformOrigin {
            x: map.get("x").and_then(value_to_f32).unwrap_or(0.5),
            y: map.get("y").and_then(value_to_f32).unwrap_or(0.5),
        }),
        _ => None,
    }
}

/// One axis of a `transform:` translation, as written.
enum Translation {
    Pixels(f32),
    Percent(f32),
}

/// A number is pixels; a string ending in `%` is a percentage of the
/// widget's own size. Anything else is not a translation.
fn parse_translation(value: &Value) -> Option<Translation> {
    match value {
        Value::String(s) => s
            .trim()
            .strip_suffix('%')
            .and_then(|n| n.trim().parse::<f32>().ok())
            .map(Translation::Percent),
        other => value_to_f32(other).map(Translation::Pixels),
    }
}

/// Parse a `backdrop_filter:` value.
///
/// Accepted shapes:
/// - `{ blur: N, saturate: F }` — Gaussian blur with sigma `N` (unscaled
///   px), then a saturation factor `F` (`1` unchanged, the default).
/// - any other shape — ignored.
fn parse_backdrop_filter_value(value: &Value) -> Option<BackdropFilter> {
    match value {
        Value::Map(map) => {
            let blur = map.get("blur").and_then(value_to_f32).unwrap_or(0.0);
            let saturate = map
                .get("saturate")
                .and_then(value_to_f32)
                .unwrap_or(1.0)
                .max(0.0);
            Some(BackdropFilter { blur, saturate })
        }
        _ => None,
    }
}

/// Parse a `cycle:` map: `{ period, to: { opacity?, transform? } }`.
/// `to` is read for the two paint-only properties and nothing else; a
/// cycle whose peak is no different from rest, or whose period is not
/// positive, is no cycle.
fn parse_cycle_value(map: &HashMap<String, Value>) -> Option<Cycle> {
    let period = map.get("period").and_then(value_to_f32).filter(|p| *p > 0.0)?;
    let Some(Value::Map(to)) = map.get("to") else {
        return None;
    };
    let opacity = to.get("opacity").and_then(value_to_f32);
    let transform = to.get("transform").and_then(parse_transform_value);
    if opacity.is_none() && transform.is_none() {
        return None;
    }
    Some(Cycle {
        period,
        opacity,
        transform,
    })
}

/// Parse a `tilt:` value: `{ angle, perspective? }`, degrees at the box's
/// edge and the viewing distance in logical pixels
/// ([`Tilt::DEFAULT_PERSPECTIVE`] when left out). A zero angle is no tilt.
fn parse_tilt_value(value: &Value) -> Option<Tilt> {
    let Value::Map(map) = value else {
        return None;
    };
    let angle = map.get("angle").and_then(value_to_f32)?;
    if angle == 0.0 {
        return None;
    }
    let perspective = map
        .get("perspective")
        .and_then(value_to_f32)
        .filter(|p| *p > 0.0)
        .unwrap_or(Tilt::DEFAULT_PERSPECTIVE);
    Some(Tilt { angle, perspective })
}

/// Parse a gradient (see [`Gradient`]):
///
/// ```text
/// { kind: "linear", angle: 135, stops: [...] }
/// { kind: "radial", center: { x: 0.5, y: 0.5 }, stops: [...] }
/// { kind: "conic", angle: 290, center: { x, y }, spin: 11, stops: [...] }
/// ```
///
/// A stop is `{ at: 0..1, color }`. A gradient with fewer than two stops
/// draws nothing, so it parses to `None`, as does an unknown `kind`.
pub(crate) fn parse_gradient_value(value: &Value) -> Option<Gradient> {
    let Value::Map(map) = value else {
        return None;
    };
    let kind_name = match map.get("kind") {
        Some(Value::String(k)) => k.as_str(),
        _ => return None,
    };
    let (center_x, center_y) = match map.get("center") {
        Some(Value::Map(c)) => (
            c.get("x").and_then(value_to_f32).unwrap_or(0.5),
            c.get("y").and_then(value_to_f32).unwrap_or(0.5),
        ),
        _ => (0.5, 0.5),
    };
    let kind = match kind_name {
        "linear" => GradientKind::Linear {
            angle: map.get("angle").and_then(value_to_f32).unwrap_or(180.0),
        },
        "radial" => GradientKind::Radial { center_x, center_y },
        // `angle` is where a conic gradient starts (CSS's `from`, which is
        // a reserved word here).
        "conic" => GradientKind::Conic {
            from: map.get("angle").and_then(value_to_f32).unwrap_or(0.0),
            center_x,
            center_y,
            spin: map.get("spin").and_then(value_to_f32).unwrap_or(0.0),
        },
        _ => return None,
    };
    let stops: Vec<GradientStop> = match map.get("stops") {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|item| {
                let Value::Map(stop) = item else {
                    return None;
                };
                Some(GradientStop {
                    at: stop.get("at").and_then(value_to_f32)?.clamp(0.0, 1.0),
                    color: stop.get("color").and_then(parse_color_value)?,
                })
            })
            .collect(),
        _ => return None,
    };
    (stops.len() >= 2).then_some(Gradient { kind, stops })
}

/// Parse a `transition:` declaration.
///
/// Accepted shapes:
/// - `"spring"` — enable a default spring on every animatable property
/// - `{ background_color: "spring", border: { stiffness: 200, damping: 30 } }`
///   — enable named properties with either a default or custom config
/// - `{ background_color: true }` — equivalent to `"spring"`
fn parse_transition_value(value: &Value) -> Option<TransitionSet> {
    match value {
        Value::String(s) if s == "spring" || s == "default" => {
            let cfg = TransitionConfig::DEFAULT;
            Some(TransitionSet {
                background_color: Some(cfg),
                text_color: Some(cfg),
                border: Some(cfg),
                corners: Some(cfg),
                padding: Some(cfg),
                margin: Some(cfg),
                gap: Some(cfg),
                text_size: Some(cfg),
                opacity: Some(cfg),
                transform: Some(cfg),
                inner_glow: Some(cfg),
                shadow: Some(cfg),
                // A tilt is never left to snap, so the default spring of a
                // blanket `"spring"` would only make it stiffer than the
                // one it already has; leave it on its own.
                tilt: None,
            })
        }
        Value::Map(map) => {
            let mut set = TransitionSet::default();
            for (key, entry_value) in map.iter() {
                let cfg = parse_transition_entry(entry_value)?;
                match key.as_str() {
                    "background_color" => set.background_color = Some(cfg),
                    "text_color" => set.text_color = Some(cfg),
                    "border" => set.border = Some(cfg),
                    // `corner_radius` and `corner_chamfer` are aliases —
                    // both spring the unified per-corner shape field.
                    "corner_radius" | "corner_chamfer" | "corners" => set.corners = Some(cfg),
                    "padding" => set.padding = Some(cfg),
                    "margin" => set.margin = Some(cfg),
                    "gap" => set.gap = Some(cfg),
                    "text_size" => set.text_size = Some(cfg),
                    "opacity" => set.opacity = Some(cfg),
                    "transform" => set.transform = Some(cfg),
                    "inner_glow" => set.inner_glow = Some(cfg),
                    "shadow" => set.shadow = Some(cfg),
                    "tilt" => set.tilt = Some(cfg),
                    _ => {}
                }
            }
            Some(set)
        }
        _ => None,
    }
}

/// Parse the value side of a single transition entry into a
/// `TransitionConfig`. `true` / `"spring"` yield the default; a map with
/// `stiffness` / `damping` yields a tuned spring; an optional `delay`
/// (seconds) holds a freshly created spring at its start value first —
/// the building block for staggered entrances.
fn parse_transition_entry(value: &Value) -> Option<TransitionConfig> {
    match value {
        Value::Boolean(true) => Some(TransitionConfig::DEFAULT),
        Value::String(s) if s == "spring" || s == "default" => Some(TransitionConfig::DEFAULT),
        Value::Map(map) => {
            let mut cfg = TransitionConfig::DEFAULT;
            if let Some(v) = map.get("stiffness").and_then(value_to_f32) {
                cfg.stiffness = v;
            }
            if let Some(v) = map.get("damping").and_then(value_to_f32) {
                cfg.damping = v;
            }
            if let Some(v) = map.get("delay").and_then(value_to_f32) {
                cfg.delay = v.max(0.0);
            }
            Some(cfg)
        }
        _ => None,
    }
}

/// Apply text style properties from a map onto a mutable `TextStyle`.
fn apply_text_style_from_map(style: &mut TextStyle, map: &HashMap<String, Value>) {
    for (key, value) in map {
        match key.as_str() {
            "size" => {
                if let Some(sz) = value_to_f32(value) {
                    style.size = sz;
                }
            }
            "color" => {
                if let Some(c) = parse_color_value(value) {
                    style.color = c;
                }
            }
            "align" => {
                if let Value::String(v) = value {
                    if let Some(a) = parse_text_align(v) {
                        style.align = a;
                    }
                }
            }
            "weight" => {
                if let Value::String(v) = value {
                    match v.to_lowercase().as_str() {
                        "normal" => style.weight = FontWeight::Normal,
                        "bold" => style.weight = FontWeight::Bold,
                        "medium" => style.weight = FontWeight::Medium,
                        "semi_bold" => style.weight = FontWeight::SemiBold,
                        "light" => style.weight = FontWeight::Light,
                        _ => {}
                    }
                }
            }
            "decoration" => {
                if let Value::String(v) = value {
                    match v.to_lowercase().as_str() {
                        "none" => style.decoration = TextDecoration::None,
                        "underline" => style.decoration = TextDecoration::Underline,
                        "strikethrough" => style.decoration = TextDecoration::Strikethrough,
                        _ => {}
                    }
                }
            }
            "width" => {
                if let Some(sz) = parse_size_value(value) {
                    style.width = sz;
                }
            }
            "height" => {
                if let Some(sz) = parse_size_value(value) {
                    style.height = sz;
                }
            }
            "font" => {
                if let Value::String(v) = value {
                    style.font = Some(v.clone());
                }
            }
            "outline" => {
                style.outline = parse_text_outline_value(value);
            }
            // One shadow map, or a list of them painted in order — the
            // pair CSS writes as a tight dark edge under a wide soft halo
            // is the case a single shadow cannot state.
            "shadow" => {
                style.shadows = match value {
                    Value::Array(items) => {
                        items.iter().filter_map(parse_shadow_value).collect()
                    }
                    _ => parse_shadow_value(value).into_iter().collect(),
                };
            }
            "letter_spacing" => {
                if let Some(ls) = value_to_f32(value) {
                    style.letter_spacing = ls;
                }
            }
            // `font_features: { lnum: 1, ss01: true }`: OpenType features
            // by tag, over the runtime's defaults. A value is a number or
            // a bool; a tag that is not four characters cannot name a
            // feature and is dropped.
            "font_features" => {
                if let Value::Map(map) = value {
                    let mut features: Vec<crate::widget::style::FontFeature> = map
                        .iter()
                        .filter(|(tag, _)| tag.len() == 4 && tag.is_ascii())
                        .filter_map(|(tag, v)| {
                            let n = match v {
                                Value::Boolean(b) => *b as i32,
                                Value::Integer(i) => *i as i32,
                                Value::Float(f) => *f as i32,
                                _ => return None,
                            };
                            Some((tag.clone(), n))
                        })
                        .collect();
                    // A map has no order; a sorted list keeps the shaped
                    // run the same from one build to the next.
                    features.sort();
                    style.font_features = features;
                }
            }
            // `transition: { color: <spring> }`, or `"spring"` for the
            // default. Colour is the only key: nothing else a Text draws
            // animates.
            "transition" => {
                style.color_transition = match value {
                    Value::Map(map) => map.get("color").and_then(parse_transition_entry),
                    other => parse_transition_entry(other),
                };
            }
            _ => {}
        }
    }
}

/// Parse a text `outline` value: a map of `{ color, width }`. A bare color
/// value is also accepted and defaults the width to 1px.
fn parse_text_outline_value(value: &Value) -> Option<TextOutline> {
    match value {
        Value::Map(map) => {
            let color = map.get("color").and_then(parse_color_value)?;
            let width = map.get("width").and_then(value_to_f32).unwrap_or(1.0);
            Some(TextOutline { color, width })
        }
        _ => parse_color_value(value).map(|color| TextOutline { color, width: 1.0 }),
    }
}

pub(crate) fn parse_size_value(value: &Value) -> Option<Size> {
    match value {
        Value::Float(f) => Some(Size::Fixed(*f as f32)),
        Value::Integer(i) => Some(Size::Fixed(*i as f32)),
        Value::String(s) => match s.to_lowercase().as_str() {
            "shrink" => Some(Size::Shrink),
            "grow" => Some(Size::Grow(1.0)),
            _ => None,
        },
        // Weighted grow: `{ grow: 2 }` claims twice the share of free space a
        // bare `"grow"` (basis 1.0) does — the basis is distributed
        // proportionally among grow siblings. Lets authors express fractional
        // splits (a `1` column beside a `2` column = a 1/3 : 2/3 layout).
        Value::Map(map) => map
            .get("grow")
            .and_then(|v| match v {
                Value::Float(f) => Some(*f as f32),
                Value::Integer(i) => Some(*i as f32),
                _ => None,
            })
            .map(Size::Grow),
        _ => None,
    }
}

pub(crate) fn parse_spacing_value(value: &Value) -> Option<Spacing> {
    match value {
        Value::Float(f) => Some(Spacing::all(*f as f32)),
        Value::Integer(i) => Some(Spacing::all(*i as f32)),
        Value::Map(map) => {
            let top = get_float_from_map(map, "top", 0.0);
            let right = get_float_from_map(map, "right", 0.0);
            let bottom = get_float_from_map(map, "bottom", 0.0);
            let left = get_float_from_map(map, "left", 0.0);
            Some(Spacing::new(top, right, bottom, left))
        }
        _ => None,
    }
}

fn create_flex_widget(
    registry: &WidgetRegistry,
    runtime: &Arc<Mutex<Runtime>>,
    descriptor: &WidgetDescriptor,
) -> Result<WidgetRef, BridgeError> {
    let mut flex_widget = FlexWidget::new();

    // Phase 2 lifecycle: the descriptor carries the call-stack
    // path that was active when its Widget opcode ran. We use it
    // to identify which lifecycle hooks (unmount, effects) this
    // widget "owns" for drain-time flushing. The capture has to
    // happen at descriptor-build time (in the VM) because
    // execute_module returns with an empty call_stack.
    flex_widget.owned_path_prefix = descriptor.owned_path.clone();

    // block_interactions: when false, clicks are only "handled" if a child
    // or listener handled them. Unsaid, it is `false` under pass-through.
    flex_widget.block_interactions = block_interactions_of(descriptor);
    let pass_through = pass_through_of(descriptor);
    flex_widget.disabled = flag(descriptor, "disabled");
    if let Some(Value::Boolean(b)) = descriptor.properties.get("hover_with_parent") {
        flex_widget.hover_with_parent = *b;
    }

    let mut style = FlexStyle::default();

    let mut children = Vec::new();

    // Event handlers (e.g. `mouse_down: fn () { ... }`)
    register_event_listener(
        &mut flex_widget.event_listeners,
        &descriptor.properties,
        runtime,
        "mouse_down",
    )?;
    register_event_listener(
        &mut flex_widget.event_listeners,
        &descriptor.properties,
        runtime,
        "mouse_up",
    )?;
    register_event_listener(
        &mut flex_widget.event_listeners,
        &descriptor.properties,
        runtime,
        "mouse_enter",
    )?;
    register_event_listener(
        &mut flex_widget.event_listeners,
        &descriptor.properties,
        runtime,
        "mouse_leave",
    )?;

    // Phase 3 M2: contextmenu fires on right-click (the host's
    // input pump distinguishes left/right). Standard listener
    // shape — closure with no args.
    register_event_listener(
        &mut flex_widget.event_listeners,
        &descriptor.properties,
        runtime,
        "contextmenu",
    )?;

    // Phase 3 M1: drag event listeners. drag_start / drag_move
    // / drag_end fire with a Value argument (the drag payload),
    // matching the input pump's `dispatch_drag_*` API.
    register_drag_event_listener(
        &mut flex_widget.event_listeners,
        &descriptor.properties,
        runtime,
        "drag_start",
    )?;
    register_drag_event_listener(
        &mut flex_widget.event_listeners,
        &descriptor.properties,
        runtime,
        "drag_move",
    )?;
    register_drag_event_listener(
        &mut flex_widget.event_listeners,
        &descriptor.properties,
        runtime,
        "drag_end",
    )?;

    // `keydown: { ctrl_k: fn () {…}, escape: fn () {…} }` — a map of
    // chord → handler. Keys are identifiers, so the joiner is `_`; the
    // chord is normalised (`keys::normalize`) and a spelling that names
    // no key is refused here rather than left as a listener that never
    // fires.
    if let Some(value) = descriptor.properties.get("keydown") {
        match value {
            Value::Map(map) => {
                for (spelling, handler) in map.iter() {
                    let chord = crate::widget::keys::normalize(spelling).map_err(|why| {
                        BridgeError::InvalidPropertyType("keydown".to_string(), why)
                    })?;
                    match make_event_listener(handler, runtime, "keydown") {
                        Some(listener) => flex_widget
                            .key_listeners
                            .entry(chord)
                            .or_default()
                            .push(listener),
                        None => {
                            return Err(BridgeError::InvalidPropertyType(
                                "keydown".to_string(),
                                format!(
                                    "Expected a closure for chord {:?}, got {:?}",
                                    spelling, handler
                                ),
                            ))
                        }
                    }
                }
            }
            other => {
                return Err(BridgeError::InvalidPropertyType(
                    "keydown".to_string(),
                    format!(
                        "Flex expects 'keydown' as a map of chord → closure \
                         (e.g. {{ ctrl_k: fn () {{ … }} }}); got {:?}",
                        other
                    ),
                ));
            }
        }
    }

    // Phase 3 M1: drag-source / drop-target properties.
    // An empty string declares no source: masque has no null literal, and a
    // document that draws one widget for both "may be picked up" and "may
    // not" needs a value that means *not this one* (`drag_gesture` rule 1).
    match descriptor.properties.get("drag_payload") {
        None | Some(Value::Void) => {}
        Some(Value::String(s)) if s.is_empty() => {}
        Some(payload) => flex_widget.drag_payload = Some(payload.clone()),
    }
    if let Some(Value::Float(dz)) = descriptor.properties.get("drag_dead_zone") {
        flex_widget.drag_dead_zone = Some(*dz as f32);
    } else if let Some(Value::Integer(dz)) = descriptor.properties.get("drag_dead_zone") {
        flex_widget.drag_dead_zone = Some(*dz as f32);
    }
    if let Some(value) = descriptor.properties.get("accepts_drop") {
        if let Some(predicate) = make_accepts_drop_predicate(value, runtime) {
            flex_widget.accepts_drop_predicate = Some(predicate);
        } else {
            return Err(BridgeError::InvalidPropertyType(
                "accepts_drop".to_string(),
                format!("Expected Closure, got {:?}", value),
            ));
        }
    }
    // Phase 3 M2: drag_preview accepts a single widget. The
    // host renderer pulls it out via `Widget::drag_preview`
    // when this widget is the drag origin and paints it
    // attached to the cursor.
    if let Some(Value::Widget(child_widget)) = descriptor.properties.get("drag_preview") {
        let preview_ref =
            widget_value_to_widget_ref(registry, runtime, &Value::Widget(child_widget.clone()))?;
        flex_widget.drag_preview = Some(preview_ref);
    }

    with_pass_through(pass_through, || -> Result<(), BridgeError> {
        if let Some(value) = descriptor.properties.get("children") {
            if let Value::Array(children_array) = value {
                for child_value in children_array.iter() {
                    if let Value::Widget(child_widget) = child_value {
                        let child_ref = widget_value_to_widget_ref(
                            registry,
                            runtime,
                            &Value::Widget(child_widget.clone()),
                        )?;
                        children.push(child_ref);
                    }
                }
            } else if let Value::Widget(child_widget) = value {
                let child_ref = widget_value_to_widget_ref(
                    registry,
                    runtime,
                    &Value::Widget(child_widget.clone()),
                )?;
                children.push(child_ref);
            }
        }
        Ok(())
    })?;

    if let Some(style_map) = optional_style_map(descriptor) {
        apply_flex_style_from_map(&mut style, style_map);
    }
    // `selected` and `disabled` are the document's to say, so they are the
    // resting style rather than a state the pointer moves through.
    let style = resting_style(descriptor, &style, apply_flex_style_from_map);

    // Declared style is the authored target; `style` is kept in sync and
    // is what layout/rendering observes. Only diverges mid-transition.
    flex_widget.declared_style = style.clone();
    flex_widget.style = style;

    // The interaction states, over the resting style: focus within, then
    // hover, then pressed. A disabled widget has none — it does not
    // answer to the pointer or to focus.
    if !flex_widget.disabled {
        let hover = hover_maps(descriptor);
        flex_widget.interaction = crate::widget::flex_widget::InteractionStyles::build(
            &flex_widget.declared_style,
            [
                state_map(descriptor, "focused").map(|m| vec![m]),
                (!hover.is_empty()).then_some(hover),
                state_map(descriptor, "pressed").map(|m| vec![m]),
            ],
            |style, maps| {
                for map in maps {
                    apply_flex_style_from_map(style, map);
                }
            },
        );
    }

    // `initial:` — style the widget is born with. Defaults to the
    // declared style as a base so unspecified fields are sensible;
    // fields present in the initial map override.
    if let Some(initial_map) = optional_map_property(descriptor, "initial") {
        let mut initial_style = flex_widget.declared_style.clone();
        apply_flex_style_from_map(&mut initial_style, initial_map);
        flex_widget.initial_style = Some(initial_style);
    }

    // `exit:` — style the widget animates toward while leaving the tree.
    if let Some(exit_map) = optional_map_property(descriptor, "exit") {
        let mut exit_style = flex_widget.declared_style.clone();
        apply_flex_style_from_map(&mut exit_style, exit_map);
        flex_widget.exit_style = Some(exit_style);
    }

    // `cycle:` — breathe toward a peak and back, forever.
    if let Some(cycle_map) = optional_map_property(descriptor, "cycle") {
        flex_widget.cycle = parse_cycle_value(cycle_map);
    }

    // Optional stable identity. Accepts strings, or numbers stringified,
    // so templates can write `key: index` or `key: "header"`.
    if let Some(key_value) = descriptor.properties.get("key") {
        flex_widget.key = key_to_string(key_value);
    }

    for child in children {
        flex_widget.add_child(child);
    }

    // Apply any declared entry transition last so initial_style
    // overrides `style` on the first frame and springs start moving
    // toward `declared_style` on the next tick.
    flex_widget.apply_entry_transition();

    // Construction is a group moment: children were built above (their
    // entry springs are armed), so a declared `stagger:` offsets each
    // child's subtree into the cascade now. Reconcile strips this from
    // any child that ends up mounting individually.
    flex_widget.apply_child_stagger_offsets();

    Ok(Arc::new(Mutex::new(flex_widget)))
}

fn key_to_string(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Integer(i) => Some(i.to_string()),
        Value::Float(f) => Some(f.to_string()),
        Value::Boolean(b) => Some(b.to_string()),
        _ => None,
    }
}

/// Build a `Presence` widget. Recognized properties:
/// - `key`: the generation discriminator. When this changes across
///   reconciles, the current content begins exiting and the new content
///   is held as pending until exits settle.
/// - `children`: the content to mount. Accepts a single Widget or an
///   Array of Widgets.
/// - `mode`: `pop` (default) or `wait` — see [`PresenceMode`].
/// - `stack`: lay the generation's children on top of one another rather
///   than in a flow. The last child declared paints over the rest and is
///   offered a press first. What the outlet renders two visible views
///   with (`APPLICATION.md` §6.7); sizing still measures as
///   a flow, so a stacking Presence wants the default `grow` box.
/// - `style`: optional overrides applied to the inner Flex (same shape
///   as `Flex { style: ... }`). Defaults are `Grow × Grow` column;
///   override `width`/`height` when wrapping shrink-sized content in a
///   shrink-sized parent.
fn create_presence_widget(
    registry: &WidgetRegistry,
    runtime: &Arc<Mutex<Runtime>>,
    descriptor: &WidgetDescriptor,
) -> Result<WidgetRef, BridgeError> {
    let mut presence = PresenceWidget::new();

    if let Some(value) = descriptor.properties.get("key") {
        presence.generation_key = key_to_string(value);
    }

    if let Some(value) = descriptor.properties.get("mode") {
        match value {
            Value::String(name) => match name.as_str() {
                "pop" => presence.mode = PresenceMode::Pop,
                "wait" => presence.mode = PresenceMode::Wait,
                other => {
                    return Err(BridgeError::InvalidPropertyType(
                        "mode".to_string(),
                        format!(
                            "Presence expects 'mode' to be one of: pop, wait. Got: {:?}",
                            other
                        ),
                    ));
                }
            },
            other => {
                return Err(BridgeError::InvalidPropertyType(
                    "mode".to_string(),
                    format!("Presence expects 'mode' as a string; got {:?}", other),
                ));
            }
        }
    }

    if let Some(value) = descriptor.properties.get("stack") {
        match value {
            Value::Boolean(stack) => presence.inner.stack = *stack,
            other => {
                return Err(BridgeError::InvalidPropertyType(
                    "stack".to_string(),
                    format!("Presence expects 'stack' as a bool; got {:?}", other),
                ));
            }
        }
    }

    if let Some(style_map) = optional_style_map(descriptor) {
        apply_flex_style_from_map(&mut presence.inner.declared_style, style_map);
        presence.inner.style = presence.inner.declared_style.clone();
    }

    // A Presence never blocks by itself; `pass_through` is what it hands
    // to the content it swaps.
    let pass_through = pass_through_of(descriptor);
    let mut children: Vec<WidgetRef> = Vec::new();
    with_pass_through(pass_through, || -> Result<(), BridgeError> {
        if let Some(value) = descriptor.properties.get("children") {
            match value {
                Value::Array(children_array) => {
                    for child_value in children_array.iter() {
                        if let Value::Widget(child_widget) = child_value {
                            let child_ref = widget_value_to_widget_ref(
                                registry,
                                runtime,
                                &Value::Widget(child_widget.clone()),
                            )?;
                            children.push(child_ref);
                        }
                    }
                }
                Value::Widget(child_widget) => {
                    let child_ref = widget_value_to_widget_ref(
                        registry,
                        runtime,
                        &Value::Widget(child_widget.clone()),
                    )?;
                    children.push(child_ref);
                }
                _ => {}
            }
        }
        Ok(())
    })?;
    presence.inner.children = children;

    Ok(Arc::new(Mutex::new(presence)))
}

/// Phase 2 Portal builder, extended in Phase 2.5 M0 with the
/// `layer` property:
/// - `layer: string` — one of `main`, `overlay-modal`,
///   `popover`, `tooltip`, `toast`, `cursor-attached`.
///   Defaults to `overlay-modal` (Phase 2 backward-compat).
/// - `open: bool` (default false)
/// - `focus_trap: bool` (default false)
/// - `children: array<widget>` (default empty)
///
/// Anchoring (seats the subtree at a host-set viewport point
/// instead of at its declared slot):
/// - `anchor: string` — a host anchor id, or one of two reserved
///   words: `"parent"` (the laid-out box of the widget the Portal is
///   declared in) and `"press"` (the point of the last pointer press —
///   a `mouse_down` or a `contextmenu` — which is where a context
///   menu opens; `crate::widget::PRESS_ANCHOR`). Other `__`-prefixed
///   ids are reserved for the runtime. A host or press anchor is
///   mutually exclusive with `focus_trap: true`.
/// - `anchor_policy: string` — `raw`, `clamp` (default), `flip`.
/// - `anchor_offset: { x, y }` — nudge applied before the policy;
///   either component may be omitted.
///
/// `children` MUST be an array (or a single widget that we
/// promote to a 1-element array). Anything else triggers
/// design diagnostic #3.
fn create_portal_widget(
    registry: &WidgetRegistry,
    runtime: &Arc<Mutex<Runtime>>,
    descriptor: &WidgetDescriptor,
) -> Result<WidgetRef, BridgeError> {
    let mut portal = crate::widget::portal_widget::PortalWidget::new();
    portal.owned_path_prefix = descriptor.owned_path.clone();

    // Phase 2.5 M0: layer property.
    if let Some(value) = descriptor.properties.get("layer") {
        match value {
            Value::String(name) => {
                match crate::widget::portal_layer::PortalLayer::from_source_name(name) {
                    Some(layer) => portal.layer = layer,
                    None => {
                        return Err(BridgeError::InvalidPropertyType(
                            "layer".to_string(),
                            format!(
                                "Portal expects 'layer' to be one of: {}. Got: {:?}",
                                crate::widget::portal_layer::PortalLayer::all_names_for_diagnostic(
                                ),
                                name
                            ),
                        ));
                    }
                }
            }
            other => {
                return Err(BridgeError::InvalidPropertyType(
                    "layer".to_string(),
                    format!("Portal expects 'layer' as a string; got {:?}", other),
                ));
            }
        }
    }

    if let Some(value) = descriptor.properties.get("open") {
        match value {
            Value::Boolean(b) => portal.open = *b,
            Value::String(s) if s == "hover" => portal.open_on_hover = true,
            other => {
                return Err(BridgeError::InvalidPropertyType(
                    "open".to_string(),
                    format!(
                        "Portal expects 'open' as a boolean or \"hover\"; got {:?}",
                        other
                    ),
                ));
            }
        }
    }

    // Phase 2.5 M1: cursor property. "free" / "inherit"
    // override the layer's default cursor preference. Omitted
    // → use layer default (OverlayModal/Popover → Free,
    // others → Inherit).
    if let Some(value) = descriptor.properties.get("cursor") {
        match value {
            Value::String(s) => {
                use crate::widget::portal_layer::CursorPreference;
                match s.as_str() {
                    "free" => portal.cursor = Some(CursorPreference::Free),
                    "inherit" => portal.cursor = Some(CursorPreference::Inherit),
                    other => {
                        return Err(BridgeError::InvalidPropertyType(
                            "cursor".to_string(),
                            format!(
                                "Portal expects 'cursor' to be \"free\" or \"inherit\"; got {:?}",
                                other
                            ),
                        ));
                    }
                }
            }
            other => {
                return Err(BridgeError::InvalidPropertyType(
                    "cursor".to_string(),
                    format!("Portal expects 'cursor' as a string; got {:?}", other),
                ));
            }
        }
    }

    if let Some(value) = descriptor.properties.get("focus_trap") {
        match value {
            Value::Boolean(b) => portal.focus_trap = *b,
            other => {
                return Err(BridgeError::InvalidPropertyType(
                    "focus_trap".to_string(),
                    format!("Portal expects 'focus_trap' as a boolean; got {:?}", other),
                ));
            }
        }
    }

    // Anchored portals: `anchor` names a host-set point that
    // replaces the portal's declared slot as the subtree's
    // viewport origin. `anchor_policy` and `anchor_offset` are
    // inert without it, but are still validated — a typo in a
    // property that "does nothing today" is exactly how the
    // `position: "relative"` silent no-op happened.
    if let Some(value) = descriptor.properties.get("anchor") {
        match value {
            Value::String(id) if id.is_empty() => {
                return Err(BridgeError::InvalidPropertyType(
                    "anchor".to_string(),
                    "Portal expects 'anchor' as a non-empty string id".to_string(),
                ));
            }
            // `__`-prefixed ids are the runtime's own (the drag
            // preview lives at `__drag_preview`). Reserving the
            // prefix keeps a userspace portal from silently
            // teleporting onto runtime-owned chrome.
            Value::String(id) if id.starts_with("__") => {
                return Err(BridgeError::InvalidPropertyType(
                    "anchor".to_string(),
                    format!(
                        "Portal 'anchor' ids beginning with \"__\" are reserved for the \
                         runtime; got {:?}",
                        id
                    ),
                ));
            }
            // Two reserved words. "parent": seat against the widget
            // this Portal was declared inside. "press": seat at the
            // last pointer press, which the runtime records under
            // `PRESS_ANCHOR` — a context menu's anchor, spelt without
            // the host passing a point. A host anchor cannot be called
            // either; the builder takes them first.
            Value::String(id) if id == "parent" => portal.anchor_parent = true,
            Value::String(id) if id == "press" => {
                portal.anchor = Some(crate::widget::PRESS_ANCHOR.to_string())
            }
            Value::String(id) => portal.anchor = Some(id.clone()),
            other => {
                return Err(BridgeError::InvalidPropertyType(
                    "anchor".to_string(),
                    format!("Portal expects 'anchor' as a string; got {:?}", other),
                ));
            }
        }
    }

    if let Some(value) = descriptor.properties.get("anchor_policy") {
        match value {
            Value::String(name) => {
                match crate::widget::portal_layer::AnchorPolicy::from_source_name(name) {
                    Some(policy) => portal.anchor_policy = policy,
                    None => {
                        return Err(BridgeError::InvalidPropertyType(
                            "anchor_policy".to_string(),
                            format!(
                                "Portal expects 'anchor_policy' to be one of: {}. Got: {:?}",
                                crate::widget::portal_layer::AnchorPolicy::all_names_for_diagnostic(
                                ),
                                name
                            ),
                        ));
                    }
                }
            }
            other => {
                return Err(BridgeError::InvalidPropertyType(
                    "anchor_policy".to_string(),
                    format!(
                        "Portal expects 'anchor_policy' as a string; got {:?}",
                        other
                    ),
                ));
            }
        }
    }

    if let Some(value) = descriptor.properties.get("anchor_offset") {
        match value {
            Value::Map(map) => {
                // Both components optional: `{ y: 22 }` is a
                // perfectly reasonable "below the pointer, not
                // beside it".
                let mut offset = (0.0, 0.0);
                for (axis, slot) in [("x", 0), ("y", 1)] {
                    if let Some(component) = map.get(axis) {
                        match value_to_f32(component) {
                            Some(n) if slot == 0 => offset.0 = n,
                            Some(n) => offset.1 = n,
                            None => {
                                return Err(BridgeError::InvalidPropertyType(
                                    "anchor_offset".to_string(),
                                    format!(
                                        "Portal expects 'anchor_offset.{}' as a number; got {:?}",
                                        axis, component
                                    ),
                                ));
                            }
                        }
                    }
                }
                portal.anchor_offset = offset;
            }
            other => {
                return Err(BridgeError::InvalidPropertyType(
                    "anchor_offset".to_string(),
                    format!(
                        "Portal expects 'anchor_offset' as a map with 'x' / 'y'; got {:?}",
                        other
                    ),
                ));
            }
        }
    }

    // `backdrop:` — this entry's press policy, overriding the layer's
    // default. Validated like `layer`: an unknown name is an error,
    // not a silent fallback.
    if let Some(value) = descriptor.properties.get("backdrop") {
        match value {
            Value::String(name) => {
                match crate::widget::portal_layer::BackdropPolicy::from_source_name(name) {
                    Some(policy) => portal.backdrop = Some(policy),
                    None => {
                        return Err(BridgeError::InvalidPropertyType(
                            "backdrop".to_string(),
                            format!(
                                "Portal expects 'backdrop' to be one of: {}. Got: {:?}",
                                crate::widget::portal_layer::BackdropPolicy::all_names_for_diagnostic(),
                                name
                            ),
                        ));
                    }
                }
            }
            other => {
                return Err(BridgeError::InvalidPropertyType(
                    "backdrop".to_string(),
                    format!("Portal expects 'backdrop' as a string; got {:?}", other),
                ));
            }
        }
    }

    // `dismiss: fn () {…}` — fired when a press lands outside this
    // portal's content under a `dismiss` policy.
    {
        let mut listeners: HashMap<String, Vec<Box<dyn Fn(&Event)>>> = HashMap::new();
        register_event_listener(&mut listeners, &descriptor.properties, runtime, "dismiss")?;
        portal.dismiss_listeners = listeners.remove("dismiss").unwrap_or_default();
    }

    // A focus-trapping modal that follows a host-computed point
    // is a design error: the trap gates input to a subtree whose
    // position the user can't predict, and a host that stops
    // setting the anchor leaves the trap live over nothing on
    // screen. Reject the combination rather than let it ship.
    // `anchor: "parent"` is not that case — the frame it seats
    // against is the walk's own and cannot go missing.
    if portal.anchor.is_some() && portal.focus_trap {
        return Err(BridgeError::InvalidPropertyType(
            "anchor".to_string(),
            "Portal cannot combine 'anchor' with 'focus_trap: true' — a focus trap that \
             follows a host-set point can strand input over chrome the user can't reach"
                .to_string(),
        ));
    }

    // A portal's content is seated in a layer of its own — a popover, a
    // modal, a tooltip — and does not inherit the pass-through of the
    // container it is declared in: a dialog opened from a click-through
    // HUD still takes its clicks.
    let mut children: Vec<WidgetRef> = Vec::new();
    with_pass_through(false, || -> Result<(), BridgeError> {
        if let Some(value) = descriptor.properties.get("children") {
            match value {
                Value::Array(children_array) => {
                    for child_value in children_array.iter() {
                        match child_value {
                            Value::Widget(child_widget) => {
                                let child_ref = widget_value_to_widget_ref(
                                    registry,
                                    runtime,
                                    &Value::Widget(child_widget.clone()),
                                )?;
                                children.push(child_ref);
                            }
                            other => {
                                return Err(BridgeError::InvalidPropertyType(
                                    "children".to_string(),
                                    format!(
                                        "Portal expects 'children' (array of widgets); \
                                         got non-widget element {:?}",
                                        other
                                    ),
                                ));
                            }
                        }
                    }
                }
                // Single widget: promote to a 1-element array.
                Value::Widget(child_widget) => {
                    let child_ref = widget_value_to_widget_ref(
                        registry,
                        runtime,
                        &Value::Widget(child_widget.clone()),
                    )?;
                    children.push(child_ref);
                }
                other => {
                    return Err(BridgeError::InvalidPropertyType(
                        "children".to_string(),
                        format!(
                            "Portal expects 'children' (array of widgets); got {:?}",
                            other
                        ),
                    ));
                }
            }
        }
        Ok(())
    })?;
    // A hover-opened portal holds its content out of the tree until the
    // first hover mounts it.
    if portal.open_on_hover {
        portal.set_resting(children);
    } else {
        portal.inner.children = children;
    }

    Ok(Arc::new(Mutex::new(portal)))
}

fn create_text_widget(
    _runtime: &Arc<Mutex<Runtime>>,
    descriptor: &WidgetDescriptor,
) -> Result<WidgetRef, BridgeError> {
    let style_props = optional_style_map(descriptor);

    // `spans: [{ text, color }]` lays inline runs as one paragraph; the
    // widget's `text` is then their text joined, and `text` may be left
    // out.
    let spans: Vec<TextSpan> = match descriptor.properties.get("spans") {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|item| {
                let Value::Map(span) = item else {
                    return None;
                };
                let text = match span.get("text") {
                    Some(Value::String(s)) => s.clone(),
                    Some(Value::Integer(i)) => i.to_string(),
                    Some(Value::Float(f)) => f.to_string(),
                    _ => return None,
                };
                Some(TextSpan { text, color: span.get("color").and_then(parse_color_value) })
            })
            .collect(),
        Some(_) => {
            return Err(BridgeError::InvalidPropertyType(
                "spans".to_string(),
                "Expected an Array of { text, color } maps".to_string(),
            ));
        }
        None => Vec::new(),
    };
    let text = match (descriptor.properties.get("text"), spans.is_empty()) {
        (_, false) => crate::widget::text_widget::joined(&spans),
        (None, true) => {
            if descriptor.properties.contains_key("spans") {
                String::new()
            } else {
                return Err(BridgeError::MissingProperty("text".to_string()));
            }
        }
        (Some(text_value), true) => match text_value {
            Value::String(s) => s.clone(),
            Value::Integer(i) => i.to_string(),
            Value::Float(f) => f.to_string(),
            Value::Boolean(b) => b.to_string(),
            _ => {
                return Err(BridgeError::InvalidPropertyType(
                    "text".to_string(),
                    "Expected String, Integer, Float, or Boolean".to_string(),
                ));
            }
        },
    };

    let mut text_widget = TextWidget::new(text);
    text_widget.spans = spans;
    // Default to shrink along both axes for text widgets.
    let mut style = TextStyle::default();
    style.width = Size::Shrink;
    style.height = Size::Shrink;

    if let Some(style_map) = style_props {
        apply_text_style_from_map(&mut style, style_map);
    }
    // `selected` and `disabled` rest the text in their states' styles, and
    // a disabled text takes no hover — the same order a `Flex` uses.
    text_widget.style = resting_style(descriptor, &style, apply_text_style_from_map);

    let hover = hover_maps(descriptor);
    if !hover.is_empty() && !flag(descriptor, "disabled") {
        let mut hover_style = text_widget.style.clone();
        for map in hover {
            apply_text_style_from_map(&mut hover_style, map);
        }
        text_widget.hover_style = Some(hover_style);
    }
    if let Some(Value::Boolean(b)) = descriptor.properties.get("hover_with_parent") {
        text_widget.hover_with_parent = *b;
    }

    Ok(Arc::new(Mutex::new(text_widget)))
}

fn create_text_input_widget(
    runtime: &Arc<Mutex<Runtime>>,
    descriptor: &WidgetDescriptor,
) -> Result<WidgetRef, BridgeError> {
    let mut text_input = TextInputWidget::new();

    // Build styles
    let mut style = FlexStyle::default();
    let mut text_style = TextStyle::default();

    // `value` is required and lives at the root (not in `style`).
    let value_value = descriptor
        .properties
        .get("value")
        .ok_or_else(|| BridgeError::MissingProperty("value".to_string()))?;
    match value_value {
        Value::String(s) => text_input.set_value(s.clone()),
        _ => {
            return Err(BridgeError::InvalidPropertyType(
                "value".to_string(),
                "Expected String".to_string(),
            ))
        }
    }

    // Event handlers (e.g. `on_change: fn (value) { ... }`, `mouse_down: fn () { ... }`)
    register_event_listener_with_arg(
        &mut text_input.event_listeners,
        &descriptor.properties,
        runtime,
        "on_change",
    )?;
    register_event_listener_with_arg(
        &mut text_input.event_listeners,
        &descriptor.properties,
        runtime,
        "on_submit",
    )?;
    register_event_listener_with_arg(
        &mut text_input.event_listeners,
        &descriptor.properties,
        runtime,
        "on_blur",
    )?;
    register_event_listener(
        &mut text_input.event_listeners,
        &descriptor.properties,
        runtime,
        "mouse_down",
    )?;

    // `placeholder:` — shown while the value is empty and the field is
    // not focused.
    if let Some(value) = descriptor.properties.get("placeholder") {
        match value {
            Value::String(s) => text_input.placeholder = s.clone(),
            other => {
                return Err(BridgeError::InvalidPropertyType(
                    "placeholder".to_string(),
                    format!(
                        "TextInput expects 'placeholder' as a string; got {:?}",
                        other
                    ),
                ));
            }
        }
    }
    register_event_listener(
        &mut text_input.event_listeners,
        &descriptor.properties,
        runtime,
        "mouse_up",
    )?;

    // `multiline:` — whether long text wraps onto further lines. Unset, a
    // `height: "shrink"` field wraps and any other height is one line;
    // `true` wraps at a fixed height too, scrolling the lines to the caret.
    if let Some(value) = descriptor.properties.get("multiline") {
        match value {
            Value::Boolean(b) => text_input.multiline = Some(*b),
            other => {
                return Err(BridgeError::InvalidPropertyType(
                    "multiline".to_string(),
                    format!("TextInput expects 'multiline' as a bool; got {:?}", other),
                ));
            }
        }
    }

    if let Some(style_map) = optional_style_map(descriptor) {
        apply_flex_style_from_map(&mut style, style_map);
        apply_text_style_from_map(&mut text_style, style_map);
    }

    text_input.style = style;
    text_input.text_style = text_style;

    if let Some(hover_map) = optional_hover_style_map(descriptor) {
        let mut hover_style = text_input.style.clone();
        apply_flex_style_from_map(&mut hover_style, hover_map);
        text_input.hover_style = Some(hover_style);
        let mut hover_text_style = text_input.text_style.clone();
        apply_text_style_from_map(&mut hover_text_style, hover_map);
        text_input.hover_text_style = Some(hover_text_style);
    }

    // `focus_style:` — applied while this input is the active focus
    // target. Built off the base style so the author only has to spell
    // the fields that change (typically the border).
    if let Some(focus_map) = optional_map_property(descriptor, "focus_style") {
        let mut focus_style = text_input.style.clone();
        apply_flex_style_from_map(&mut focus_style, focus_map);
        text_input.focus_style = Some(focus_style);
        let mut focus_text_style = text_input.text_style.clone();
        apply_text_style_from_map(&mut focus_text_style, focus_map);
        text_input.focus_text_style = Some(focus_text_style);
    }

    Ok(Arc::new(Mutex::new(text_input)))
}

/// Build a `Slider`. Recognised properties:
/// - `value` (**required**, number): the controlled value. The document
///   supplies it every render; the widget reports what the pointer asked
///   for and never keeps a value the document did not write back.
/// - `min` / `max` (numbers, default `0` / `1`).
/// - `step` (number, optional): snaps reported values to `min + n·step`.
///   Must be positive.
/// - `on_change: fn (value)` — every change while the button is held, and
///   on a key step. `on_commit: fn (value)` — the release, and a key step.
/// - `style`: the flex style map for the box. `shrink` is 160 × 16 plus
///   insets.
/// - `track_color` / `fill_color` / `thumb_color`: colour maps.
fn create_slider_widget(
    runtime: &Arc<Mutex<Runtime>>,
    descriptor: &WidgetDescriptor,
) -> Result<WidgetRef, BridgeError> {
    let mut slider = SliderWidget::new();

    let number = |name: &str| -> Result<Option<f32>, BridgeError> {
        match descriptor.properties.get(name) {
            None => Ok(None),
            Some(v) => value_to_f32(v).map(Some).ok_or_else(|| {
                BridgeError::InvalidPropertyType(
                    name.to_string(),
                    format!("Slider expects '{}' as a number; got {:?}", name, v),
                )
            }),
        }
    };
    slider.value =
        number("value")?.ok_or_else(|| BridgeError::MissingProperty("value".to_string()))?;
    if let Some(min) = number("min")? {
        slider.min = min;
    }
    if let Some(max) = number("max")? {
        slider.max = max;
    }
    if let Some(step) = number("step")? {
        if step <= 0.0 {
            return Err(BridgeError::InvalidPropertyType(
                "step".to_string(),
                format!("Slider expects 'step' to be positive; got {}", step),
            ));
        }
        slider.step = Some(step);
    }
    // The value the document supplied, seen through its own grid and
    // range, so the thumb never sits where a report could not put it.
    slider.value = slider.snap(slider.value);

    for name in ["on_change", "on_commit"] {
        register_drag_event_listener(
            &mut slider.event_listeners,
            &descriptor.properties,
            runtime,
            name,
        )?;
    }

    if let Some(style_map) = optional_style_map(descriptor) {
        apply_flex_style_from_map(&mut slider.style, style_map);
    }

    for (name, slot) in [
        ("track_color", &mut slider.track_color),
        ("fill_color", &mut slider.fill_color),
        ("thumb_color", &mut slider.thumb_color),
    ] {
        if let Some(value) = descriptor.properties.get(name) {
            match parse_color_value(value) {
                Some(color) => *slot = color,
                None => {
                    return Err(BridgeError::InvalidPropertyType(
                        name.to_string(),
                        format!("Slider expects '{}' as a colour; got {:?}", name, value),
                    ))
                }
            }
        }
    }

    Ok(Arc::new(Mutex::new(slider)))
}

/// Build a `Pad` ([`PadWidget`]). Recognised properties:
/// - `x` / `y` (**required**, numbers): the controlled value.
/// - `x_min` / `x_max` / `y_min` / `y_max` (numbers, default `-1` / `1`).
///   `y` runs bottom to top.
/// - `shape`: `"rect"` (default) or `"disc"`, the circle inscribed in
///   the box.
/// - `rest: { x, y }` (optional): where a double-click returns the value.
/// - `on_change: fn (v: map)` — `{ x, y }` on every change while the
///   button is held, and on a key step. `on_commit: fn (v: map)` — the
///   release, a double-click's reset, and a key step.
/// - `style`: the flex style map for the box. `shrink` is 160 × 160 plus
///   insets.
/// - `dot_color` / `ring_color`: colour maps.
fn create_pad_widget(
    runtime: &Arc<Mutex<Runtime>>,
    descriptor: &WidgetDescriptor,
) -> Result<WidgetRef, BridgeError> {
    let mut pad = PadWidget::new();

    let number = |name: &str| -> Result<Option<f32>, BridgeError> {
        match descriptor.properties.get(name) {
            None => Ok(None),
            Some(v) => value_to_f32(v).map(Some).ok_or_else(|| {
                BridgeError::InvalidPropertyType(
                    name.to_string(),
                    format!("Pad expects '{}' as a number; got {:?}", name, v),
                )
            }),
        }
    };
    pad.x = number("x")?.ok_or_else(|| BridgeError::MissingProperty("x".to_string()))?;
    pad.y = number("y")?.ok_or_else(|| BridgeError::MissingProperty("y".to_string()))?;
    for (name, slot) in [
        ("x_min", &mut pad.x_min),
        ("x_max", &mut pad.x_max),
        ("y_min", &mut pad.y_min),
        ("y_max", &mut pad.y_max),
    ] {
        if let Some(v) = number(name)? {
            *slot = v;
        }
    }
    match descriptor.properties.get("shape") {
        None => {}
        Some(Value::String(s)) if s == "rect" => pad.shape = PadShape::Rect,
        Some(Value::String(s)) if s == "disc" => pad.shape = PadShape::Disc,
        Some(other) => {
            return Err(BridgeError::InvalidPropertyType(
                "shape".to_string(),
                format!("Pad expects 'shape' to be \"rect\" or \"disc\"; got {:?}", other),
            ))
        }
    }
    match descriptor.properties.get("rest") {
        None => {}
        Some(Value::Map(map)) => {
            let axis = |k: &str| map.get(k).and_then(value_to_f32);
            match (axis("x"), axis("y")) {
                (Some(x), Some(y)) => pad.rest = Some((x, y)),
                _ => {
                    return Err(BridgeError::InvalidPropertyType(
                        "rest".to_string(),
                        format!("Pad expects 'rest' as {{ x, y }} numbers; got {:?}", map),
                    ))
                }
            }
        }
        Some(other) => {
            return Err(BridgeError::InvalidPropertyType(
                "rest".to_string(),
                format!("Pad expects 'rest' as a map {{ x, y }}; got {:?}", other),
            ))
        }
    }

    for name in ["on_change", "on_commit"] {
        register_drag_event_listener(&mut pad.event_listeners, &descriptor.properties, runtime, name)?;
    }

    if let Some(style_map) = optional_style_map(descriptor) {
        apply_flex_style_from_map(&mut pad.style, style_map);
    }

    for (name, slot) in [("dot_color", &mut pad.dot_color), ("ring_color", &mut pad.ring_color)] {
        if let Some(value) = descriptor.properties.get(name) {
            match parse_color_value(value) {
                Some(color) => *slot = color,
                None => {
                    return Err(BridgeError::InvalidPropertyType(
                        name.to_string(),
                        format!("Pad expects '{}' as a colour; got {:?}", name, value),
                    ))
                }
            }
        }
    }

    Ok(Arc::new(Mutex::new(pad)))
}

fn create_image_widget(
    runtime: &Arc<Mutex<Runtime>>,
    descriptor: &WidgetDescriptor,
) -> Result<WidgetRef, BridgeError> {
    // Required: path, width, height
    let path = match descriptor.properties.get("path") {
        Some(Value::String(s)) => s.clone(),
        _ => return Err(BridgeError::MissingProperty("path".to_string())),
    };

    let width = descriptor
        .properties
        .get("width")
        .and_then(value_to_f32)
        .ok_or_else(|| BridgeError::MissingProperty("width".to_string()))?;
    let height = descriptor
        .properties
        .get("height")
        .and_then(value_to_f32)
        .ok_or_else(|| BridgeError::MissingProperty("height".to_string()))?;

    let mut image_widget = ImageWidget::new(path, width, height);

    register_event_listener(
        &mut image_widget.event_listeners,
        &descriptor.properties,
        runtime,
        "mouse_down",
    )?;

    Ok(Arc::new(Mutex::new(image_widget)))
}

/// Build a host-painted `Canvas` leaf. Recognized properties:
/// - `painter` (**required**): the name of a painter registered via
///   [`RuntimeConfig::with_painter`](crate::runtime::config::RuntimeConfig::with_painter).
/// - `props`: an arbitrary `Value` (conventionally a map) handed to the
///   painter verbatim each frame. Defaults to an empty map so painters
///   can match one shape whether or not the author declared any.
/// - `style`: the same `FlexStyle` map every other widget takes. `width`
///   and `height` accept `"grow"` / `"shrink"` / a number — unlike
///   `Image`, which demands bare numbers and therefore can't participate
///   in layout.
/// - `mouse_down` / `mouse_up` / `mouse_enter` / `mouse_leave` /
///   `contextmenu`: ordinary pointer listeners.
///
/// Both failure modes are loud by design (the framework's recurring bug
/// shape is *silent* degradation): a missing `painter` is a
/// `MissingProperty`, and an unregistered one is an
/// `InvalidPropertyType` that lists what *is* registered.
fn create_canvas_widget(
    runtime: &Arc<Mutex<Runtime>>,
    descriptor: &WidgetDescriptor,
) -> Result<WidgetRef, BridgeError> {
    let painter_name = match descriptor.properties.get("painter") {
        Some(Value::String(s)) => s.clone(),
        Some(other) => {
            return Err(BridgeError::InvalidPropertyType(
                "painter".to_string(),
                format!("Expected String, got {:?}", other),
            ))
        }
        None => return Err(BridgeError::MissingProperty("painter".to_string())),
    };

    // Resolve against the runtime's painter map now, not at paint time: a
    // typo should surface through the same error channel as any other
    // bridge failure (which hosts already surface in their chrome), not as
    // an empty rectangle nobody can explain.
    let painter = {
        let rt = runtime.lock().expect("runtime lock poisoned");
        match rt.painters.get(&painter_name) {
            Some(p) => p.clone(),
            None => {
                let mut registered: Vec<&str> = rt.painters.keys().map(|k| k.as_str()).collect();
                registered.sort_unstable();
                return Err(BridgeError::InvalidPropertyType(
                    "painter".to_string(),
                    format!(
                        "No painter named {:?} is registered. Registered painters: {:?}. \
                         Register one with RuntimeConfig::with_painter(name, f).",
                        painter_name, registered
                    ),
                ));
            }
        }
    };

    let mut canvas = CanvasWidget::new(painter_name);
    canvas.painter = Some(painter);

    if let Some(props) = descriptor.properties.get("props") {
        canvas.props = props.clone();
    }

    if let Some(style_map) = optional_style_map(descriptor) {
        apply_flex_style_from_map(&mut canvas.style, style_map);
    }

    for event_name in [
        "mouse_down",
        "mouse_up",
        "mouse_enter",
        "mouse_leave",
        "contextmenu",
    ] {
        register_event_listener(
            &mut canvas.event_listeners,
            &descriptor.properties,
            runtime,
            event_name,
        )?;
    }

    Ok(Arc::new(Mutex::new(canvas)))
}

fn create_grid_widget(
    registry: &WidgetRegistry,
    runtime: &Arc<Mutex<Runtime>>,
    descriptor: &WidgetDescriptor,
) -> Result<WidgetRef, BridgeError> {
    let mut grid = GridWidget::new();

    if let Some(style_map) = optional_style_map(descriptor) {
        apply_grid_style_from_map(&mut grid.style, style_map);
    }

    let pass_through = pass_through_of(descriptor);
    with_pass_through(pass_through, || -> Result<(), BridgeError> {
        if let Some(Value::Array(children_array)) = descriptor.properties.get("children") {
            for child_value in children_array.iter() {
                if let Value::Widget(child_widget) = child_value {
                    let placement = extract_grid_placement(&child_widget.properties);
                    let child_ref = widget_value_to_widget_ref(
                        registry,
                        runtime,
                        &Value::Widget(child_widget.clone()),
                    )?;
                    grid.children.push((placement, child_ref));
                }
            }
        }
        Ok(())
    })?;

    register_event_listener(
        &mut grid.event_listeners,
        &descriptor.properties,
        runtime,
        "mouse_down",
    )?;
    register_event_listener(
        &mut grid.event_listeners,
        &descriptor.properties,
        runtime,
        "mouse_up",
    )?;
    register_event_listener(
        &mut grid.event_listeners,
        &descriptor.properties,
        runtime,
        "mouse_enter",
    )?;
    register_event_listener(
        &mut grid.event_listeners,
        &descriptor.properties,
        runtime,
        "mouse_leave",
    )?;

    Ok(Arc::new(Mutex::new(grid)))
}

/// Apply grid-specific style properties from a map.
fn apply_grid_style_from_map(style: &mut GridStyle, map: &HashMap<String, Value>) {
    for (key, value) in map {
        match key.as_str() {
            "columns" => {
                if let Some(v) = value_to_f32(value) {
                    style.columns = v as u32;
                }
            }
            "rows" => {
                if let Some(v) = value_to_f32(value) {
                    style.rows = v as u32;
                }
            }
            "cell_width" => {
                if let Some(v) = value_to_f32(value) {
                    style.cell_width = v;
                }
            }
            "cell_height" => {
                if let Some(v) = value_to_f32(value) {
                    style.cell_height = v;
                }
            }
            "gap" => {
                if let Some(v) = value_to_f32(value) {
                    style.gap = v;
                }
            }
            "padding" => {
                if let Some(p) = parse_spacing_value(value) {
                    style.padding = p;
                }
            }
            "margin" => {
                if let Some(m) = parse_spacing_value(value) {
                    style.margin = m;
                }
            }
            "background_color" => {
                if let Some(c) = parse_color_value(value) {
                    style.background_color = Some(c);
                }
            }
            "cell_color" => {
                if let Some(c) = parse_color_value(value) {
                    style.cell_color = Some(c);
                }
            }
            "corner_radius" => {
                if let Some(cr) = parse_corners_round_value(value) {
                    merge_round_corners(&mut style.corners, &cr);
                }
            }
            "corner_chamfer" => {
                if let Some(cc) = parse_corners_chamfer_value(value) {
                    merge_chamfer_corners(&mut style.corners, &cc);
                }
            }
            _ => {}
        }
    }
}

/// Extract grid placement properties from a widget's property map.
fn extract_grid_placement(properties: &HashMap<String, Value>) -> GridPlacement {
    GridPlacement {
        col: properties
            .get("grid_col")
            .and_then(value_to_f32)
            .unwrap_or(0.0) as u32,
        row: properties
            .get("grid_row")
            .and_then(value_to_f32)
            .unwrap_or(0.0) as u32,
        col_span: properties
            .get("grid_col_span")
            .and_then(value_to_f32)
            .unwrap_or(1.0) as u32,
        row_span: properties
            .get("grid_row_span")
            .and_then(value_to_f32)
            .unwrap_or(1.0) as u32,
    }
}

// Helper functions
pub(crate) fn get_float_from_map(map: &HashMap<String, Value>, key: &str, default: f32) -> f32 {
    if let Some(value) = map.get(key) {
        match value {
            Value::Float(f) => *f as f32,
            Value::Integer(i) => *i as f32,
            _ => default,
        }
    } else {
        default
    }
}

pub(crate) fn get_integer_from_map(map: &HashMap<String, Value>, key: &str, default: i32) -> i32 {
    if let Some(value) = map.get(key) {
        match value {
            Value::Integer(i) => *i,
            Value::Float(f) => *f as i32,
            _ => default,
        }
    } else {
        default
    }
}

pub(crate) fn value_to_f32(value: &Value) -> Option<f32> {
    match value {
        Value::Float(f) => Some(*f as f32),
        Value::Integer(i) => Some(*i as f32),
        _ => None,
    }
}

pub(crate) fn parse_color_value(value: &Value) -> Option<Color> {
    match value {
        Value::Map(map) => {
            let r = get_integer_from_map(map, "r", 0).clamp(0, 255) as u8;
            let g = get_integer_from_map(map, "g", 0).clamp(0, 255) as u8;
            let b = get_integer_from_map(map, "b", 0).clamp(0, 255) as u8;
            let a = get_integer_from_map(map, "a", 255).clamp(0, 255) as u8;
            Some(Color::new(r, g, b, a))
        }
        Value::String(s) if s.starts_with('#') => {
            let hex = s.trim_start_matches('#');
            match hex.len() {
                6 => {
                    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                    Some(Color::new(r, g, b, 255))
                }
                8 => {
                    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                    let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
                    Some(Color::new(r, g, b, a))
                }
                _ => None,
            }
        }
        _ => None,
    }
}

pub(crate) fn parse_border_style_value(value: &Value) -> Option<BorderStyle> {
    match value {
        Value::String(s) => match s.to_lowercase().as_str() {
            "solid" => Some(BorderStyle::Solid),
            "dashed" => Some(BorderStyle::Dashed),
            "dotted" => Some(BorderStyle::Dotted),
            _ => None,
        },
        _ => None,
    }
}

pub(crate) fn parse_border_side_value(value: &Value) -> Option<BorderSide> {
    // Supported shapes:
    // - number => width, default black, solid
    // - { width, color, style }
    match value {
        Value::Float(_) | Value::Integer(_) => {
            let width = value_to_f32(value)?;
            Some(BorderSide::new(
                width,
                Color::new(0, 0, 0, 255),
                BorderStyle::Solid,
            ))
        }
        Value::Map(map) => {
            let width = map.get("width").and_then(value_to_f32).unwrap_or(0.0);

            let color = map
                .get("color")
                .and_then(parse_color_value)
                .unwrap_or(Color::new(0, 0, 0, 255));

            let style = map
                .get("style")
                .and_then(parse_border_style_value)
                .unwrap_or(BorderStyle::Solid);

            Some(BorderSide::new(width, color, style))
        }
        _ => None,
    }
}

pub(crate) fn parse_border_value(value: &Value) -> Option<Border> {
    // Supported shapes:
    // - number => uniform border width on all sides (black, solid)
    // - { width, color, style } => uniform side definition
    // - { top, right, bottom, left } => per-side definitions (each can be number or {width,color,style})
    match value {
        Value::Float(_) | Value::Integer(_) => {
            let side = parse_border_side_value(value)?;
            Some(Border::new(side.clone(), side.clone(), side.clone(), side))
        }
        Value::Map(map) => {
            // A gradient paints every side, however the sides are given.
            let gradient = map.get("gradient").and_then(parse_gradient_value);
            // If it looks like a side definition (has width/color/style), treat as uniform
            let looks_like_uniform =
                map.contains_key("width") || map.contains_key("color") || map.contains_key("style");

            if looks_like_uniform {
                let side = parse_border_side_value(value)?;
                let mut border = Border::new(side.clone(), side.clone(), side.clone(), side);
                border.gradient = gradient;
                return Some(border);
            }

            let mut top = None;
            let mut right = None;
            let mut bottom = None;
            let mut left = None;

            if let Some(v) = map.get("top") {
                top = parse_border_side_value(v);
            }
            if let Some(v) = map.get("right") {
                right = parse_border_side_value(v);
            }
            if let Some(v) = map.get("bottom") {
                bottom = parse_border_side_value(v);
            }
            if let Some(v) = map.get("left") {
                left = parse_border_side_value(v);
            }

            let top_side = top.unwrap_or(BorderSide::identity());
            let bottom_side = bottom.unwrap_or(BorderSide::identity());
            let left_side = left.unwrap_or(BorderSide::identity());
            let right_side = right.unwrap_or(BorderSide::identity());

            let mut border = Border::new(top_side, right_side, bottom_side, left_side);
            border.gradient = gradient;
            Some(border)
        }
        _ => None,
    }
}

/// Parse a `corner_radius:` value into `Corners` with `Round` shapes.
/// Accepts a number (applies to all four corners) or a per-corner map
/// (all four `top_*` / `bottom_*` keys required, like the historical
/// `corner_radius` shape). A value of 0 becomes `Sharp`.
pub(crate) fn parse_corners_round_value(value: &Value) -> Option<Corners> {
    match value {
        Value::Float(_) | Value::Integer(_) => Some(Corners::all_round(value_to_f32(value)?)),
        Value::Map(map) => {
            let tl = map.get("top_left").and_then(value_to_f32)?;
            let tr = map.get("top_right").and_then(value_to_f32)?;
            let bl = map.get("bottom_left").and_then(value_to_f32)?;
            let br = map.get("bottom_right").and_then(value_to_f32)?;
            Some(Corners::new(
                CornerShape::round(tl),
                CornerShape::round(tr),
                CornerShape::round(bl),
                CornerShape::round(br),
            ))
        }
        _ => None,
    }
}

/// Parse a `corner_chamfer:` value into `Corners` with `Chamfer`
/// shapes. Mirrors `parse_corners_round_value` — same input shapes,
/// values become `Chamfer(n)` instead of `Round(n)`. Zero stays
/// `Sharp` so partial-corner specs are natural (write 0 for corners
/// that should keep whatever shape the radius pass set).
pub(crate) fn parse_corners_chamfer_value(value: &Value) -> Option<Corners> {
    match value {
        Value::Float(_) | Value::Integer(_) => Some(Corners::all_chamfer(value_to_f32(value)?)),
        Value::Map(map) => {
            let tl = map.get("top_left").and_then(value_to_f32)?;
            let tr = map.get("top_right").and_then(value_to_f32)?;
            let bl = map.get("bottom_left").and_then(value_to_f32)?;
            let br = map.get("bottom_right").and_then(value_to_f32)?;
            Some(Corners::new(
                CornerShape::chamfer(tl),
                CornerShape::chamfer(tr),
                CornerShape::chamfer(bl),
                CornerShape::chamfer(br),
            ))
        }
        _ => None,
    }
}

/// Merge the rounded corners from `src` into `dst`. Non-Sharp corners
/// in `src` only overwrite the matching corner in `dst` when `dst`'s
/// corner is currently `Sharp` — this preserves any prior `Chamfer`
/// regardless of which parser ran first (HashMap iteration is
/// non-deterministic, so the merge has to be order-independent).
/// Sharp corners in `src` are no-ops, so the user can write
/// `corner_radius: { tl: 4, tr: 0, bl: 0, br: 4 }` to set only the
/// diagonals without clobbering corners set by `corner_chamfer`.
pub(crate) fn merge_round_corners(dst: &mut Corners, src: &Corners) {
    let pick = |d: CornerShape, s: CornerShape| match s {
        CornerShape::Sharp => d,
        _ => match d {
            CornerShape::Sharp => s,
            _ => d, // dst already non-sharp (chamfer wins) — leave alone
        },
    };
    dst.top_left = pick(dst.top_left, src.top_left);
    dst.top_right = pick(dst.top_right, src.top_right);
    dst.bottom_left = pick(dst.bottom_left, src.bottom_left);
    dst.bottom_right = pick(dst.bottom_right, src.bottom_right);
}

/// Merge chamfer corners into `dst`. Non-Sharp corners always
/// overwrite (chamfer beats radius on conflict). Sharp corners are
/// no-ops. The win-over-radius rule makes the combined behaviour
/// order-independent — see `merge_round_corners` for context.
pub(crate) fn merge_chamfer_corners(dst: &mut Corners, src: &Corners) {
    let pick = |d: CornerShape, s: CornerShape| match s {
        CornerShape::Sharp => d,
        _ => s,
    };
    dst.top_left = pick(dst.top_left, src.top_left);
    dst.top_right = pick(dst.top_right, src.top_right);
    dst.bottom_left = pick(dst.bottom_left, src.bottom_left);
    dst.bottom_right = pick(dst.bottom_right, src.bottom_right);
}

/// Parse an `inner_glow:` value into an `InnerGlow`. Accepts a map
/// with `color`, `blur`, and optional `spread`. Without `blur > 0`
/// the glow renders as a no-op (see `InnerGlow::is_active`).
pub(crate) fn parse_inner_glow_value(value: &Value) -> Option<InnerGlow> {
    if let Value::Map(map) = value {
        let color = map.get("color").and_then(parse_color_value)?;
        let blur = map.get("blur").and_then(value_to_f32).unwrap_or(0.0);
        let spread = map.get("spread").and_then(value_to_f32).unwrap_or(0.0);
        let offset_x = map.get("offset_x").and_then(value_to_f32).unwrap_or(0.0);
        let offset_y = map.get("offset_y").and_then(value_to_f32).unwrap_or(0.0);
        Some(InnerGlow {
            color,
            blur,
            spread,
            offset_x,
            offset_y,
        })
    } else {
        None
    }
}

/// Parse a `shadow:` value into a [`Shadow`]. A map with `color` and any
/// of `blur`, `offset_x`, `offset_y`, `spread` — an all-zero geometry
/// renders as a no-op (see `Shadow::is_active`).
pub(crate) fn parse_shadow_value(value: &Value) -> Option<Shadow> {
    if let Value::Map(map) = value {
        let color = map.get("color").and_then(parse_color_value)?;
        let blur = map.get("blur").and_then(value_to_f32).unwrap_or(0.0);
        let offset_x = map.get("offset_x").and_then(value_to_f32).unwrap_or(0.0);
        let offset_y = map.get("offset_y").and_then(value_to_f32).unwrap_or(0.0);
        // A negative spread shrinks the silhouette (CSS's `0 16px 40px
        // -16px`: a long drop that stays inside the box's width, so it
        // reads as lift rather than as a halo). A text shadow ignores it.
        let spread = map.get("spread").and_then(value_to_f32).unwrap_or(0.0);
        Some(Shadow {
            color,
            blur,
            offset_x,
            offset_y,
            spread,
        })
    } else {
        None
    }
}

pub(crate) fn parse_text_align(value: &str) -> Option<TextAlign> {
    match value.to_lowercase().as_str() {
        "left" => Some(TextAlign::Left),
        "center" => Some(TextAlign::Center),
        "right" => Some(TextAlign::Right),
        _ => None,
    }
}

pub(crate) fn parse_flex_alignment(value: &str) -> Option<Alignment> {
    match value.to_lowercase().as_str() {
        "start" => Some(Alignment::Start),
        "center" => Some(Alignment::Center),
        "end" => Some(Alignment::End),
        "space_between" => Some(Alignment::SpaceBetween),
        "space_around" => Some(Alignment::SpaceAround),
        _ => None,
    }
}

#[cfg(test)]
mod font_feature_tests {
    use super::*;

    /// `font_features` reads a map of tag to number or bool, sorted by tag
    /// so the shaped run is stable, and drops a key too long or short to
    /// be a tag.
    #[test]
    fn the_style_key_reads_tags_and_drops_what_cannot_be_one() {
        let mut features = HashMap::new();
        features.insert("tnum".to_string(), Value::Integer(1));
        features.insert("lnum".to_string(), Value::Boolean(true));
        features.insert("kern".to_string(), Value::Boolean(false));
        features.insert("toolong".to_string(), Value::Integer(1));
        let mut map = HashMap::new();
        map.insert("font_features".to_string(), Value::Map(features.into()));
        let mut style = TextStyle::default();
        apply_text_style_from_map(&mut style, &map);
        assert_eq!(
            style.font_features,
            vec![
                ("kern".to_string(), 0),
                ("lnum".to_string(), 1),
                ("tnum".to_string(), 1),
            ]
        );
    }
}
