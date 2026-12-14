//! The vocabulary the language actually recognises, and what to say when
//! a document misses it.
//!
//! masque drops what it does not recognise — **keys and values alike** —
//! and the widget then parses, lays out, draws, and is wrong. Nothing
//! errors, nothing warns, nothing fails a test. Five instances were found
//! by hand in a single afternoon of one game's UI: `on_click` for
//! `mouse_down`, `font_size` for `size`, `wrap` for `flex_wrap`,
//! `wrap: "wrap"` for the same, and `cross_alignment: "stretch"` — which
//! is not a key at all but a *value*, silently read as `start`, and
//! therefore invisible for as long as the children happen to `"grow"`.
//!
//! This module is the vocabulary written down once, beside the code that
//! consumes it. Two things read it:
//!
//! - [`scan_sources`] — a parse of a document and every file it imports,
//!   reporting file, line and column. It follows what the source can say:
//!   a literal style map, a `let`-bound one, a spread, a `match` arm, a
//!   member of a map, a helper's result. **Every load runs it**
//!   (`Runtime::from_source`, `Runtime::from_file`, so every mount and
//!   every hot reload), over every screen the document has whether or not
//!   anything ever draws it, and [`VocabularyPolicy`] says what a finding
//!   does: a debug build refuses the document, a release build warns and
//!   draws.
//! - The widget builder, when [`RuntimeConfig::with_strict_vocabulary`]
//!   is on. Sees the *materialized* map however it was assembled — a
//!   parameter, a host-injected value — so it catches what the source
//!   cannot say, at the cost of having no source location to name and of
//!   seeing only the widgets a run builds. It reports and never refuses.
//!
//! Neither changes what is drawn. A key the builder ignores goes on being
//! ignored in a release build; the gate makes sure no debug build gets
//! that far.
//!
//! # The rule for adding to the tables
//!
//! Each table below mirrors exactly one `match` in [`super::builder`].
//! Adding a key there without adding it here turns a working property
//! into a reported violation, which is the one failure mode that would
//! get this turned off. The tables are `pub` so that a consumer can read
//! them; they are not extensible, because a host that could add to them
//! could also silence a real one.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use crate::parser::{Expression, Span};
use crate::runtime::value::Value;

// ---------------------------------------------------------------------
// The tables.
// ---------------------------------------------------------------------

/// Placement a parent `Grid` reads off a *child's* properties
/// (`extract_grid_placement`), so it is legal on any widget that might be
/// one.
pub const GRID_PLACEMENT: &[&str] = &["grid_col", "grid_col_span", "grid_row", "grid_row_span"];

/// `Flex` — the properties `create_flex_widget` reads.
pub const FLEX_PROPERTIES: &[&str] = &[
    "accepts_drop",
    "block_interactions",
    "children",
    "contextmenu",
    "drag_dead_zone",
    "drag_end",
    "drag_move",
    "drag_payload",
    "drag_preview",
    "cycle",
    "disabled",
    "drag_start",
    "exit",
    "hover_style",
    "hover_with_parent",
    "initial",
    "key",
    "keydown",
    "mouse_down",
    "mouse_enter",
    "mouse_leave",
    "mouse_up",
    "pass_through",
    "selected",
    "states",
    "style",
];

/// `Text`.
pub const TEXT_PROPERTIES: &[&str] = &[
    "disabled",
    "hover_style",
    "hover_with_parent",
    "selected",
    "spans",
    "states",
    "style",
    "text",
];

/// The states a `Flex`'s `states:` map may name, each a style map.
pub const FLEX_STATES: &[&str] = &["disabled", "focused", "hover", "pressed", "selected"];

/// The states a `Text`'s `states:` map may name. A text takes no press
/// and no focus, so it has neither of those states.
pub const TEXT_STATES: &[&str] = &["disabled", "hover", "selected"];

/// `TextInput`.
pub const TEXT_INPUT_PROPERTIES: &[&str] = &[
    "focus_style",
    "hover_style",
    "mouse_down",
    "mouse_up",
    "multiline",
    "on_blur",
    "on_change",
    "on_submit",
    "placeholder",
    "style",
    "value",
];

/// `Image`. No `style`: the widget takes bare `width` / `height` numbers
/// at the root and cannot participate in layout.
pub const IMAGE_PROPERTIES: &[&str] = &["height", "mouse_down", "path", "width"];

/// `Grid`.
pub const GRID_PROPERTIES: &[&str] = &[
    "children",
    "mouse_down",
    "mouse_enter",
    "mouse_leave",
    "mouse_up",
    "pass_through",
    "style",
];

/// `Presence`.
pub const PRESENCE_PROPERTIES: &[&str] =
    &["children", "key", "mode", "pass_through", "stack", "style"];

/// `Portal`. No `style` — the portal seats its subtree, it does not paint.
pub const PORTAL_PROPERTIES: &[&str] = &[
    "anchor",
    "anchor_offset",
    "anchor_policy",
    "backdrop",
    "children",
    "cursor",
    "dismiss",
    "focus_trap",
    "layer",
    "open",
];

/// `Slider`.
pub const SLIDER_PROPERTIES: &[&str] = &[
    "fill_color",
    "max",
    "min",
    "on_change",
    "on_commit",
    "step",
    "style",
    "thumb_color",
    "track_color",
    "value",
];

/// The colour-map properties a `Slider` carries at its root.
pub const SLIDER_COLOR_PROPERTIES: &[&str] = &["fill_color", "thumb_color", "track_color"];

/// `Pad`.
pub const PAD_PROPERTIES: &[&str] = &[
    "dot_color",
    "on_change",
    "on_commit",
    "rest",
    "ring_color",
    "shape",
    "style",
    "x",
    "x_max",
    "x_min",
    "y",
    "y_max",
    "y_min",
];

/// The colour-map properties a `Pad` carries at its root.
pub const PAD_COLOR_PROPERTIES: &[&str] = &["dot_color", "ring_color"];

/// `Canvas`.
pub const CANVAS_PROPERTIES: &[&str] = &[
    "contextmenu",
    "mouse_down",
    "mouse_enter",
    "mouse_leave",
    "mouse_up",
    "painter",
    "props",
    "style",
];

/// The keys `apply_flex_style_from_map` matches.
pub const FLEX_STYLE_KEYS: &[&str] = &[
    "backdrop_filter",
    "background_color",
    "background_gradient",
    "background_image",
    "border",
    "corner_chamfer",
    "corner_radius",
    "cross_alignment",
    "cursor",
    "direction",
    "flex_wrap",
    "gap",
    "height",
    "inner_glow",
    "main_alignment",
    "margin",
    "max_height",
    "max_width",
    "opacity",
    "overflow",
    "padding",
    "position",
    "scroll_follow_end",
    "shadow",
    "stagger",
    "tilt",
    "transform",
    "transform_origin",
    "transition",
    "width",
];

/// The keys `apply_text_style_from_map` matches.
pub const TEXT_STYLE_KEYS: &[&str] = &[
    "align",
    "color",
    "decoration",
    "font",
    "font_features",
    "height",
    "letter_spacing",
    "outline",
    "shadow",
    "size",
    "transition",
    "weight",
    "width",
];

/// The keys `apply_grid_style_from_map` matches.
pub const GRID_STYLE_KEYS: &[&str] = &[
    "background_color",
    "cell_color",
    "cell_height",
    "cell_width",
    "columns",
    "corner_chamfer",
    "corner_radius",
    "gap",
    "margin",
    "padding",
    "rows",
];

pub const DIRECTIONS: &[&str] = &["column", "column_reverse", "row", "row_reverse"];
pub const ALIGNMENTS: &[&str] = &["center", "end", "space_around", "space_between", "start"];
pub const OVERFLOWS: &[&str] = &["hidden", "scroll", "visible"];
pub const CURSOR_ROLES: &[&str] = &["default", "pointer"];
pub const WRAPS: &[&str] = &["nowrap", "wrap"];
pub const SIZES: &[&str] = &["grow", "shrink"];
pub const POSITION_KINDS: &[&str] = &["absolute", "relative", "static"];
pub const TEXT_ALIGNS: &[&str] = &["center", "left", "right"];
pub const FONT_WEIGHTS: &[&str] = &["bold", "light", "medium", "normal", "semi_bold"];
pub const DECORATIONS: &[&str] = &["none", "strikethrough", "underline"];
pub const BORDER_STYLES: &[&str] = &["dashed", "dotted", "solid"];
pub const SPRINGS: &[&str] = &["default", "spring"];
pub const STAGGER_ORDERS: &[&str] = &["forward", "reverse"];

/// The words `TransformOrigin::from_keyword` reads.
pub const TRANSFORM_ORIGINS: &[&str] = &[
    "bottom",
    "bottom_left",
    "bottom_right",
    "center",
    "left",
    "right",
    "top",
    "top_left",
    "top_right",
];

