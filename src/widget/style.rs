use crate::widget::animation::{TransitionConfig, TransitionSet};
use crate::widget::WidgetRef;

/// Represents either the horizontal or vertical axis, used to unify
/// row/column logic in layout calculations.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Axis {
    Horizontal,
    Vertical,
}

impl Axis {
    /// Returns the perpendicular axis.
    pub fn cross(&self) -> Axis {
        match self {
            Axis::Horizontal => Axis::Vertical,
            Axis::Vertical => Axis::Horizontal,
        }
    }
}

/// The semantic pointer role a widget declares — the CSS `cursor`
/// property, deliberately decoupled from event listeners. A widget can
/// consume clicks without inviting them (a scroll surface, a drag
/// capture, an opaque panel that only swallows presses) and, conversely,
/// declare `Pointer` on something whose handler lives elsewhere. Masque
/// only *classifies*; the host renders the actual glyph from
/// [`UI::hovered_cursor`](crate::widget::UI::hovered_cursor). The enum starts small
/// (interactive / not) and can grow — `Grab`, `Text` — without breaking
/// hosts that only distinguish `Pointer` from the default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CursorRole {
    /// No affordance declared — inherit the ambient cursor (default).
    #[default]
    Default,
    /// A clickable control: the host should show its "interactive" cursor.
    Pointer,
}

/// Controls how content that exceeds the container bounds is handled.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Overflow {
    /// Content is not clipped and may render outside the container (default).
    #[default]
    Visible,
    /// Content is clipped to the container bounds.
    Hidden,
    /// Content is clipped and can be scrolled with the mouse wheel.
    Scroll,
}

#[derive(Debug, Clone)]
pub struct FlexStyle {
    pub position: Position,
    pub width: Size,
    pub height: Size,
    /// A ceiling on the height the rules above resolve, in logical pixels
    /// (CSS `max-height`). `None` is no ceiling. A `height: "shrink"` box
    /// with a ceiling grows with its content until it reaches it; with
    /// `overflow: "scroll"` it then scrolls what no longer fits.
    pub max_height: Option<f32>,
    /// A ceiling on the width the rules above resolve, in logical pixels
    /// (CSS `max-width`); the width twin of [`Self::max_height`]. A
    /// `width: "grow"` box with a ceiling takes its share up to it, and a
    /// parent's `main_alignment` (or `cross_alignment`, in a column) places
    /// the clamped box in what is left — which is how a centred column of
    /// readable width is written.
    pub max_width: Option<f32>,
    pub direction: Direction,
    pub main_alignment: Alignment,
    pub cross_alignment: Alignment,
    /// When `true`, row-direction children that exceed the container's
    /// main-axis size wrap onto a new line. Only meaningful for row
    /// directions; column wrap is not supported.
    pub flex_wrap: bool,
    pub gap: f32,
    pub padding: Padding,
    pub margin: Margin,
    pub border: Border,
    pub corners: Corners,
    pub background_color: Option<Color>,
    /// A gradient painted over `background_color` and under any
    /// `background_image` (see [`Gradient`]).
    pub background_gradient: Option<Gradient>,
    pub background_image: Option<String>,
    pub text_size: Option<f32>,
    pub text_color: Option<Color>,
    pub overflow: Overflow,
    /// The pointer role this widget declares (CSS `cursor`). Independent
    /// of event listeners: authored where the affordance lives, resolved
    /// leaf-wins by [`UI::hovered_cursor`](crate::widget::UI::hovered_cursor) so a
    /// child inherits its interactive parent's cursor for free. Does not
    /// affect layout or paint — Masque never draws the cursor.
    pub cursor: CursorRole,
    /// Scroll containers only: keep the view pinned to the END of the
    /// content as it grows — the chat-log convention. The first layout
    /// lands on the latest content (no ease-in), and any growth while the
    /// view sits at the bottom re-pins it there; scrolling up disengages
    /// the follow until the user returns to the bottom. Ignored unless
    /// `overflow` is [`Overflow::Scroll`].
    pub scroll_follow_end: bool,
    /// Paint-time opacity applied to the widget and its descendants.
    /// 1.0 is fully opaque; values less than 1.0 trigger a Skia layer
    /// composite. Does not affect layout.
    pub opacity: Opacity,
    /// Paint-time affine transform applied to the widget and its
    /// descendants. Pivots around [`Self::transform_origin`]. Does not
    /// affect layout or hit-testing (hit-tests ignore the transform for
    /// now).
    pub transform: Transform,
    /// The point a transform's scale and rotation pivot around, as a
    /// fraction of the widget's own box (CSS `transform-origin`). Paint
    /// only, and not animated: a change snaps.
    pub transform_origin: TransformOrigin,
    /// Paint-time backdrop filter applied to the canvas content
    /// underneath this widget's border box (i.e. the panel "frosts"
    /// what's behind it). `None` is a no-op. The filter is captured
    /// when this widget paints its own background; descendants
    /// render normally on top of the blurred composite.
    pub backdrop_filter: Option<BackdropFilter>,
    /// Paint-time inset glow drawn inside the border box. `None` is a
    /// no-op. Renders after the background fill and before children so
    /// it sits beneath descendant content (matches CSS `box-shadow: inset`).
    pub inner_glow: Option<InnerGlow>,
    /// Paint-time drop shadows cast by the border box onto the canvas
    /// beneath it (CSS outer `box-shadow`), as many layers as CSS allows:
    /// a tight contact shadow, an ambient haze and a long soft drop are
    /// three, and no one of them can stand in for the others. The first
    /// listed is on top, as in CSS. Empty is a no-op. Renders before the
    /// background fill so the panel sits on top of its own shadows.
    pub shadows: Vec<Shadow>,
    /// Tip toward the pointer while hovered (see [`Tilt`]). Paint only.
    pub tilt: Option<Tilt>,
    /// Spring-driven transitions declared for specific style properties.
    /// Empty by default — properties snap to new values unless opted in.
    pub transitions: TransitionSet,
    /// Group-moment cascade for this container's CHILDREN. When set, the
    /// container injects per-child spring delays at the three moments it
    /// owns — construction, entry restart, and a parent-initiated exit
    /// cascade — so children stagger in/out by index. Children inserted
    /// or removed individually by reconciliation are deliberately NOT
    /// delayed: the stagger belongs to the group, not the item. Offsets
    /// compose by summation through nested staggered containers.
    pub stagger: Option<StaggerConfig>,
}