pub const SPACING_KEYS: &[&str] = &["bottom", "left", "right", "top"];
pub const COLOR_KEYS: &[&str] = &["a", "b", "g", "r"];
pub const CORNER_KEYS: &[&str] = &["bottom_left", "bottom_right", "top_left", "top_right"];
pub const TRANSFORM_KEYS: &[&str] = &[
    "perspective",
    "rotate",
    "rotate_x",
    "rotate_y",
    "scale",
    "scale_x",
    "scale_y",
    "translate_x",
    "translate_y",
];
pub const SHADOW_KEYS: &[&str] = &["blur", "color", "offset_x", "offset_y"];
/// A box's shadow takes `spread` too (`Shadow`); a text shadow does not.
pub const BOX_SHADOW_KEYS: &[&str] = &["blur", "color", "offset_x", "offset_y", "spread"];
pub const INNER_GLOW_KEYS: &[&str] = &["blur", "color", "offset_x", "offset_y", "spread"];
pub const BACKDROP_FILTER_KEYS: &[&str] = &["blur", "saturate"];
/// `parse_gradient_value`: a gradient map, its kinds, a stop, a centre.
pub const GRADIENT_KEYS: &[&str] = &["angle", "center", "kind", "spin", "stops"];
pub const GRADIENT_KINDS: &[&str] = &["conic", "linear", "radial"];
pub const GRADIENT_STOP_KEYS: &[&str] = &["at", "color"];
/// `parse_tilt_value`.
pub const TILT_KEYS: &[&str] = &["angle", "perspective"];
/// `parse_cycle_value`, and the two properties its peak may name.
pub const CYCLE_KEYS: &[&str] = &["period", "to"];
pub const CYCLE_PEAK_KEYS: &[&str] = &["opacity", "transform"];
pub const STAGGER_KEYS: &[&str] = &["exit_order", "exit_step", "step"];
pub const TRANSITION_KEYS: &[&str] = &[
    "background_color",
    "border",
    "corner_chamfer",
    "corner_radius",
    "corners",
    "gap",
    "inner_glow",
    "margin",
    "opacity",
    "padding",
    "shadow",
    "text_color",
    "text_size",
    "tilt",
    "transform",
];
/// What a Text's `transition:` map may name: colour is the one text
/// property that animates.
pub const TEXT_TRANSITION_KEYS: &[&str] = &["color"];
pub const SPRING_KEYS: &[&str] = &["damping", "delay", "stiffness"];
pub const BORDER_KEYS: &[&str] = &[
    "bottom", "color", "gradient", "left", "right", "style", "top", "width",
];
pub const BORDER_SIDE_KEYS: &[&str] = &["color", "style", "width"];
pub const POSITION_KEYS: &[&str] = &["type", "x", "y"];
pub const GROW_KEYS: &[&str] = &["grow"];
pub const OUTLINE_KEYS: &[&str] = &["color", "width"];
pub const ANCHOR_OFFSET_KEYS: &[&str] = &["x", "y"];

/// Which style vocabulary a widget's `style:` map is read against.
#[derive(Clone, Copy, PartialEq, Eq)]
enum StyleKind {
    Flex,
    Text,
    /// `TextInput` runs its one map through *both* appliers, so its
    /// vocabulary is the union — a fact that is easy to lose if the two
    /// checks are written separately.
    FlexAndText,
    Grid,
    None,
}

/// The properties and style vocabulary of one built-in widget, or `None`
/// for a name this crate does not own.
///
/// A host's own widget reads whatever properties it likes, so a name that
/// is not ours is not checked at all. That is the difference between a
/// lint that gets kept and one that gets turned off.
fn widget_vocabulary(name: &str) -> Option<(&'static [&'static str], StyleKind)> {
    match name {
        "flex" => Some((FLEX_PROPERTIES, StyleKind::Flex)),
        "text" => Some((TEXT_PROPERTIES, StyleKind::Text)),
        "textinput" => Some((TEXT_INPUT_PROPERTIES, StyleKind::FlexAndText)),
        "image" => Some((IMAGE_PROPERTIES, StyleKind::None)),
        "grid" => Some((GRID_PROPERTIES, StyleKind::Grid)),
        "presence" => Some((PRESENCE_PROPERTIES, StyleKind::Flex)),
        "portal" => Some((PORTAL_PROPERTIES, StyleKind::None)),
        "canvas" => Some((CANVAS_PROPERTIES, StyleKind::Flex)),
        "slider" => Some((SLIDER_PROPERTIES, StyleKind::Flex)),
        "pad" => Some((PAD_PROPERTIES, StyleKind::Flex)),
        _ => None,
    }
}

/// The property names that carry a style map on this widget.
fn style_slots(name: &str) -> &'static [&'static str] {
    match name {
        "flex" | "presence" => &["style", "hover_style", "initial", "exit"],
        "text" => &["style", "hover_style"],
        "textinput" => &["style", "hover_style", "focus_style"],
        "grid" | "canvas" | "slider" | "pad" => &["style"],
        _ => &[],
    }
}

// ---------------------------------------------------------------------
// What a load does about it.
// ---------------------------------------------------------------------

/// What loading a document does when [`scan_sources`] finds something in
/// it or in a file it imports.
///
/// The default is the build's: a debug build refuses the document, and a
/// release build prints each violation once and draws. A word masque does
/// not have is dropped when the widget is built, so the document parses,
/// lays out, draws, and is wrong; refusing it where an author is working
/// is what turns that into an error with a file and a line. A player's
/// release build is the wrong place to refuse a screen over a style key,
/// so there it is a warning.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VocabularyPolicy {
    /// The load fails with [`RuntimeError::Vocabulary`](crate::runtime::error::RuntimeError::Vocabulary).
    Reject,
    /// Each violation is printed to stderr and the document loads.
    Warn,
}

impl VocabularyPolicy {
    /// `Reject` under `debug_assertions`, `Warn` otherwise.
    pub fn for_this_build() -> Self {
        match cfg!(debug_assertions) {
            true => VocabularyPolicy::Reject,
            false => VocabularyPolicy::Warn,
        }
    }
}

// ---------------------------------------------------------------------
// What a violation is.
// ---------------------------------------------------------------------

/// Whether the document wrote a name the language does not have, a value
/// it does not have, or a widget property where a style key goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// A key: `on_click`, `wrap`, `font_size`, `padding.horizontal`.
    Key,
    /// A value in a closed set: `cross_alignment: "stretch"`.
    Value,
    /// A widget property written inside a style map:
    /// `style: { block_interactions: false }`. The widget reads it beside
    /// `style`, so inside the map it is dropped.
    Misplaced,
    /// A component called without a prop it declares no default for:
    /// `Button { }` where `Button` is `fn ({ label }) { … }`.
    Missing,
}

/// Where a violation was found.
///
/// Two, because the two feeders genuinely know different things and
/// pretending otherwise would mean one of them lying. The source scan has
/// a file and a line; the builder has the VM call path that produced the
/// widget, which names the helper rather than the line.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Site {
    Source {
        file: String,
        line: usize,
        column: usize,
    },
    Built {
        /// The call-stack path the widget was constructed under, e.g.
        /// `main/menu_row/label`. Empty for a widget built at module top
        /// level.
        path: String,
    },
}

impl std::fmt::Display for Site {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Site::Source { file, line, column } => write!(f, "{file}:{line}:{column}"),
            Site::Built { path } if path.is_empty() => write!(f, "<module>"),
            Site::Built { path } => write!(f, "{path}"),
        }
    }
}

/// One thing the document said that the language does not recognise.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Violation {
    pub site: Site,
    /// The widget type as written, lowercased.
    pub widget: String,
    /// Dotted path from the widget: `on_click`, `style.cross_alignment`,
    /// `hover_style.border.colour`.
    pub path: String,
    pub kind: Kind,
    /// The key or value as written.
    pub found: String,
    /// The vocabulary it was checked against.
    pub known: &'static [&'static str],
    /// The nearest known name, when one is near enough to name.
    pub suggestion: Option<&'static str>,
}

impl std::fmt::Display for Violation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let what = match self.kind {
            Kind::Key if self.path.contains(['.', '[']) => {
                format!("`{}` is not a key {} reads", self.path, self.widget)
            }
            Kind::Key => format!("`{}` is not a property of {}", self.path, self.widget),
            Kind::Value => format!("`{}` on {} is not {:?}", self.path, self.widget, self.found),
            Kind::Missing => {
                return write!(
                    f,
                    "{}: {} needs the prop `{}`, which has no default",
                    self.site, self.widget, self.found
                )
            }
            Kind::Misplaced => {
                return write!(
                    f,
                    "{}: `{}` is a property of {}, not a style key — write `{}` beside `style`, not inside it",
                    self.site, self.path, self.widget, self.found
                )
            }
        };
        write!(f, "{}: {what}", self.site)?;
        match self.suggestion {
            Some(near) => write!(f, " — did you mean `{near}`?"),
            None => write!(f, " (known: {})", self.known.join(", ")),
        }
    }
}

impl Violation {
    /// A stable identity for de-duplication: the same mistake seen on
    /// sixty frames is one mistake.
    fn signature(&self) -> String {
        format!("{}|{}|{}|{}", self.site, self.widget, self.path, self.found)
    }
}

/// The nearest known name to `found`, if one is near enough that naming
/// it helps rather than misleads.
///
/// Ranked: a shared ending first (`wrap` → `flex_wrap`, `font_size` →
/// `size`, `radius` → `corner_radius`), then any containment, then one or
/// two edits. **A tie yields nothing** — `translate` is as close to
/// `translate_x` as to `translate_y`, and a confident wrong answer is
/// worse than the list of what exists.
fn nearest(found: &str, known: &'static [&'static str]) -> Option<&'static str> {
    nearest_in(found, known.iter().copied())
}

/// [`nearest`] over names known only at run time — a component's props.
pub fn nearest_name(found: &str, known: &[String]) -> Option<String> {
    nearest_in(found, known.iter().map(|s| s.as_str())).map(str::to_string)
}

fn nearest_in<'k>(found: &str, known: impl IntoIterator<Item = &'k str>) -> Option<&'k str> {
    let lower = found.to_lowercase();
    let mut best: Option<(usize, &'k str)> = None;
    let mut tied = false;
    for candidate in known {
        let score = if candidate == lower {
            0
        } else if candidate.ends_with(&lower) || lower.ends_with(candidate) {
            1
        } else if candidate.contains(&lower) || lower.contains(candidate) {
            2
        } else {
            let d = edit_distance(&lower, candidate);
            if d <= 2 && lower.len() > 3 {
                2 + d
            } else {
                continue;
            }
        };
        match best {
            Some((s, _)) if score > s => {}
            Some((s, _)) if score == s => tied = true,
            _ => {
                best = Some((score, candidate));
                tied = false;
            }
        }
    }
    match tied {
        true => None,
        false => best.map(|(_, c)| c),
    }
}

fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0usize; b.len() + 1];
    for i in 1..=a.len() {
        cur[0] = i;
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

// ---------------------------------------------------------------------
// The thing being checked.
// ---------------------------------------------------------------------

/// Where a key was written: its span, and the file the span is in. A
/// style map assembled from a spread can hold keys from several files.
#[derive(Clone, Copy)]
struct At<'a> {
    span: Span,
    file: &'a str,
}

/// One key of a map, with where it was written.
struct Entry<'a> {
    key: &'a str,
    at: At<'a>,
    value: Node<'a>,
}

/// A value flattened to what the vocabulary needs to know about it.
///
/// One shape, so one checker serves both a parsed `Expression` (which has
/// spans and may be dynamic) and a runtime `Value` (which has neither
/// spans nor anything dynamic left). [`Node::Opaque`] is the honest
/// answer for anything the checker cannot see into — a parameter, a host
/// value, a computed expression — and it is checked against nothing.
enum Node<'a> {
    Str(&'a str),
    Map(Vec<Entry<'a>>),
    /// An array literal: a list of shadow layers, a gradient's stops.
    List(Vec<Node<'a>>),
    /// One of several values: the arms of a `match`, or a name some
    /// other file also defines. Each is checked, because each is a value
    /// the slot can hold.
    Any(Vec<Node<'a>>),
    Opaque,
}

impl<'a> Node<'a> {
    /// Every value this node can be, with [`Node::Any`] flattened away.
    /// Every check below reads its node through this.
    fn each(&self) -> Vec<&Node<'a>> {
        fn into<'n, 'a>(node: &'n Node<'a>, out: &mut Vec<&'n Node<'a>>) {
            match node {
                Node::Any(alternatives) => {
                    for alternative in alternatives {
                        into(alternative, out);
                    }
                }
                other => out.push(other),
            }
        }
        let mut out = Vec::new();
        into(self, &mut out);
        out
    }

    fn entries(&self) -> Vec<&Entry<'a>> {
        self.each()
            .into_iter()
            .filter_map(|n| match n {
                Node::Map(entries) => Some(entries.iter()),
                _ => None,
            })
            .flatten()
            .collect()
    }
}

fn node_from_value(value: &Value) -> Node<'_> {
    match value {
        Value::String(s) => Node::Str(s),
        Value::Map(map) => Node::Map(
            map.iter()
                .map(|(key, value)| Entry {
                    key: key.as_str(),
                    at: At {
                        span: Span::zero(),
                        file: "",
                    },
                    value: node_from_value(value),
                })
                .collect(),
        ),
        Value::Array(items) => Node::List(items.iter().map(node_from_value).collect()),
        _ => Node::Opaque,
    }
}

// ---------------------------------------------------------------------
// Reading a name back to what it was bound to.
// ---------------------------------------------------------------------

/// What a name in scope is bound to.
#[derive(Clone, Copy)]
enum Binding<'a> {
    /// A `let`, with the file it was written in.
    Value(&'a str, &'a Expression),
    /// A parameter, a loop variable or a `state`: nothing a reader of the
    /// source can know. It shadows whatever is further out.
    Opaque,
}

type Scope<'a> = Rc<HashMap<&'a str, Binding<'a>>>;

/// How many names, calls and member accesses one value may be followed
/// through before the scan gives up and calls it opaque. A recursive
/// helper would otherwise never finish.
const FUEL: u8 = 12;

/// The documents being scanned, parsed, and every top-level `let` in
/// them.
///
/// A document's imports run in its environment, so a name one file
/// defines at its top level is a name every file of the document may
/// read. A file's own definition of a name comes first; another file's
/// is consulted only when the reading file has none.
struct Corpus<'a> {
    /// Each file's top-level scope, by file.
    tops: HashMap<&'a str, Scope<'a>>,
    /// Top-level names, to the files defining them.
    globals: HashMap<&'a str, Vec<&'a str>>,
}

fn scope_of_block<'a>(
    file: &'a str,
    block: &'a crate::parser::Block,
) -> HashMap<&'a str, Binding<'a>> {
    use crate::parser::Statement as S;
    let mut scope = HashMap::new();
    for statement in &block.statement_list {
        match statement {
            S::Declare(s) => {
                scope.insert(s.identifier.as_str(), Binding::Value(file, &s.value));
            }
            S::DeclareState(s) => {
                scope.insert(s.identifier.as_str(), Binding::Opaque);
            }
            _ => {}
        }
    }
    scope
}

fn scope_of_params<'a>(function: &'a crate::parser::Function) -> Scope<'a> {
    // A component's props are its parameters, as far as a reader of the
    // source can know: a call site decides them.
    let props = function.props.iter().flatten().map(|p| p.name.as_str());
    Rc::new(
        function
            .arguments
            .iter()
            .map(|a| a.as_str())
            .chain(props)
            .map(|name| (name, Binding::Opaque))
            .collect(),
    )
}

/// The expressions a function's body can answer: each `return`, the
/// trailing expression included, at the top of the body or one
/// conditional down.
fn results_of<'a>(block: &'a crate::parser::Block, out: &mut Vec<&'a Expression>) {
    use crate::parser::Statement as S;
    for statement in &block.statement_list {
        match statement {
            S::Return(r) => {
                if let Some(value) = &r.value {
                    out.push(value);
                }
            }
            S::Conditional(c) => {
                for (_, branch) in &c.branches {
                    results_of(branch, out);
                }
                if let Some(branch) = &c.else_block {
                    results_of(branch, out);
                }
            }
            _ => {}
        }
    }
}

/// The value a block evaluates to when it is a `match` arm: its trailing
/// expression.
fn tail_of(block: &crate::parser::Block) -> Option<&Expression> {
    use crate::parser::Statement as S;
    match block.statement_list.last()? {
        S::Return(r) => r.value.as_ref(),
        S::Expression(e) => Some(&e.value),
        _ => None,
    }
}

impl<'a> Corpus<'a> {
    fn new(files: &'a [(String, crate::parser::Function)]) -> Self {
        let mut tops = HashMap::new();
        let mut globals: HashMap<&'a str, Vec<&'a str>> = HashMap::new();
        for (file, module) in files {
            let scope = scope_of_block(file, &module.body);
            for name in scope.keys() {
                globals.entry(*name).or_default().push(file.as_str());
            }
            tops.insert(file.as_str(), Rc::new(scope));
        }
        Self { tops, globals }
    }