/// Per-child delay cascade declared on a container — see
/// [`FlexStyle::stagger`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StaggerConfig {
    /// Seconds between consecutive children's entry springs.
    pub step: f32,
    /// Seconds between consecutive children's exit springs in a
    /// parent-initiated exit cascade. Defaults to `step`; set 0 for an
    /// entry-only stagger (everything leaves together).
    pub exit_step: f32,
    /// Which end of the list the exit cascade starts from.
    pub exit_order: StaggerOrder,
}

/// Direction of a [`StaggerConfig`] exit cascade.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum StaggerOrder {
    /// Same order as entry: the first child leaves first.
    Forward,
    /// Mirror of entry: the last child leaves first, so the list peels
    /// away the way it arrived (default).
    #[default]
    Reverse,
}

/// What a panel does to the canvas behind it: a Gaussian blur, then a
/// saturation (CSS `backdrop-filter: blur(14px) saturate(130%)`).
///
/// Sigma is in unscaled pixels — Skia's symmetric kernel sigma. Values
/// of 8–16 read as "frosted glass" over typical UI imagery; values
/// above ~32 collapse to a near-uniform tint and aren't worth the cost.
///
/// `saturate` is a factor: `1` leaves the colour alone, `1.3` is CSS's
/// `saturate(130%)`, `0` is greyscale. Blurring averages colours toward
/// grey, so glass that only blurs reads duller than what is behind it; a
/// little saturation gives the colour back.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BackdropFilter {
    pub blur: f32,
    pub saturate: f32,
}

impl Default for BackdropFilter {
    fn default() -> Self {
        Self {
            blur: 0.0,
            saturate: 1.0,
        }
    }
}

impl BackdropFilter {
    /// True when the filter would do anything useful — call sites use
    /// this to skip the (expensive) save-layer for a no-op filter.
    pub fn is_active(&self) -> bool {
        self.blur > 0.0 || self.saturate != 1.0
    }
}

/// Single-scalar opacity wrapped so it has a non-zero `Default`. Values
/// are clamped to `[0, 1]` at paint time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Opacity(pub f32);

impl Default for Opacity {
    fn default() -> Self {
        Self(1.0)
    }
}

impl Opacity {
    pub const OPAQUE: Self = Self(1.0);
    pub fn value(self) -> f32 {
        self.0.clamp(0.0, 1.0)
    }
    pub fn is_opaque(self) -> bool {
        self.value() >= 1.0
    }
}

/// Affine transform with separate translation, scale, and rotation
/// components. Composed at paint time as
/// `translate(pivot) * rotate * scale * translate(-pivot) * translate(tx, ty)`
/// so scale and rotation pivot around the widget's
/// [`TransformOrigin`] — its center unless the style says otherwise.
///
/// A translation has two parts that add: a length in logical pixels, and
/// a percentage of the widget's own laid-out size (`translate_x: "-100%"`,
/// as CSS writes it). The percentage is what lets a panel of any width
/// slide exactly its own width off an edge without the document knowing
/// how wide it is; it is resolved against the layout rect at paint time
/// ([`Transform::resolved`]), and in percent rather than as a fraction so
/// the springs' settle threshold stays well under a pixel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transform {
    pub translate_x: f32,
    pub translate_y: f32,
    /// Percent of the widget's own width, added to `translate_x`.
    pub translate_x_percent: f32,
    /// Percent of the widget's own height, added to `translate_y`.
    pub translate_y_percent: f32,
    pub scale_x: f32,
    pub scale_y: f32,
    /// Rotation in degrees. Positive rotates clockwise (Skia convention).
    pub rotate: f32,
    /// Rotation about the horizontal axis through the pivot, in degrees,
    /// as CSS `rotateX`: positive tips the top edge away from the viewer.
    pub rotate_x: f32,
    /// Rotation about the vertical axis through the pivot, in degrees, as
    /// CSS `rotateY`: positive tips the right edge away from the viewer.
    pub rotate_y: f32,
    /// How far the viewer stands from the plane, in logical pixels (CSS
    /// `perspective()`); what makes `rotate_x` / `rotate_y` foreshorten
    /// rather than merely squash. `0` is no perspective. Not sprung: a
    /// change snaps.
    pub perspective: f32,
}

/// Where a [`Transform`] pivots, as fractions of the widget's own laid-out
/// box: `(0, 0)` is the top-left corner, `(0.5, 0.5)` the center, `(1, 1)`
/// the bottom-right. A bar that drains is a full-width fill scaled on `x`
/// about its left edge — paint, where the same bar written as a `width`
/// would be a layout change on every step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransformOrigin {
    pub x: f32,
    pub y: f32,
}

impl TransformOrigin {
    pub const CENTER: Self = Self { x: 0.5, y: 0.5 };

    /// The origin a keyword names: `center`, an edge (`left`, `right`,
    /// `top`, `bottom`), or a corner (`top_left`, …). `None` for any other
    /// word.
    pub fn from_keyword(word: &str) -> Option<Self> {
        let (x, y) = match word {
            "center" => (0.5, 0.5),
            "left" => (0.0, 0.5),
            "right" => (1.0, 0.5),
            "top" => (0.5, 0.0),
            "bottom" => (0.5, 1.0),
            "top_left" => (0.0, 0.0),
            "top_right" => (1.0, 0.0),
            "bottom_left" => (0.0, 1.0),
            "bottom_right" => (1.0, 1.0),
            _ => return None,
        };
        Some(Self { x, y })
    }

    /// The pivot in the same space as `rect`.
    pub fn pivot_in(&self, rect: &super::rect::Rect) -> (f32, f32) {
        (rect.x + rect.width * self.x, rect.y + rect.height * self.y)
    }
}

impl Default for TransformOrigin {
    fn default() -> Self {
        Self::CENTER
    }
}

impl Default for Transform {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Transform {
    pub const IDENTITY: Self = Self {
        translate_x: 0.0,
        translate_y: 0.0,
        translate_x_percent: 0.0,
        translate_y_percent: 0.0,
        scale_x: 1.0,
        scale_y: 1.0,
        rotate: 0.0,
        rotate_x: 0.0,
        rotate_y: 0.0,
        perspective: 0.0,
    };

    /// Whether this transform moves nothing. A perspective with no
    /// rotation out of the plane changes nothing either.
    pub fn is_identity(&self) -> bool {
        self.translate_x == 0.0
            && self.translate_y == 0.0
            && self.translate_x_percent == 0.0
            && self.translate_y_percent == 0.0
            && self.scale_x == 1.0
            && self.scale_y == 1.0
            && self.rotate == 0.0
            && !self.is_3d()
    }

    /// Whether it turns the plane out of the screen, which a 2D matrix
    /// cannot say.
    pub fn is_3d(&self) -> bool {
        self.rotate_x != 0.0 || self.rotate_y != 0.0
    }

    /// The transform `t` of the way from `self` to `other`, component by
    /// component. The perspective is `other`'s once it is past halfway,
    /// as a value that cannot be blended must be somewhere.
    pub fn lerp(&self, other: &Self, t: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        Self {
            translate_x: mix(self.translate_x, other.translate_x),
            translate_y: mix(self.translate_y, other.translate_y),
            translate_x_percent: mix(self.translate_x_percent, other.translate_x_percent),
            translate_y_percent: mix(self.translate_y_percent, other.translate_y_percent),
            scale_x: mix(self.scale_x, other.scale_x),
            scale_y: mix(self.scale_y, other.scale_y),
            rotate: mix(self.rotate, other.rotate),
            rotate_x: mix(self.rotate_x, other.rotate_x),
            rotate_y: mix(self.rotate_y, other.rotate_y),
            perspective: match t < 0.5 {
                true => self.perspective,
                false => other.perspective,
            },
        }
    }

    /// The same transform with its percentages folded into the pixel
    /// translation, against a box `width` × `height`. What paint reads.
    pub fn resolved(&self, width: f32, height: f32) -> Self {
        Self {
            translate_x: self.translate_x + self.translate_x_percent / 100.0 * width,
            translate_y: self.translate_y + self.translate_y_percent / 100.0 * height,
            translate_x_percent: 0.0,
            translate_y_percent: 0.0,
            ..*self
        }
    }
}

impl Default for FlexStyle {
    fn default() -> Self {
        Self {
            position: Position::Static,
            width: Size::Shrink,
            height: Size::Shrink,
            max_height: None,
            max_width: None,
            direction: Direction::Row,
            main_alignment: Alignment::Start,
            cross_alignment: Alignment::Start,
            flex_wrap: false,
            gap: 0.0,
            padding: Padding::identity(),
            margin: Margin::identity(),
            border: Border::identity(),
            corners: Corners::identity(),
            background_color: None,
            background_gradient: None,
            background_image: None,
            text_size: None,
            text_color: None,
            overflow: Overflow::Visible,
            cursor: CursorRole::Default,
            scroll_follow_end: false,
            opacity: Opacity::OPAQUE,
            transform: Transform::IDENTITY,
            transform_origin: TransformOrigin::CENTER,
            backdrop_filter: None,
            inner_glow: None,
            shadows: Vec::new(),
            tilt: None,
            transitions: TransitionSet::default(),
            stagger: None,
        }
    }
}

impl FlexStyle {
    /// Creates a new builder for constructing a FlexStyle
    pub fn builder() -> FlexStyleBuilder {
        FlexStyleBuilder::default()
    }

    /// Total inset (padding + margin + border) on the left side.
    pub fn inset_left(&self) -> f32 {
        self.padding.get_left() + self.margin.get_left() + self.border.get_left()
    }

    /// Total inset (padding + margin + border) on the top side.
    pub fn inset_top(&self) -> f32 {
        self.padding.get_top() + self.margin.get_top() + self.border.get_top()
    }

    /// Total inset (padding + margin + border) on the right side.
    pub fn inset_right(&self) -> f32 {
        self.padding.get_right() + self.margin.get_right() + self.border.get_right()
    }

    /// Total inset (padding + margin + border) on the bottom side.
    pub fn inset_bottom(&self) -> f32 {
        self.padding.get_bottom() + self.margin.get_bottom() + self.border.get_bottom()
    }

    /// Total horizontal inset (left + right).
    pub fn horizontal_inset(&self) -> f32 {
        self.inset_left() + self.inset_right()
    }

    /// Total vertical inset (top + bottom).
    pub fn vertical_inset(&self) -> f32 {
        self.inset_top() + self.inset_bottom()
    }

    /// Compare only the fields that affect layout — skipping paint-only
    /// fields (`opacity`, `transform`, `*_color`, `background_image`,
    /// `inner_glow`), `corners` (visual corner shape doesn't change
    /// box dimensions), and `transitions` (which doesn't impl `PartialEq`
    /// and gates how animations interpolate, not what the layout pass
    /// produces).
    ///
    /// Used by [`FlexWidget::update`] to decide whether to bubble a
    /// `needs_layout` signal up the tree on reconcile.
    pub fn layout_equal(&self, other: &Self) -> bool {
        self.position == other.position
            && self.width == other.width
            && self.height == other.height
            && self.max_height == other.max_height
            && self.max_width == other.max_width
            && self.direction == other.direction
            && self.main_alignment == other.main_alignment
            && self.cross_alignment == other.cross_alignment
            && self.flex_wrap == other.flex_wrap
            && self.gap == other.gap
            && self.padding == other.padding
            && self.margin == other.margin
            && self.border == other.border
            && self.text_size == other.text_size
            && self.overflow == other.overflow
    }