    /// Every binding `name` can have from inside `scopes`, with the scopes
    /// its definition reads names from.
    fn bindings(&self, name: &str, scopes: &[Scope<'a>]) -> Vec<(Binding<'a>, Vec<Scope<'a>>)> {
        for depth in (0..scopes.len()).rev() {
            if let Some(binding) = scopes[depth].get(name) {
                return vec![(*binding, scopes[..=depth].to_vec())];
            }
        }
        self.globals
            .get(name)
            .map(|files| {
                files
                    .iter()
                    .filter_map(|file| {
                        let top = self.tops.get(file)?;
                        let binding = *top.get(name)?;
                        Some((binding, vec![top.clone()]))
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Follow `expr` through names, calls of known functions, member
    /// accesses into known maps and `match` arms, and hand every
    /// expression it can end at to `f`, with the file it is written in
    /// and the scopes it reads names from. What it cannot follow it hands
    /// over as it is, and [`Self::lower`] calls that opaque.
    fn resolve(
        &self,
        expr: &'a Expression,
        file: &'a str,
        scopes: &[Scope<'a>],
        fuel: u8,
        f: &mut dyn FnMut(&'a Expression, &'a str, &[Scope<'a>]),
    ) {
        use crate::parser::Literal as L;
        use Expression as E;
        if fuel == 0 {
            return f(expr, file, scopes);
        }
        match expr {
            E::Grouping(g) => self.resolve(&g.value, file, scopes, fuel, f),
            E::Literal(L::Identifier(name)) => {
                let bindings = self.bindings(name.as_str(), scopes);
                if bindings.is_empty() {
                    return f(expr, file, scopes);
                }
                for (binding, at) in bindings {
                    match binding {
                        Binding::Value(def_file, value) => {
                            self.resolve(value, def_file, &at, fuel - 1, f)
                        }
                        Binding::Opaque => f(expr, file, scopes),
                    }
                }
            }
            E::Match(m) => {
                for (_, arm) in &m.arms {
                    if let Some(tail) = tail_of(arm) {
                        self.resolve(tail, file, scopes, fuel - 1, f);
                    }
                }
            }
            E::Call(call) => {
                let mut functions = Vec::new();
                self.resolve(
                    &call.callee,
                    file,
                    scopes,
                    fuel - 1,
                    &mut |callee, at_file, at| match callee {
                        E::Literal(L::Function(function)) => {
                            functions.push((function, at_file, at.to_vec()))
                        }
                        _ => {}
                    },
                );
                if functions.is_empty() {
                    return f(expr, file, scopes);
                }
                for (function, def_file, mut at) in functions {
                    at.push(scope_of_params(function));
                    at.push(Rc::new(scope_of_block(def_file, &function.body)));
                    let mut results = Vec::new();
                    results_of(&function.body, &mut results);
                    for result in results {
                        self.resolve(result, def_file, &at, fuel - 1, f);
                    }
                }
            }
            E::MemberAccess(access) => {
                let property = access.property.as_str();
                let mut found = false;
                self.resolve(
                    &access.object,
                    file,
                    scopes,
                    fuel - 1,
                    &mut |object, at_file, at| {
                        if let E::Literal(L::Map(map)) = object {
                            self.member(map, property, at_file, at, fuel - 1, &mut |v, vf, vs| {
                                found = true;
                                f(v, vf, vs)
                            });
                        }
                    },
                );
                if !found {
                    f(expr, file, scopes)
                }
            }
            _ => f(expr, file, scopes),
        }
    }

    /// `map.property`: the entry written in the literal, or failing that
    /// the entry a spread into it carries.
    fn member(
        &self,
        map: &'a crate::parser::Map,
        property: &str,
        file: &'a str,
        scopes: &[Scope<'a>],
        fuel: u8,
        f: &mut dyn FnMut(&'a Expression, &'a str, &[Scope<'a>]),
    ) {
        use crate::parser::Literal as L;
        if let Some((_, value)) = map
            .properties
            .iter()
            .rev()
            .find(|(k, _)| k.as_str() == property)
        {
            return self.resolve(value, file, scopes, fuel, f);
        }
        if fuel == 0 {
            return;
        }
        for (_, spread) in &map.spreads {
            self.resolve(spread, file, scopes, fuel - 1, &mut |base, at_file, at| {
                if let Expression::Literal(L::Map(inner)) = base {
                    self.member(inner, property, at_file, at, fuel - 1, f);
                }
            });
        }
    }

    /// What `expr` is, as far as the source says.
    fn lower(
        &self,
        expr: &'a Expression,
        file: &'a str,
        scopes: &[Scope<'a>],
        fuel: u8,
    ) -> Node<'a> {
        let mut alternatives = Vec::new();
        self.resolve(expr, file, scopes, fuel, &mut |end, at_file, at| {
            alternatives.push(self.lower_end(end, at_file, at, fuel.saturating_sub(1)));
        });
        match alternatives.len() {
            0 => Node::Opaque,
            1 => alternatives.pop().unwrap_or(Node::Opaque),
            _ => Node::Any(alternatives),
        }
    }

    fn lower_end(
        &self,
        expr: &'a Expression,
        file: &'a str,
        scopes: &[Scope<'a>],
        fuel: u8,
    ) -> Node<'a> {
        use crate::parser::Literal as L;
        match expr {
            Expression::Literal(L::String(s, _)) => Node::Str(s),
            Expression::Literal(L::Map(map)) => {
                let mut entries = Vec::new();
                // Every key the map is made of is a key somebody wrote, so a
                // spread's keys are checked as this map's, at the line they
                // were written on. Order does not matter to a check.
                if fuel > 0 {
                    for (_, spread) in &map.spreads {
                        let base = self.lower(spread, file, scopes, fuel - 1);
                        collect_entries(base, &mut entries);
                    }
                }
                for (key, value) in &map.properties {
                    entries.push(Entry {
                        key: key.as_str(),
                        at: At {
                            span: key.span,
                            file,
                        },
                        value: match fuel {
                            0 => Node::Opaque,
                            _ => self.lower(value, file, scopes, fuel - 1),
                        },
                    });
                }
                Node::Map(entries)
            }
            Expression::Literal(L::Array(array)) if fuel > 0 => Node::List(
                array
                    .elements
                    .iter()
                    .map(|e| self.lower(e, file, scopes, fuel - 1))
                    .collect(),
            ),
            _ => Node::Opaque,
        }
    }
}

/// A spread's entries, moved into the map it spreads into.
fn collect_entries<'a>(node: Node<'a>, out: &mut Vec<Entry<'a>>) {
    match node {
        Node::Map(entries) => out.extend(entries),
        Node::Any(alternatives) => {
            for alternative in alternatives {
                collect_entries(alternative, out);
            }
        }
        _ => {}
    }
}

// ---------------------------------------------------------------------
// The checker.
// ---------------------------------------------------------------------

struct Check<'a> {
    widget: String,
    origin: Origin<'a>,
    out: Vec<Violation>,
}

enum Origin<'a> {
    /// A parsed file: spans mean something, and each key carries its file.
    Source,
    /// A built widget: the VM call path is all there is.
    Built(&'a str),
}

impl<'a> Check<'a> {
    fn site(&self, at: At) -> Site {
        match self.origin {
            Origin::Source => Site::Source {
                file: at.file.to_string(),
                line: at.span.start_line,
                column: at.span.start_column,
            },
            Origin::Built(path) => Site::Built {
                path: path.to_string(),
            },
        }
    }

    fn push(
        &mut self,
        at: At,
        path: String,
        kind: Kind,
        found: &str,
        known: &'static [&'static str],
    ) {
        let site = self.site(at);
        self.out.push(Violation {
            site,
            widget: self.widget.clone(),
            path,
            kind,
            found: found.to_string(),
            known,
            suggestion: match kind {
                Kind::Misplaced | Kind::Missing => None,
                _ => nearest(found, known),
            },
        });
    }

    fn key(&mut self, at: At, path: String, found: &str, known: &'static [&'static str]) {
        self.push(at, path, Kind::Key, found, known);
    }

    /// A string value in a closed set. `fold` mirrors whether the builder
    /// lowercases before matching — where it does not, `"Hidden"` really
    /// is silently wrong and saying so is a true positive.
    fn enum_value(
        &mut self,
        at: At,
        path: &str,
        node: &Node,
        known: &'static [&'static str],
        fold: bool,
    ) {
        for n in node.each() {
            let Node::Str(found) = n else {
                continue;
            };
            let probe = if fold {
                found.to_lowercase()
            } else {
                found.to_string()
            };
            if !known.contains(&probe.as_str()) {
                self.push(at, path.to_string(), Kind::Value, found, known);
            }
        }
    }

    /// Every key of a map against a flat set, with no descent.
    fn map_keys(&mut self, path: &str, node: &Node, known: &'static [&'static str]) {
        for entry in node.entries() {
            if !known.contains(&entry.key) {
                self.key(entry.at, format!("{path}.{}", entry.key), entry.key, known);
            }
        }
    }

    fn size(&mut self, at: At, path: &str, node: &Node) {
        self.enum_value(at, path, node, SIZES, true);
        self.map_keys(path, node, GROW_KEYS);
    }

    fn border(&mut self, path: &str, node: &Node) {
        for n in node.each() {
            let entries = n.entries();
            let uniform = entries
                .iter()
                .any(|e| matches!(e.key, "width" | "color" | "style"));
            for entry in entries {
                let child = format!("{path}.{}", entry.key);
                match (entry.key, uniform) {
                    ("width", _) => {}
                    ("color", _) => self.map_keys(&child, &entry.value, COLOR_KEYS),
                    ("style", _) => {
                        self.enum_value(entry.at, &child, &entry.value, BORDER_STYLES, true)
                    }
                    ("gradient", _) => self.gradient(&child, &entry.value),
                    ("top" | "right" | "bottom" | "left", false) => {
                        self.border_side(&child, &entry.value)
                    }
                    _ => self.key(entry.at, child, entry.key, BORDER_KEYS),
                }
            }
        }
    }

    fn border_side(&mut self, path: &str, node: &Node) {
        for entry in node.entries() {
            let child = format!("{path}.{}", entry.key);
            match entry.key {
                "width" => {}
                "color" => self.map_keys(&child, &entry.value, COLOR_KEYS),
                "style" => self.enum_value(entry.at, &child, &entry.value, BORDER_STYLES, true),
                _ => self.key(entry.at, child, entry.key, BORDER_SIDE_KEYS),
            }
        }
    }

    /// A `transition:` value: one spring for everything, or a map from
    /// animated property to its spring. `keys` is what the widget
    /// animates.
    fn transition(&mut self, at: At, path: &str, node: &Node, keys: &'static [&'static str]) {
        self.enum_value(at, path, node, SPRINGS, false);
        for entry in node.entries() {
            let child = format!("{path}.{}", entry.key);
            if !keys.contains(&entry.key) {
                self.key(entry.at, child, entry.key, keys);
                continue;
            }
            self.enum_value(entry.at, &child, &entry.value, SPRINGS, false);
            self.map_keys(&child, &entry.value, SPRING_KEYS);
        }
    }

    fn position(&mut self, at: At, path: &str, node: &Node) {
        self.enum_value(at, path, node, &["static"], false);
        for entry in node.entries() {
            let child = format!("{path}.{}", entry.key);
            match entry.key {
                "type" => self.enum_value(entry.at, &child, &entry.value, POSITION_KINDS, false),
                "x" | "y" => {}
                _ => self.key(entry.at, child, entry.key, POSITION_KEYS),
            }
        }
    }

    /// One shadow layer: its keys, and its colour's.
    fn shadow_layer(&mut self, path: &str, node: &Node, known: &'static [&'static str]) {
        self.map_keys(path, node, known);
        self.descend_color(path, node);
    }

    /// One entry of a flex style map. Mirrors
    /// `apply_flex_style_from_map` arm for arm.
    fn flex_style_entry(&mut self, path: &str, key: &str, at: At, value: &Node) {
        match key {
            "direction" => self.enum_value(at, path, value, DIRECTIONS, true),
            "main_alignment" | "cross_alignment" => {
                self.enum_value(at, path, value, ALIGNMENTS, true)
            }
            "width" | "height" => self.size(at, path, value),
            "flex_wrap" => self.enum_value(at, path, value, WRAPS, false),
            "padding" | "margin" => self.map_keys(path, value, SPACING_KEYS),
            "background_color" => self.map_keys(path, value, COLOR_KEYS),
            "border" => self.border(path, value),
            "corner_radius" | "corner_chamfer" => self.map_keys(path, value, CORNER_KEYS),
            "inner_glow" => self.shadow_layer(path, value, INNER_GLOW_KEYS),
            // One layer, or a list of them.
            "shadow" => {
                for n in value.each() {
                    match n {
                        Node::List(layers) => {
                            for (i, layer) in layers.iter().enumerate() {
                                self.shadow_layer(&format!("{path}[{i}]"), layer, BOX_SHADOW_KEYS);
                            }
                        }
                        other => self.shadow_layer(path, other, BOX_SHADOW_KEYS),
                    }
                }
            }
            "background_gradient" => self.gradient(path, value),
            "tilt" => self.map_keys(path, value, TILT_KEYS),
            "position" => self.position(at, path, value),
            "overflow" => self.enum_value(at, path, value, OVERFLOWS, false),
            "cursor" => self.enum_value(at, path, value, CURSOR_ROLES, false),
            "transform" => self.map_keys(path, value, TRANSFORM_KEYS),
            "transform_origin" => {
                self.enum_value(at, path, value, TRANSFORM_ORIGINS, false);
                self.map_keys(path, value, ANCHOR_OFFSET_KEYS);
            }
            "backdrop_filter" => self.map_keys(path, value, BACKDROP_FILTER_KEYS),
            "transition" => self.transition(at, path, value, TRANSITION_KEYS),
            "stagger" => {
                self.map_keys(path, value, STAGGER_KEYS);
                for entry in value.entries() {
                    if entry.key == "exit_order" {
                        self.enum_value(
                            entry.at,
                            &format!("{path}.exit_order"),
                            &entry.value,
                            STAGGER_ORDERS,
                            false,
                        );
                    }
                }
            }
            // gap, background_image, scroll_follow_end, opacity, max_width,
            // max_height: no closed vocabulary below them.
            _ => {}
        }
    }

    /// One entry of a text style map. Mirrors
    /// `apply_text_style_from_map`.
    fn text_style_entry(&mut self, path: &str, key: &str, at: At, value: &Node) {
        match key {
            "color" => self.map_keys(path, value, COLOR_KEYS),
            "align" => self.enum_value(at, path, value, TEXT_ALIGNS, true),
            "weight" => self.enum_value(at, path, value, FONT_WEIGHTS, true),
            "decoration" => self.enum_value(at, path, value, DECORATIONS, true),
            "width" | "height" => self.size(at, path, value),
            "outline" => self.shadow_layer(path, value, OUTLINE_KEYS),
            "shadow" => self.shadow_layer(path, value, SHADOW_KEYS),
            "transition" => self.transition(at, path, value, TEXT_TRANSITION_KEYS),
            _ => {}
        }
    }

    /// A gradient map: its keys, its `kind`, its `center`, each stop.
    fn gradient(&mut self, path: &str, node: &Node) {
        for entry in node.entries() {
            let child = format!("{path}.{}", entry.key);
            match entry.key {
                "kind" => self.enum_value(entry.at, &child, &entry.value, GRADIENT_KINDS, false),
                "center" => self.map_keys(&child, &entry.value, ANCHOR_OFFSET_KEYS),
                "stops" => {
                    for n in entry.value.each() {
                        if let Node::List(stops) = n {
                            for (i, stop) in stops.iter().enumerate() {
                                self.shadow_layer(
                                    &format!("{child}[{i}]"),
                                    stop,
                                    GRADIENT_STOP_KEYS,
                                );
                            }
                        }
                    }
                }
                "angle" | "spin" => {}
                _ => self.key(entry.at, child, entry.key, GRADIENT_KEYS),
            }
        }
    }

    /// A `cycle:` map: `period`, and a peak of opacity and transform.
    fn cycle(&mut self, path: &str, node: &Node) {
        for entry in node.entries() {
            let child = format!("{path}.{}", entry.key);
            match entry.key {
                "period" => {}
                "to" => {
                    self.map_keys(&child, &entry.value, CYCLE_PEAK_KEYS);
                    for peak in entry.value.entries() {
                        if peak.key == "transform" {
                            self.map_keys(
                                &format!("{child}.transform"),
                                &peak.value,
                                TRANSFORM_KEYS,
                            );
                        }
                    }
                }
                _ => self.key(entry.at, child, entry.key, CYCLE_KEYS),
            }
        }
    }

    fn descend_color(&mut self, path: &str, node: &Node) {
        for entry in node.entries() {
            if entry.key == "color" {
                self.map_keys(&format!("{path}.color"), &entry.value, COLOR_KEYS);
            }
        }
    }

    fn style_map(
        &mut self,
        slot: &str,
        kind: StyleKind,
        properties: &'static [&'static str],
        node: &Node,
    ) {
        let known: &'static [&'static str] = match kind {
            StyleKind::Flex => FLEX_STYLE_KEYS,
            StyleKind::Text => TEXT_STYLE_KEYS,
            StyleKind::Grid => GRID_STYLE_KEYS,
            // The union is checked by hand below; this is only what a
            // violation is reported against.
            StyleKind::FlexAndText => FLEX_STYLE_KEYS,
            StyleKind::None => return,
        };
        for entry in node.entries() {
            let key = entry.key;
            let path = format!("{slot}.{key}");
            let in_flex = FLEX_STYLE_KEYS.contains(&key);
            let in_text = TEXT_STYLE_KEYS.contains(&key);
            let in_grid = GRID_STYLE_KEYS.contains(&key);
            let recognised = match kind {
                StyleKind::Flex => in_flex,
                StyleKind::Text => in_text,
                StyleKind::FlexAndText => in_flex || in_text,
                StyleKind::Grid => in_grid,
                StyleKind::None => false,
            };
            if !recognised {
                // A property the widget reads beside `style` is the
                // likeliest thing to find inside it, and the most
                // misleading to call unknown: it *is* a word masque has.
                if properties.contains(&key) && !style_slots(&self.widget).contains(&key) {
                    self.push(entry.at, path, Kind::Misplaced, key, properties);
                } else {
                    self.key(entry.at, path, key, known);
                }
                continue;
            }
            let (at, value) = (entry.at, &entry.value);
            match kind {
                StyleKind::Flex => self.flex_style_entry(&path, key, at, value),
                StyleKind::Text => self.text_style_entry(&path, key, at, value),
                StyleKind::FlexAndText => {
                    // A key both appliers claim (`width`, `height`) means
                    // the same thing to both, so checking it once is
                    // enough and checking it twice would double-report.
                    if in_flex {
                        self.flex_style_entry(&path, key, at, value);
                    } else {
                        self.text_style_entry(&path, key, at, value);
                    }
                }
                StyleKind::Grid => match key {
                    "padding" | "margin" => self.map_keys(&path, value, SPACING_KEYS),
                    "background_color" | "cell_color" => self.map_keys(&path, value, COLOR_KEYS),
                    "corner_radius" | "corner_chamfer" => self.map_keys(&path, value, CORNER_KEYS),
                    _ => {}
                },
                StyleKind::None => {}
            }
        }
    }

    /// The whole of one widget: its property names, its style maps, and
    /// the closed-set values in its root properties.
    fn widget(&mut self, properties: &[(&str, At, Node)]) {
        let Some((known, style_kind)) = widget_vocabulary(&self.widget) else {
            return;
        };
        let slots = style_slots(&self.widget);
        for (key, at, value) in properties {
            if !known.contains(key) && !GRID_PLACEMENT.contains(key) {
                self.key(*at, key.to_string(), key, known);
                continue;
            }
            if slots.contains(key) {
                self.style_map(key, style_kind, known, value);
                continue;
            }
            // `states: { hover: {…}, … }` — a map of style maps, each
            // checked as the widget's style is.
            if *key == "states" {
                let states = match self.widget.as_str() {
                    "text" => TEXT_STATES,
                    _ => FLEX_STATES,
                };
                for entry in value.entries() {
                    let path = format!("states.{}", entry.key);
                    if !states.contains(&entry.key) {
                        self.key(entry.at, path, entry.key, states);
                        continue;
                    }
                    self.style_map(&path, style_kind, known, &entry.value);
                }
                continue;
            }
            // Root properties with a closed vocabulary of their own.
            // `Presence { mode }` and every `Portal` string are already
            // hard errors in the builder, so they are not repeated here.
            if self.widget == "flex" && *key == "cycle" {
                self.cycle(key, value);
            }
            if self.widget == "portal" && *key == "anchor_offset" {
                self.map_keys(key, value, ANCHOR_OFFSET_KEYS);
            }
            if self.widget == "slider" && SLIDER_COLOR_PROPERTIES.contains(key) {
                self.map_keys(key, value, COLOR_KEYS);
            }
            if self.widget == "pad" && PAD_COLOR_PROPERTIES.contains(key) {
                self.map_keys(key, value, COLOR_KEYS);
            }
            if self.widget == "pad" && *key == "rest" {
                self.map_keys(key, value, &["x", "y"]);
            }
        }
    }
}

impl Check<'_> {
    /// A component call site against the component's declared props: every
    /// property written must be a prop, and every prop with no default
    /// must be written.
    fn component(
        &mut self,
        call: &crate::parser::Widget,
        file: &str,
        props: &[crate::parser::Prop],
    ) {
        let declared = intern(props.iter().map(|p| p.name.get()).collect());
        for (key, _) in &call.properties {
            let key_name = key.get();
            if !declared.contains(&key_name.as_str()) {
                self.key(
                    At {
                        span: key.span,
                        file,
                    },
                    key_name.clone(),
                    &key_name,
                    declared,
                );
            }
        }
        for prop in props.iter().filter(|p| p.default.is_none()) {
            let name = prop.name.get();
            if !call.properties.iter().any(|(k, _)| k.get() == name) {
                self.push(
                    At {
                        span: call.identifier.span,
                        file,
                    },
                    name.clone(),
                    Kind::Missing,
                    &name,
                    declared,
                );
            }
        }
    }
}

/// A component's prop names as the `'static` list a [`Violation`] carries.
/// Interned: the same declaration found again is the same slice, so a
/// document reloaded a thousand times holds one copy per distinct list.
fn intern(names: Vec<String>) -> &'static [&'static str] {
    static TABLE: Mutex<Vec<&'static [&'static str]>> = Mutex::new(Vec::new());
    let mut table = TABLE.lock().expect("vocabulary intern table poisoned");
    if let Some(found) = table
        .iter()
        .find(|known| known.len() == names.len() && known.iter().zip(&names).all(|(a, b)| a == b))
    {
        return found;
    }
    let leaked: Vec<&'static str> = names
        .into_iter()
        .map(|n| &*Box::leak(n.into_boxed_str()))
        .collect();
    let leaked: &'static [&'static str] = Box::leak(leaked.into_boxed_slice());
    table.push(leaked);
    leaked
}

/// Whether the checker reads a property's value at all. The rest — the
/// children, the handlers, the text — are not followed, which is most of
/// what a scan would otherwise spend its time on.
fn is_checked_property(widget: &str, key: &str) -> bool {
    style_slots(widget).contains(&key)
        || matches!(
            (widget, key),
            ("flex", "cycle")
                | ("flex" | "text", "states")
                | ("portal", "anchor_offset")
                | ("pad", "rest")
                | ("slider", "fill_color" | "thumb_color" | "track_color")
                | ("pad", "dot_color" | "ring_color")
        )
}

// ---------------------------------------------------------------------
// Feeder 1: parsed source files.
// ---------------------------------------------------------------------

/// Every violation in one `.masque` source, with file, line and column.
///
/// [`scan_sources`] with one file: names the file defines are followed,
/// and names it imports are not.
pub fn scan_source(file: &str, source: &str) -> Vec<Violation> {
    scan_sources(&[(file.to_string(), source.to_string())])
}

/// Every violation in a document made of several files — the document
/// and what it imports — with file, line and column.
///
/// Sees what the authors wrote, followed as far as the source can say: a
/// style map written in place, a `let`-bound one, one spread into
/// another (`{ ...glass, width: 440 }`), the arms of a `match`, a member
/// of a map (`tokens.panel`), and what a helper returns when it is
/// called. A name defined at the top level of any file in `files` is
/// followed into that file, and a violation is reported at the line the
/// key was written on, whichever file that is. A parameter, a host value
/// and anything computed are opaque and checked against nothing; the
/// builder feeder is what reads those, for the widgets a run builds.
///
/// A file that does not parse is skipped; a parse error has its own
/// diagnostics and burying it under a second set of them helps nobody.
pub fn scan_sources(files: &[(String, String)]) -> Vec<Violation> {
    let parsed: Vec<(String, crate::parser::Function)> = files
        .iter()
        .filter_map(|(file, source)| {
            let tokens = crate::scanner::Scanner::new(source.clone()).scan();
            let module = crate::parser::Parser::new(tokens).parse().ok()?;
            Some((file.clone(), module))
        })
        .collect();
    let corpus = Corpus::new(&parsed);
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for (file, module) in &parsed {
        let top = corpus.tops[file.as_str()].clone();
        let mut scopes = vec![top];
        walk_block_items(
            &module.body,
            file.as_str(),
            &mut scopes,
            &mut |widget, file, scopes| {
                // A widget literal naming a binding is a component call,
                // exactly as the compiler reads it: its properties are props.
                let written = widget.identifier.get();
                let bindings = corpus.bindings(written.as_str(), scopes);
                if !bindings.is_empty() {
                    let mut check = Check {
                        widget: written.clone(),
                        origin: Origin::Source,
                        out: Vec::new(),
                    };
                    for (binding, at) in bindings {
                        if let Binding::Value(def_file, value) = binding {
                            corpus.resolve(value, def_file, &at, FUEL, &mut |end, _, _| {
                                if let Expression::Literal(crate::parser::Literal::Function(f)) =
                                    end
                                {
                                    if let Some(props) = &f.props {
                                        check.component(widget, file, props);
                                    }
                                }
                            });
                        }
                    }
                    for violation in check.out {
                        if seen.insert((
                            violation.site.clone(),
                            violation.kind,
                            violation.found.clone(),
                        )) {
                            out.push(violation);
                        }
                    }
                    return;
                }
                let name = written.to_lowercase();
                if widget_vocabulary(&name).is_none() {
                    return;
                }
                let properties: Vec<(&str, At, Node)> = widget
                    .properties
                    .iter()
                    .map(|(key, value)| {
                        let node = match is_checked_property(&name, key.as_str()) {
                            true => corpus.lower(value, file, scopes, FUEL),
                            false => Node::Opaque,
                        };
                        (
                            key.as_str(),
                            At {
                                span: key.span,
                                file,
                            },
                            node,
                        )
                    })
                    .collect();
                let mut check = Check {
                    widget: name,
                    origin: Origin::Source,
                    out: Vec::new(),
                };
                check.widget(&properties);
                // One definition read by fifty widgets is one mistake.
                for violation in check.out {
                    if seen.insert((
                        violation.site.clone(),
                        violation.kind,
                        violation.found.clone(),
                    )) {
                        out.push(violation);
                    }
                }
            },
        );
    }
    out.sort_by(|a, b| match (&a.site, &b.site) {
        (
            Site::Source {
                file: fa,
                line: la,
                column: ca,
            },
            Site::Source {
                file: fb,
                line: lb,
                column: cb,
            },
        ) => (fa, la, ca).cmp(&(fb, lb, cb)),
        _ => a.site.to_string().cmp(&b.site.to_string()),
    });
    out
}