    /// Equal in every PAINT-affecting field — the appearance complement of
    /// [`layout_equal`]. Two styles that are both `layout_equal` and
    /// `paint_equal` render identically.
    ///
    /// Used by [`FlexWidget::update`] to mark `needs_repaint` when only a
    /// widget's appearance changed (no geometry): e.g. a selected chip flipping
    /// its `background_color` to the accent. Without this, such a change updates
    /// the widget's style but is never redrawn until an unrelated layout/text
    /// change forces a repaint. (`border` and `text_size` affect layout and are
    /// covered by `layout_equal`; `transitions`/`stagger` are animation config,
    /// not appearance.)
    pub fn paint_equal(&self, other: &Self) -> bool {
        self.background_color == other.background_color
            && self.text_color == other.text_color
            && self.background_image == other.background_image
            && self.corners == other.corners
            && self.opacity == other.opacity
            && self.transform == other.transform
            && self.transform_origin == other.transform_origin
            && self.backdrop_filter == other.backdrop_filter
            && self.inner_glow == other.inner_glow
            && self.shadows == other.shadows
            && self.background_gradient == other.background_gradient
            && self.tilt == other.tilt
    }

    /// Returns the size along the given axis.
    pub fn size_on_axis(&self, axis: Axis) -> &Size {
        match axis {
            Axis::Horizontal => &self.width,
            Axis::Vertical => &self.height,
        }
    }

    /// Total inset (padding + margin + border) along the given axis.
    pub fn inset_on_axis(&self, axis: Axis) -> f32 {
        self.padding.total(axis) + self.margin.total(axis) + self.border.width_total(axis)
    }
}

/// Builder for constructing FlexStyle instances
#[derive(Debug, Clone)]
pub struct FlexStyleBuilder {
    style: FlexStyle,
}

impl FlexStyleBuilder {
    pub fn position(mut self, position: Position) -> Self {
        self.style.position = position;
        self
    }

    pub fn width(mut self, width: Size) -> Self {
        self.style.width = width;
        self
    }

    pub fn max_height(mut self, max_height: f32) -> Self {
        self.style.max_height = Some(max_height);
        self
    }

    pub fn max_width(mut self, max_width: f32) -> Self {
        self.style.max_width = Some(max_width);
        self
    }

    pub fn height(mut self, height: Size) -> Self {
        self.style.height = height;
        self
    }

    pub fn direction(mut self, direction: Direction) -> Self {
        self.style.direction = direction;
        self
    }

    pub fn main_alignment(mut self, alignment: Alignment) -> Self {
        self.style.main_alignment = alignment;
        self
    }

    pub fn cross_alignment(mut self, alignment: Alignment) -> Self {
        self.style.cross_alignment = alignment;
        self
    }

    /// Sets both main and cross alignment.
    pub fn align(mut self, main: Alignment, cross: Alignment) -> Self {
        self.style.main_alignment = main;
        self.style.cross_alignment = cross;
        self
    }

    pub fn gap(mut self, gap: f32) -> Self {
        self.style.gap = gap;
        self
    }

    pub fn padding(mut self, padding: Padding) -> Self {
        self.style.padding = padding;
        self
    }

    pub fn margin(mut self, margin: Margin) -> Self {
        self.style.margin = margin;
        self
    }

    pub fn border(mut self, border: Border) -> Self {
        self.style.border = border;
        self
    }

    pub fn corners(mut self, corners: Corners) -> Self {
        self.style.corners = corners;
        self
    }

    pub fn background_color(mut self, color: Color) -> Self {
        self.style.background_color = Some(color);
        self
    }

    pub fn background_color_opt(mut self, color: Option<Color>) -> Self {
        self.style.background_color = color;
        self
    }

    pub fn background_image(mut self, image_path: String) -> Self {
        self.style.background_image = Some(image_path);
        self
    }

    pub fn background_image_opt(mut self, image_path: Option<String>) -> Self {
        self.style.background_image = image_path;
        self
    }

    pub fn text_size(mut self, size: f32) -> Self {
        self.style.text_size = Some(size);
        self
    }

    pub fn text_size_opt(mut self, size: Option<f32>) -> Self {
        self.style.text_size = size;
        self
    }

    pub fn text_color(mut self, color: Color) -> Self {
        self.style.text_color = Some(color);
        self
    }

    pub fn text_color_opt(mut self, color: Option<Color>) -> Self {
        self.style.text_color = color;
        self
    }