type Visit<'v, 'a> = dyn FnMut(&'a crate::parser::Widget, &'a str, &[Scope<'a>]) + 'v;

/// A block's statements, inside a scope of the block's own `let`s. The
/// module's top level is the caller's scope already.
fn walk_block<'a>(
    block: &'a crate::parser::Block,
    file: &'a str,
    scopes: &mut Vec<Scope<'a>>,
    f: &mut Visit<'_, 'a>,
) {
    scopes.push(Rc::new(scope_of_block(file, block)));
    walk_block_items(block, file, scopes, f);
    scopes.pop();
}

fn walk_block_items<'a>(
    block: &'a crate::parser::Block,
    file: &'a str,
    scopes: &mut Vec<Scope<'a>>,
    f: &mut Visit<'_, 'a>,
) {
    for statement in &block.statement_list {
        walk_statement(statement, file, scopes, f);
    }
}

fn with_variable<'a>(
    name: &'a str,
    scopes: &mut Vec<Scope<'a>>,
    body: impl FnOnce(&mut Vec<Scope<'a>>),
) {
    scopes.push(Rc::new(HashMap::from([(name, Binding::Opaque)])));
    body(scopes);
    scopes.pop();
}

fn walk_statement<'a>(
    statement: &'a crate::parser::Statement,
    file: &'a str,
    scopes: &mut Vec<Scope<'a>>,
    f: &mut Visit<'_, 'a>,
) {
    use crate::parser::Statement as S;
    match statement {
        S::Expression(s) => walk_expression(&s.value, file, scopes, f),
        S::Declare(s) => walk_expression(&s.value, file, scopes, f),
        S::DeclareState(s) => walk_expression(&s.value, file, scopes, f),
        S::Assign(s) => walk_expression(&s.value, file, scopes, f),
        S::Log(s) => walk_expression(&s.value, file, scopes, f),
        S::Return(s) => {
            if let Some(value) = &s.value {
                walk_expression(value, file, scopes, f);
            }
        }
        S::Conditional(s) => {
            for (condition, block) in &s.branches {
                walk_expression(condition, file, scopes, f);
                walk_block(block, file, scopes, f);
            }
            if let Some(block) = &s.else_block {
                walk_block(block, file, scopes, f);
            }
        }
        S::ForLoop(s) => {
            walk_expression(&s.range_start, file, scopes, f);
            walk_expression(&s.range_end, file, scopes, f);
            with_variable(s.variable.as_str(), scopes, |scopes| {
                walk_block(&s.body, file, scopes, f)
            });
        }
        S::ScreenDeclaration(s) => walk_expression(&s.view, file, scopes, f),
        S::Import(_)
        | S::RecordDeclaration(_)
        | S::HostStateDeclaration(_)
        | S::EventsDeclaration(_)
        | S::SelectDeclaration(_) => {}
    }
}

fn walk_expression<'a>(
    expr: &'a Expression,
    file: &'a str,
    scopes: &mut Vec<Scope<'a>>,
    f: &mut Visit<'_, 'a>,
) {
    use crate::parser::Literal as L;
    use Expression as E;
    match expr {
        E::Widget(widget) => {
            f(widget, file, scopes);
            for (_, value) in &widget.properties {
                walk_expression(value, file, scopes, f);
            }
        }
        E::Literal(L::Map(map)) => {
            for value in map.values() {
                walk_expression(value, file, scopes, f);
            }
        }
        E::Literal(L::Array(array)) => {
            for element in &array.elements {
                walk_expression(element, file, scopes, f);
            }
        }
        E::Literal(L::Function(function)) => {
            scopes.push(scope_of_params(function));
            for prop in function.props.iter().flatten() {
                if let Some(default) = &prop.default {
                    walk_expression(default, file, scopes, f);
                }
            }
            walk_block(&function.body, file, scopes, f);
            scopes.pop();
        }
        E::Literal(_) => {}
        E::Unary(e) => walk_expression(&e.value, file, scopes, f),
        E::Binary(e) => {
            walk_expression(&e.left, file, scopes, f);
            walk_expression(&e.right, file, scopes, f);
        }
        E::Grouping(e) => walk_expression(&e.value, file, scopes, f),
        E::MemberAccess(e) => walk_expression(&e.object, file, scopes, f),
        E::Call(e) => {
            walk_expression(&e.callee, file, scopes, f);
            for argument in &e.arguments {
                walk_expression(argument, file, scopes, f);
            }
        }
        E::IndexAccess(e) => {
            walk_expression(&e.object, file, scopes, f);
            walk_expression(&e.index, file, scopes, f);
        }
        E::Range(e) => {
            walk_expression(&e.start, file, scopes, f);
            walk_expression(&e.end, file, scopes, f);
        }
        E::ForLoop(e) | E::SpreadForLoop(e) => {
            walk_expression(&e.range_start, file, scopes, f);
            walk_expression(&e.range_end, file, scopes, f);
            with_variable(e.variable.as_str(), scopes, |scopes| {
                walk_block(&e.body, file, scopes, f)
            });
        }
        E::Spread(e) => walk_expression(&e.inner, file, scopes, f),
        E::Match(e) => {
            walk_expression(&e.scrutinee, file, scopes, f);
            for (pattern, block) in &e.arms {
                walk_expression(pattern, file, scopes, f);
                walk_block(block, file, scopes, f);
            }
        }
        E::PrefixIncrement(_) | E::PostfixIncrement(_) => {}
    }
}

// ---------------------------------------------------------------------
// Feeder 2: the widget builder.
// ---------------------------------------------------------------------

/// Where the builder's findings go.
///
/// Shared by clone with the [`WidgetRegistry`](super::builder::WidgetRegistry)
/// the runtime hands out each frame, so a hot reload's fresh registry
/// still reports into the same place.
///
/// De-duplicated: a widget rebuilt sixty times a second is one mistake,
/// not sixty, and a list that grows without bound is a leak dressed as a
/// diagnostic.
#[derive(Default)]
pub struct Sink {
    seen: std::collections::HashSet<String>,
    violations: Vec<Violation>,
}

impl Sink {
    /// Record a violation the first time it is seen, printing it once.
    fn record(&mut self, violation: Violation) {
        if !self.seen.insert(violation.signature()) {
            return;
        }
        eprintln!("[masque] {violation}");
        self.violations.push(violation);
    }

    pub fn violations(&self) -> &[Violation] {
        &self.violations
    }

    pub fn is_empty(&self) -> bool {
        self.violations.is_empty()
    }
}

/// The handle a registry carries when strict vocabulary is on.
pub type SinkHandle = Arc<Mutex<Sink>>;