    pub fn build(self) -> FlexStyle {
        self.style
    }
}

impl Default for FlexStyleBuilder {
    fn default() -> Self {
        Self {
            style: FlexStyle::default(),
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub enum Position {
    #[default]
    Static,
    Relative(f32, f32),
    Absolute(f32, f32),
}

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub enum Size {
    Grow(f32),
    #[default]
    Shrink,
    Fixed(f32),
    Percent(f32),
}

impl Size {
    /// Returns the fixed value if this is `Size::Fixed(v)`, otherwise `None`.
    pub fn as_fixed(&self) -> Option<f32> {
        match self {
            Size::Fixed(v) => Some(*v),
            _ => None,
        }
    }

    /// Returns the grow basis if this is `Size::Grow(basis)`, otherwise `0.0`.
    pub fn grow_basis(&self) -> f32 {
        match self {
            Size::Grow(basis) => *basis,
            _ => 0.0,
        }
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
}

/// An outline stroked around glyphs, painted *under* the fill so the fill
/// color stays crisp. `width` is the logical (unscaled) stroke width in
/// pixels; it is DPI-scaled at paint time like any other stroke.
#[derive(Debug, Clone, Copy)]
pub struct TextOutline {
    pub color: Color,
    pub width: f32,
}

/// One OpenType feature setting: a four-letter tag and its value, `1` on
/// and `0` off (a few features, such as `salt`, take an index).
pub type FontFeature = (String, i32);

#[derive(Debug, Clone)]
pub struct TextStyle {
    pub size: f32,
    pub color: Color,
    pub weight: FontWeight,
    pub decoration: TextDecoration,
    pub align: TextAlign,
    /// Controls layout width behavior for text widgets.
    pub width: Size,
    /// Controls layout height behavior for text widgets.
    pub height: Size,
    /// Optional registered font family name (e.g. `"heading"`).
    /// When `None`, the system default font is used.
    pub font: Option<String>,
    /// Optional outline stroked around glyphs. `None` draws no outline.
    pub outline: Option<TextOutline>,
    /// Drop shadows cast by the glyphs, painted under the outline and the
    /// fill in list order (CSS `text-shadow`). Empty draws none. The same
    /// [`Shadow`] a panel casts, and the same units: offsets in logical
    /// pixels, `blur` a Gaussian sigma in logical pixels, both DPI-scaled at
    /// paint time. Paint-only — a shadow never changes what the text
    /// measures.
    pub shadows: Vec<Shadow>,
    /// Extra tracking between glyphs, logical px (CSS `letter-spacing`).
    /// 0 = the font's natural fit. Scales with DPI alongside the font size.
    pub letter_spacing: f32,
    /// OpenType features this text turns on or off (`lnum`, `tnum`,
    /// `ss01`…), as tag and value, over the runtime's default features
    /// ([`crate::runtime::config::RuntimeConfig::with_default_font_features`]):
    /// a tag named here replaces the default's value for it. Empty adds
    /// nothing to the defaults.
    pub font_features: Vec<FontFeature>,
    /// The spring `color` travels on when it changes — a new value from
    /// the document, or the widget entering or leaving its `hover_style`.
    /// `None` snaps. Colour is the one text property that animates: it
    /// is paint-only, so a spring on it never re-measures anything.
    pub color_transition: Option<TransitionConfig>,
}

impl TextStyle {
    pub fn get_size(&self) -> f32 {
        self.size
    }

    pub fn get_color(&self) -> Color {
        self.color
    }

    pub fn get_weight(&self) -> FontWeight {
        self.weight
    }

    pub fn get_decoration(&self) -> TextDecoration {
        self.decoration
    }

    pub fn get_align(&self) -> TextAlign {
        self.align
    }

    pub fn get_font(&self) -> Option<&str> {
        self.font.as_deref()
    }

    pub fn get_outline(&self) -> Option<TextOutline> {
        self.outline
    }

    pub fn get_shadows(&self) -> &[Shadow] {
        &self.shadows
    }

    pub fn get_letter_spacing(&self) -> f32 {
        self.letter_spacing
    }

    pub fn get_font_features(&self) -> &[FontFeature] {
        &self.font_features
    }

    pub fn with_color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }

    /// Creates a new builder for constructing a TextStyle
    pub fn builder() -> TextStyleBuilder {
        TextStyleBuilder::default()
    }
}

/// Builder for constructing TextStyle instances
#[derive(Debug, Clone)]
pub struct TextStyleBuilder {
    style: TextStyle,
}

impl TextStyleBuilder {
    pub fn size(mut self, size: f32) -> Self {
        self.style.size = size;
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.style.color = color;
        self
    }

    pub fn weight(mut self, weight: FontWeight) -> Self {
        self.style.weight = weight;
        self
    }

    pub fn decoration(mut self, decoration: TextDecoration) -> Self {
        self.style.decoration = decoration;
        self
    }

    pub fn align(mut self, align: TextAlign) -> Self {
        self.style.align = align;
        self
    }

    pub fn font(mut self, name: String) -> Self {
        self.style.font = Some(name);
        self
    }

    pub fn shadow(mut self, shadow: Shadow) -> Self {
        self.style.shadows.push(shadow);
        self
    }

    pub fn outline(mut self, outline: TextOutline) -> Self {
        self.style.outline = Some(outline);
        self
    }

    pub fn letter_spacing(mut self, spacing: f32) -> Self {
        self.style.letter_spacing = spacing;
        self
    }

    pub fn build(self) -> TextStyle {
        self.style
    }
}

impl Default for TextStyleBuilder {
    fn default() -> Self {
        Self {
            style: TextStyle::default(),
        }
    }
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            size: 16.0,                      // Default font size
            color: Color::new(0, 0, 0, 255), // Default black color
            weight: FontWeight::Normal,
            decoration: TextDecoration::None,
            align: TextAlign::Left,
            // Width grows to fill its column allocation (so left/center/right
            // alignment has room to work); height shrinks to the glyph extent.
            // A Grow height let a default Text claim its parent's full height,
            // ballooning any Shrink row that held it — the height analogue of
            // the flex shrink-measurement bug.
            width: Size::Grow(1.0),
            height: Size::Shrink,
            font: None,
            outline: None,
            shadows: Vec::new(),
            letter_spacing: 0.0,
            font_features: Vec::new(),
            color_transition: None,
        }
    }
}

#[derive(Debug, Default, PartialEq, Clone)]
pub enum Direction {
    #[default]
    Row,
    Column,
    RowReverse,
    ColumnReverse,
}

impl Direction {
    pub fn is_row(&self) -> bool {
        matches!(self, Direction::Row | Direction::RowReverse)
    }

    pub fn is_reverse(&self) -> bool {
        matches!(self, Direction::RowReverse | Direction::ColumnReverse)
    }

    /// The primary axis along which children are laid out.
    pub fn main_axis(&self) -> Axis {
        if self.is_row() {
            Axis::Horizontal
        } else {
            Axis::Vertical
        }
    }

    /// The axis perpendicular to the main axis.
    pub fn cross_axis(&self) -> Axis {
        self.main_axis().cross()
    }

    pub fn update_main_axis_position(&self, x: &mut f32, y: &mut f32, delta: f32) {
        match self {
            Direction::Row | Direction::RowReverse => *x += delta,
            Direction::Column | Direction::ColumnReverse => *y += delta,
        }
    }

    pub fn get_grow_size(&self, basis: f32, sibling_basis: f32, available_size: f32) -> f32 {
        // If there's no available space (parent is constrained), return basis as minimum size
        if available_size <= 0.0 {
            return basis;
        }
        if sibling_basis == 0.0 {
            available_size
        } else {
            (basis / sibling_basis) * available_size
        }
    }

    pub fn get_shrink_size(
        &self,
        children: &[WidgetRef],
        get_dimensions: impl Fn(&WidgetRef) -> (f32, f32),
    ) -> f32 {
        if self.is_row() {
            children.iter().map(|child| get_dimensions(child).0).sum()
        } else {
            children.iter().map(|child| get_dimensions(child).1).sum()
        }
    }