/// Check one built widget's descriptor. Called by every built-in factory
/// when — and only when — the host asked for it.
pub(crate) fn check_descriptor(
    sink: &SinkHandle,
    identifier: &str,
    owned_path: &str,
    properties: &HashMap<String, Value>,
) {
    let name = identifier.to_lowercase();
    if widget_vocabulary(&name).is_none() {
        return;
    }
    let nowhere = At {
        span: Span::zero(),
        file: "",
    };
    let nodes: Vec<(&str, At, Node)> = properties
        .iter()
        .map(|(key, value)| (key.as_str(), nowhere, node_from_value(value)))
        .collect();
    let mut check = Check {
        widget: name,
        origin: Origin::Built(owned_path),
        out: Vec::new(),
    };
    check.widget(&nodes);
    if check.out.is_empty() {
        return;
    }
    let mut sink = sink.lock().expect("vocabulary sink poisoned");
    for violation in check.out {
        sink.record(violation);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scan(source: &str) -> Vec<String> {
        // A source that does not parse scans clean, by design; a fixture
        // that does not parse would therefore pass every "nothing is
        // reported" assertion below without testing anything.
        let tokens = crate::scanner::Scanner::new(source.to_string()).scan();
        crate::parser::Parser::new(tokens)
            .parse()
            .unwrap_or_else(|e| panic!("fixture does not parse: {e:?}"));
        scan_source("t.masque", source)
            .iter()
            .map(|v| format!("{}|{:?}|{}", v.path, v.kind, v.found))
            .collect()
    }

    #[test]
    fn a_click_listener_is_mouse_down() {
        let found = scan(r#"let main = fn () { Flex { on_click: fn () { 1 } } };"#);
        assert_eq!(found, vec!["on_click|Key|on_click"]);
    }

    #[test]
    fn a_text_size_is_size() {
        let found = scan(r#"let main = fn () { Text { text: "x", style: { font_size: 42 } } };"#);
        assert_eq!(found, vec!["style.font_size|Key|font_size"]);
    }

    #[test]
    fn a_wrapping_row_says_flex_wrap() {
        let found = scan(r#"let main = fn () { Flex { style: { wrap: true } } };"#);
        assert_eq!(found, vec!["style.wrap|Key|wrap"]);
        assert_eq!(
            scan_source(
                "t.masque",
                r#"let main = fn () { Flex { style: { wrap: "wrap" } } };"#
            )[0]
            .suggestion,
            Some("flex_wrap")
        );
    }

    /// The subtle one: a *value*, in a closed set, that reads as `start`
    /// and lays out plausibly for as long as the children `"grow"`.
    #[test]
    fn stretch_is_not_a_cross_alignment() {
        let found = scan(r#"let main = fn () { Flex { style: { cross_alignment: "stretch" } } };"#);
        assert_eq!(found, vec![r#"style.cross_alignment|Value|stretch"#]);
    }

    #[test]
    fn the_alignments_that_exist_are_not_reported() {
        for value in ALIGNMENTS {
            let source = format!(
                r#"let main = fn () {{ Flex {{ style: {{ cross_alignment: "{value}" }} }} }};"#
            );
            assert!(scan(&source).is_empty(), "{value} should be accepted");
        }
    }

    #[test]
    fn a_style_key_on_the_wrong_widget_is_reported() {
        // `gap` is a Flex key; a Text has no gap and never had one.
        let found = scan(r#"let main = fn () { Text { text: "x", style: { gap: 4 } } };"#);
        assert_eq!(found, vec!["style.gap|Key|gap"]);
    }

    #[test]
    fn a_text_input_takes_both_vocabularies() {
        let source = r#"let main = fn () {
            TextInput { value: "x", style: { gap: 4, size: 12, letter_spacing: 1 } }
        };"#;
        assert!(scan(source).is_empty());
    }

    #[test]
    fn a_widget_this_crate_does_not_own_is_not_checked() {
        // A host-registered widget reads whatever properties it likes.
        assert!(scan(r#"let main = fn () { Dial { needle: 3, wobble: "yes" } };"#).is_empty());
    }

    #[test]
    fn grid_placement_is_legal_on_any_child() {
        let source = r#"let main = fn () {
            Grid { children: [ Flex { grid_col: 1, grid_row_span: 2 } ] }
        };"#;
        assert!(scan(source).is_empty());
    }

    #[test]
    fn a_nested_map_key_is_checked_too() {
        let found =
            scan(r#"let main = fn () { Flex { style: { padding: { top: 4, botom: 4 } } } };"#);
        assert_eq!(found, vec!["style.padding.botom|Key|botom"]);
    }

    #[test]
    fn a_corner_map_that_would_be_dropped_whole_is_reported() {
        // All four keys are required; one typo drops the entire radius.
        let found = scan(
            r#"let main = fn () { Flex { style: { corner_radius: { tl: 4, top_right: 4, bottom_left: 4, bottom_right: 4 } } } };"#,
        );
        assert_eq!(found, vec!["style.corner_radius.tl|Key|tl"]);
    }

    /// A `let`-bound style map is read where it was bound, and reported
    /// at the line its key was written on.
    #[test]
    fn a_bound_style_map_is_followed_to_its_definition() {
        let source = r#"
            let s = { anything_at_all: 1 };
            let main = fn () { Flex { style: s } };"#;
        assert_eq!(
            scan(source),
            vec!["style.anything_at_all|Key|anything_at_all"]
        );
        assert_eq!(
            scan_source("t.masque", source)[0].site,
            Site::Source {
                file: "t.masque".into(),
                line: 2,
                column: 23
            }
        );
    }

    /// What the source cannot know is checked against nothing: a
    /// parameter shadows a top-level name of the same spelling, and a
    /// host value is not a map the scan can read.
    #[test]
    fn a_parameter_or_a_host_value_is_checked_against_nothing() {
        let source = r#"
            let s = { anything_at_all: 1 };
            let card = fn (s: map) { Flex { style: s } };
            let main = fn () { Flex { style: host.look, children: [card({ width: 1 })] } };"#;
        assert!(scan(source).is_empty(), "{:?}", scan(source));
    }

    #[test]
    fn a_spread_a_match_a_member_and_a_helper_are_followed() {
        let source = r#"
            let glass = { blurr: 4 };
            let tokens = { panel: { paddin: 2 } };
            let hot = { opacty: 1 };
            let tint = fn (on: bool) { let m = { colr: 1 }; m };
            let main = fn () {
              Flex {
                style: { ...glass, width: 4 },
                hover_style: match on { true => hot, false => tokens.panel },
                exit: tint(true),
              }
            };"#;
        let mut found = scan(source);
        found.sort();
        assert_eq!(
            found,
            vec![
                "exit.colr|Key|colr",
                "hover_style.opacty|Key|opacty",
                "hover_style.paddin|Key|paddin",
                "style.blurr|Key|blurr",
            ]
        );
    }

    /// A document's imports share its environment, so a name one file
    /// binds is followed from another, and reported in the file it was
    /// written in.
    #[test]
    fn a_name_another_file_binds_is_followed_into_that_file() {
        let found = scan_sources(&[
            (
                "doc.masque".into(),
                "let main = fn () { Flex { style: { ...look } } };".into(),
            ),
            ("look.masque".into(), "let look = {\n  margn: 4 };".into()),
        ]);
        assert_eq!(found.len(), 1);
        assert_eq!(
            found[0].site,
            Site::Source {
                file: "look.masque".into(),
                line: 2,
                column: 3
            }
        );
        assert_eq!(found[0].suggestion, Some("margin"));
    }

    /// One definition read by many widgets is one mistake.
    #[test]
    fn a_shared_mistake_is_reported_once() {
        let source = r#"
            let s = { colr: 1 };
            let main = fn () { Flex { children: [Flex { style: s }, Flex { hover_style: s }] } };"#;
        assert_eq!(scan(source).len(), 1);
    }

    /// A widget property inside a style map is a word masque has, in the
    /// wrong place, and the report says so rather than calling it unknown.
    #[test]
    fn a_widget_property_inside_style_is_misplaced() {
        let found = scan_source(
            "t.masque",
            r#"let main = fn () { Flex { style: { block_interactions: false } } };"#,
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].kind, Kind::Misplaced);
        assert!(
            found[0].to_string().contains("beside `style`"),
            "{}",
            found[0]
        );
    }

    /// The sub-keys of every map-valued style key are closed sets.
    #[test]
    fn a_map_valued_keys_sub_keys_are_checked() {
        let source = r#"let main = fn () { Flex { style: {
            padding: { horizontal: 12 },
            margin: { vertical: 4 },
            border: { width: 1, colour: { r: 1, g: 1, b: 1, a: 1 } },
            transition: { opacity: { stiffnes: 300 }, size: "spring" },
            shadow: [{ blur: 4, offset: 2 }],
        } } };"#;
        let mut found = scan(source);
        found.sort();
        assert_eq!(
            found,
            vec![
                "style.border.colour|Key|colour",
                "style.margin.vertical|Key|vertical",
                "style.padding.horizontal|Key|horizontal",
                "style.shadow[0].offset|Key|offset",
                "style.transition.opacity.stiffnes|Key|stiffnes",
                "style.transition.size|Key|size",
            ]
        );
    }

    #[test]
    fn hover_and_exit_styles_are_style_maps() {
        let source = r#"let main = fn () {
            Flex { hover_style: { wrap: true }, exit: { opacty: 0 } }
        };"#;
        let mut found = scan(source);
        found.sort();
        assert_eq!(
            found,
            vec!["exit.opacty|Key|opacty", "hover_style.wrap|Key|wrap"]
        );
    }

    #[test]
    fn the_new_properties_pass_clean_and_their_neighbours_do_not() {
        let source = r#"let main = fn () {
            Flex {
              keydown: { ctrl_k: fn () { 1 }, escape: fn () { 1 } },
              children: [
                TextInput { value: "", placeholder: "Name", on_blur: fn (v: string) { v }, style: { align: "right" } },
                Slider { value: 0.5, min: 0, max: 1, step: 0.25, on_change: fn (v: float) { v }, on_commit: fn (v: float) { v },
                         track_color: { r: 1, g: 1, b: 1, a: 255 }, fill_color: { r: 1, g: 1, b: 1, a: 255 },
                         thumb_color: { r: 1, g: 1, b: 1, a: 255 }, style: { width: "grow" } },
                Portal { open: true, layer: "popover", anchor: "parent", backdrop: "dismiss",
                         dismiss: fn () { 1 }, children: [] },
              ],
            }
        };"#;
        assert!(scan(source).is_empty(), "{:?}", scan(source));
        assert_eq!(
            scan(r#"let main = fn () { TextInput { value: "", placeholdr: "x" } };"#),
            vec!["placeholdr|Key|placeholdr"]
        );
        assert_eq!(
            scan(r#"let main = fn () { Slider { value: 0, track_colour: { r: 1 } } };"#),
            vec!["track_colour|Key|track_colour"]
        );
        assert_eq!(
            scan(r#"let main = fn () { Slider { value: 0, thumb_color: { red: 1 } } };"#),
            vec!["thumb_color.red|Key|red"]
        );
        assert_eq!(
            scan(r#"let main = fn () { Portal { open: true, on_dismiss: fn () { 1 } } };"#),
            vec!["on_dismiss|Key|on_dismiss"]
        );
    }

    #[test]
    fn an_edit_away_is_suggested_and_a_guess_is_not() {
        assert_eq!(nearest("opacty", FLEX_STYLE_KEYS), Some("opacity"));
        assert_eq!(nearest("font_size", TEXT_STYLE_KEYS), Some("size"));
        assert_eq!(nearest("radius", FLEX_STYLE_KEYS), Some("corner_radius"));
        assert_eq!(nearest("on_click", FLEX_PROPERTIES), None);
        // As close to one as to the other: say nothing, list both.
        assert_eq!(nearest("translate", TRANSFORM_KEYS), None);
    }
}