    pub fn get_shrink_max_size(
        &self,
        children: &[WidgetRef],
        get_dimensions: impl Fn(&WidgetRef) -> (f32, f32),
    ) -> f32 {
        if self.is_row() {
            children
                .iter()
                .map(|child| get_dimensions(child).1)
                .max_by(|a, b| a.partial_cmp(b).unwrap())
                .unwrap_or(0.0)
        } else {
            children
                .iter()
                .map(|child| get_dimensions(child).0)
                .max_by(|a, b| a.partial_cmp(b).unwrap())
                .unwrap_or(0.0)
        }
    }
}

#[derive(Debug, Default, Clone, PartialEq)]
pub enum Alignment {
    #[default]
    Start,
    Center,
    End,
    SpaceBetween,
    SpaceAround,
}

impl Alignment {
    /// Calculates the position offset for a single item based on the alignment and available space
    pub fn get_offset(&self, item_size: f32, available_space: f32) -> f32 {
        match self {
            Alignment::Start => 0.0,
            Alignment::Center => (available_space - item_size) / 2.0,
            Alignment::End => available_space - item_size,
            Alignment::SpaceBetween | Alignment::SpaceAround => 0.0, // These are handled differently
        }
    }

    /// Calculates the spacing between items for SpaceBetween and SpaceAround alignments
    pub fn get_spacing(
        &self,
        total_items: usize,
        available_space: f32,
        total_item_size: f32,
    ) -> f32 {
        if total_items <= 1 {
            return 0.0;
        }

        match self {
            Alignment::SpaceBetween => {
                (available_space - total_item_size) / (total_items - 1) as f32
            }
            Alignment::SpaceAround => (available_space - total_item_size) / total_items as f32,
            _ => 0.0,
        }
    }

    /// Gets the initial offset for SpaceAround alignment
    pub fn get_space_around_offset(&self, spacing: f32) -> f32 {
        match self {
            Alignment::SpaceAround => spacing / 2.0,
            _ => 0.0,
        }
    }
}

/// Generic four-sided spacing (used for both padding and margin).
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Spacing {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

impl Spacing {
    pub fn identity() -> Self {
        Self {
            top: 0.0,
            right: 0.0,
            bottom: 0.0,
            left: 0.0,
        }
    }

    pub fn new(top: f32, right: f32, bottom: f32, left: f32) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
        }
    }

    pub fn all(value: f32) -> Self {
        Self {
            top: value,
            right: value,
            bottom: value,
            left: value,
        }
    }

    pub fn symmetric(horizontal: f32, vertical: f32) -> Self {
        Self {
            top: vertical,
            right: horizontal,
            bottom: vertical,
            left: horizontal,
        }
    }

    pub fn get_top(&self) -> f32 {
        self.top
    }

    pub fn get_right(&self) -> f32 {
        self.right
    }

    pub fn get_bottom(&self) -> f32 {
        self.bottom
    }

    pub fn get_left(&self) -> f32 {
        self.left
    }

    /// Returns the start-side value for the given axis (left for horizontal, top for vertical).
    pub fn start(&self, axis: Axis) -> f32 {
        match axis {
            Axis::Horizontal => self.left,
            Axis::Vertical => self.top,
        }
    }

    /// Returns the end-side value for the given axis (right for horizontal, bottom for vertical).
    pub fn end(&self, axis: Axis) -> f32 {
        match axis {
            Axis::Horizontal => self.right,
            Axis::Vertical => self.bottom,
        }
    }

    /// Returns the total (start + end) for the given axis.
    pub fn total(&self, axis: Axis) -> f32 {
        self.start(axis) + self.end(axis)
    }
}

pub type Padding = Spacing;
pub type Margin = Spacing;

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Border {
    pub top: BorderSide,
    pub right: BorderSide,
    pub bottom: BorderSide,
    pub left: BorderSide,
    /// A gradient the whole edge is painted in, in place of every side's
    /// colour (`border: { width: 1, gradient: { kind: "conic", … } }`).
    /// The sides keep their widths and styles; the gradient is laid over
    /// the border box, so a conic one turns light along the edge the way a
    /// lit surface catches it. `None` paints each side in its own colour.
    pub gradient: Option<Gradient>,
}

impl Border {
    pub fn identity() -> Self {
        Self {
            top: BorderSide::identity(),
            right: BorderSide::identity(),
            bottom: BorderSide::identity(),
            left: BorderSide::identity(),
            gradient: None,
        }
    }

    pub fn new(top: BorderSide, right: BorderSide, bottom: BorderSide, left: BorderSide) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
            gradient: None,
        }
    }

    pub fn get_top(&self) -> f32 {
        self.top.width
    }

    pub fn get_right(&self) -> f32 {
        self.right.width
    }

    pub fn get_bottom(&self) -> f32 {
        self.bottom.width
    }

    pub fn get_left(&self) -> f32 {
        self.left.width
    }

    /// Returns the start-side width for the given axis.
    pub fn width_start(&self, axis: Axis) -> f32 {
        match axis {
            Axis::Horizontal => self.left.width,
            Axis::Vertical => self.top.width,
        }
    }

    /// Returns the end-side width for the given axis.
    pub fn width_end(&self, axis: Axis) -> f32 {
        match axis {
            Axis::Horizontal => self.right.width,
            Axis::Vertical => self.bottom.width,
        }
    }

    /// Returns the total border width for the given axis.
    pub fn width_total(&self, axis: Axis) -> f32 {
        self.width_start(axis) + self.width_end(axis)
    }
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct BorderSide {
    pub width: f32,
    pub color: Color,
    pub style: BorderStyle,
}

impl BorderSide {
    pub fn identity() -> Self {
        Self {
            width: 0.0,
            color: Color::new(0, 0, 0, 255),
            style: BorderStyle::Solid,
        }
    }

    pub fn new(width: f32, color: Color, style: BorderStyle) -> Self {
        Self {
            width,
            color,
            style,
        }
    }
}

/// Shape of a single corner of a box. Each corner is independently
/// `Sharp` (90° vertex), `Round(r)` (quarter-circle of radius `r`), or
/// `Chamfer(c)` (diagonal cut taking `c` px off each adjacent side).
///
/// `Sharp` and `Round(0.0)` / `Chamfer(0.0)` are semantically equivalent;
/// constructors normalise zero-sized rounds/chamfers to `Sharp` so
/// downstream fast-path checks (e.g. `Corners::is_pure_round`) don't
/// have to special-case them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CornerShape {
    Sharp,
    Round(f32),
    Chamfer(f32),
}

impl Default for CornerShape {
    fn default() -> Self {
        Self::Sharp
    }
}

impl CornerShape {
    /// Build a `Round(n)`, normalising `n <= 0` to `Sharp`.
    pub fn round(n: f32) -> Self {
        if n > 0.0 {
            Self::Round(n)
        } else {
            Self::Sharp
        }
    }

    /// Build a `Chamfer(n)`, normalising `n <= 0` to `Sharp`.
    pub fn chamfer(n: f32) -> Self {
        if n > 0.0 {
            Self::Chamfer(n)
        } else {
            Self::Sharp
        }
    }

    /// Scalar size of this corner (radius for `Round`, chamfer depth for
    /// `Chamfer`, 0 for `Sharp`).
    pub fn size(self) -> f32 {
        match self {
            Self::Sharp => 0.0,
            Self::Round(r) => r,
            Self::Chamfer(c) => c,
        }
    }

    pub fn is_sharp(self) -> bool {
        matches!(self, Self::Sharp)
    }

    pub fn is_round(self) -> bool {
        matches!(self, Self::Round(_))
    }

    pub fn is_chamfer(self) -> bool {
        matches!(self, Self::Chamfer(_))
    }
}

/// Per-corner shape for a box. Each corner can independently be sharp,
/// rounded, or chamfered. The `corner_radius:` and `corner_chamfer:`
/// Masque style keys both write into this field — when both target the
/// same corner the later property in the style map wins (matches the
/// generic style-map duplicate-key rule).
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Corners {
    pub top_left: CornerShape,
    pub top_right: CornerShape,
    pub bottom_left: CornerShape,
    pub bottom_right: CornerShape,
}

impl Corners {
    /// The corners of a box grown by `by` on every side: a round corner's
    /// radius grows with it and a chamfer's cut too, and a sharp corner
    /// stays sharp — CSS `box-shadow`'s spread.
    pub fn grown(&self, by: f32) -> Self {
        let grow = |c: CornerShape| match c {
            CornerShape::Sharp => CornerShape::Sharp,
            CornerShape::Round(r) => CornerShape::round(r + by),
            CornerShape::Chamfer(n) => CornerShape::chamfer(n + by),
        };
        Self {
            top_left: grow(self.top_left),
            top_right: grow(self.top_right),
            bottom_left: grow(self.bottom_left),
            bottom_right: grow(self.bottom_right),
        }
    }

    pub fn identity() -> Self {
        Self {
            top_left: CornerShape::Sharp,
            top_right: CornerShape::Sharp,
            bottom_left: CornerShape::Sharp,
            bottom_right: CornerShape::Sharp,
        }
    }

    pub fn new(
        top_left: CornerShape,
        top_right: CornerShape,
        bottom_left: CornerShape,
        bottom_right: CornerShape,
    ) -> Self {
        Self {
            top_left,
            top_right,
            bottom_left,
            bottom_right,
        }
    }

    /// All four corners rounded with the same radius (normalises to
    /// `Sharp` when `radius <= 0`).
    pub fn all_round(radius: f32) -> Self {
        let s = CornerShape::round(radius);
        Self {
            top_left: s,
            top_right: s,
            bottom_left: s,
            bottom_right: s,
        }
    }

    /// All four corners chamfered with the same size.
    pub fn all_chamfer(size: f32) -> Self {
        let s = CornerShape::chamfer(size);
        Self {
            top_left: s,
            top_right: s,
            bottom_left: s,
            bottom_right: s,
        }
    }

    /// True when every corner is `Sharp`. Lets render backends skip
    /// path construction and just `fill_rect` / `draw_border` straight.
    pub fn is_all_sharp(&self) -> bool {
        self.top_left.is_sharp()
            && self.top_right.is_sharp()
            && self.bottom_left.is_sharp()
            && self.bottom_right.is_sharp()
    }

    /// True when every non-sharp corner is `Round`. Backends use this
    /// to stay on the existing rounded-rect fast path; mixed shapes
    /// or any `Chamfer` fall through to the general path builder.
    pub fn is_pure_round(&self) -> bool {
        let ok = |c: CornerShape| c.is_sharp() || c.is_round();
        ok(self.top_left) && ok(self.top_right) && ok(self.bottom_left) && ok(self.bottom_right)
    }
}

/// Paint-time inner glow drawn inside the border box. Modeled on
/// CSS `box-shadow: inset` — `blur` is the Gaussian sigma in unscaled
/// pixels; `spread` insets the stroke that many pixels from the border
/// edge so the glow appears to sit just inside the border. Skia
/// renders this as a stroked path with a blur mask filter, clipped to
/// the border-box interior so the glow can only spread inward.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct InnerGlow {
    pub color: Color,
    pub blur: f32,
    pub spread: f32,
    /// How far the glow's silhouette is shifted before it is clipped to the
    /// border box — CSS `box-shadow: inset <x> <y> …`. Zero is a ring, even
    /// all the way round; a positive `offset_y` pushes the ring down so only
    /// its top arc stays inside, which is the **rim** a top-lit surface
    /// catches on its upper edge and nowhere else.
    ///
    /// It exists because a ring cannot say where the light is. A panel lit
    /// from one direction has a bright top and a shaded bottom, and with no
    /// offset the only way to draw that was a child widget standing in for
    /// the edge — which does not follow a corner radius.
    pub offset_x: f32,
    pub offset_y: f32,
}

impl InnerGlow {
    /// Whether this glow draws anything. A shifted glow with no blur still
    /// draws — the spread alone gives it a width — so an offset counts as
    /// geometry the same way blur does.
    pub fn is_active(&self) -> bool {
        self.color.a > 0
            && (self.blur > 0.0
                || self.spread > 0.0
                || self.offset_x != 0.0
                || self.offset_y != 0.0)
    }
}

/// An outer drop shadow cast by a panel's border box — CSS `box-shadow`
/// (non-inset). The silhouette follows the panel's corner shape, grown by
/// `spread` on every side (a round corner's radius with it, as CSS does),
/// offset by `(offset_x, offset_y)` and softened by a Gaussian `blur`
/// sigma. A spread with no blur and no offset is a solid ring round the
/// box: CSS's `0 0 0 3px`, the focus ring.
///
/// Text shadows share the type and ignore `spread`; the vocabulary refuses
/// the key on a text style.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Shadow {
    pub color: Color,
    pub blur: f32,
    pub offset_x: f32,
    pub offset_y: f32,
    pub spread: f32,
}

impl Shadow {
    /// Whether this shadow draws anything. A negative spread alone (no
    /// blur, no offset) is a silhouette smaller than the box, hidden
    /// entirely under it, so only a positive one counts as geometry here.
    pub fn is_active(&self) -> bool {
        self.color.a > 0
            && (self.blur > 0.0 || self.offset_x != 0.0 || self.offset_y != 0.0 || self.spread > 0.0)
    }

    /// The same shadow with no colour: where a layer that exists at one
    /// end of a transition and not the other fades from or to, so the
    /// geometry holds still while the ink comes and goes.
    pub fn cleared(&self) -> Self {
        Self {
            color: Color::new(self.color.r, self.color.g, self.color.b, 0),
            ..*self
        }
    }
}

/// A gradient fill: a background (`background_gradient:`) or an edge
/// (`border: { gradient: … }`). CSS's three kinds, in CSS's conventions,
/// because those are the ones an author already holds in their head:
///
/// - **Linear** runs along `angle` degrees, `0` pointing up and `90` to the
///   right (`linear-gradient(135deg, …)` is `angle: 135`). The line passes
///   through the box's centre and is as long as the box's extent along it,
///   so the first stop sits on one corner and the last on the opposite one.
/// - **Radial** is an ellipse centred at `center` whose radii reach the
///   box's nearest sides (CSS `closest-side`): a glow that thins to nothing
///   exactly at the box's edge, with no ring.
/// - **Conic** sweeps clockwise round `center` starting at `angle` degrees,
///   `0` pointing up (`conic-gradient(from 290deg, …)` is `angle: 290`;
///   CSS's word is reserved here, and `angle` is the linear kind's too).
///   `spin` turns it: seconds per full turn, `0` for still. A turning edge
///   is the light travelling round a surface, which is a property of the
///   paint rather than of anything a transition could reach.
///
/// Stops are positions from `0` to `1` along the gradient (for a conic
/// one, a fraction of the turn), in order. Fewer than two stops draws
/// nothing.
#[derive(Debug, Clone, PartialEq)]
pub struct Gradient {
    pub kind: GradientKind,
    pub stops: Vec<GradientStop>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GradientKind {
    Linear {
        angle: f32,
    },
    Radial {
        center_x: f32,
        center_y: f32,
    },
    Conic {
        from: f32,
        center_x: f32,
        center_y: f32,
        /// Seconds per full clockwise turn; `0` holds still.
        spin: f32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GradientStop {
    pub at: f32,
    pub color: Color,
}

impl Gradient {
    /// Whether this gradient moves on its own, so the widget wearing it
    /// must be painted every frame.
    pub fn is_perpetual(&self) -> bool {
        matches!(self.kind, GradientKind::Conic { spin, .. } if spin != 0.0)
    }

    /// The gradient as it stands `clock` seconds after its widget was
    /// built: a spinning conic one turned by its share of a turn, and
    /// every other gradient as written. Paint reads this.
    pub fn at_time(&self, clock: f32) -> Self {
        match self.kind {
            GradientKind::Conic {
                from,
                center_x,
                center_y,
                spin,
            } if spin != 0.0 => Self {
                kind: GradientKind::Conic {
                    from: (from + 360.0 * clock / spin).rem_euclid(360.0),
                    center_x,
                    center_y,
                    spin,
                },
                stops: self.stops.clone(),
            },
            _ => self.clone(),
        }
    }
}

/// A box that tips toward the pointer while it is hovered: rotated about
/// its horizontal and vertical axes by up to `angle` degrees at its edges,
/// seen through `perspective` pixels, the side under the pointer pressed
/// away from the viewer. The rotation follows the pointer on a spring (the
/// `tilt` entry of `transition:`, or a soft default) and eases back to
/// level when the pointer leaves.
///
/// Paint only, like `transform`: layout and hit-testing see the level box.
/// At the few degrees a tilt is written in, the difference is under a
/// pixel at the box's edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tilt {
    pub angle: f32,
    pub perspective: f32,
}

impl Tilt {
    /// CSS's `perspective(1000px)`, what a tilt is seen through unless it
    /// says otherwise.
    pub const DEFAULT_PERSPECTIVE: f32 = 1000.0;
}

/// A widget that breathes: its opacity and transform swing from the
/// declared style to `to` and back, once every `period` seconds, for as
/// long as it stands (`cycle: { period: 12, to: { opacity: 0.7,
/// transform: { scale: 1.05 } } }`, CSS's `animation: breathe 12s
/// ease-in-out infinite` with the peak at its middle).
///
/// The swing is a cosine — slow at both ends, quickest between — so it
/// never visibly turns round. It starts at the declared style, so a widget
/// that mounts mid-screen does not jump. Paint only: opacity and transform
/// are the two properties nothing else is measured against.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cycle {
    pub period: f32,
    /// The opacity at the peak, or `None` to leave opacity alone.
    pub opacity: Option<f32>,
    /// The transform at the peak, or `None` to leave the transform alone.
    pub transform: Option<Transform>,
}

impl Cycle {
    /// How far toward `to` the widget stands `clock` seconds in: `0` at
    /// the declared style, `1` at the peak.
    pub fn weight(&self, clock: f32) -> f32 {
        if self.period <= 0.0 {
            return 0.0;
        }
        (1.0 - (std::f32::consts::TAU * clock / self.period).cos()) / 2.0
    }
}

#[derive(Debug, Default, Clone, PartialEq)]
pub enum BorderStyle {
    #[default]
    Solid,
    Dashed,
    Dotted,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub enum FontWeight {
    #[default]
    Normal,
    /// 500: a label that has to hold its own beside body text without
    /// reading as a heading (CSS `font-weight: 500`).
    Medium,
    SemiBold,
    Bold,
    Light,
}

#[derive(Debug, Default, Clone, Copy)]
pub enum TextDecoration {
    #[default]
    None,
    Underline,
    Strikethrough,
}
