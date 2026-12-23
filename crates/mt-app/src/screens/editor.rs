use super::*;
use crate::profile::schema::Rect;

impl Monitor {
    pub(super) fn physical(name: &str, bounds: Geometry) -> Result<Self> {
        if !bounds.valid() || name.trim().is_empty() {
            return Err(Error::InvalidProfile);
        }
        Ok(Self {
            kind: None,
            slug: None,
            last_page_id: None,
            start_page_id: None,
            name: name.into(),
            bounds: Rect {
                x: bounds.origin.x,
                y: bounds.origin.y,
                width: bounds.width,
                height: bounds.height,
                z: None,
                extra: Fields::new(),
            },
            pages: Some(vec![Page::blank("first")]),
            widgets: Vec::new(),
            extra: Fields::new(),
        })
    }
}

pub const GRID_STEPS: [u32; 5] = [10, 15, 20, 30, 40];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditorGrid {
    pub shown: bool,
    pub snap: bool,
    pub step: u32,
}

impl EditorGrid {
    pub fn large_step(self) -> Option<u32> {
        self.snap.then_some(self.step * 5)
    }

    pub fn pitch(self) -> Option<f64> {
        self.snap.then_some(f64::from(self.step))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Position {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geometry {
    pub origin: Position,
    pub width: f64,
    pub height: f64,
}

impl From<&Rect> for Geometry {
    fn from(rect: &Rect) -> Self {
        Self {
            origin: Position {
                x: rect.x,
                y: rect.y,
            },
            width: rect.width,
            height: rect.height,
        }
    }
}

impl Geometry {
    pub fn valid(self) -> bool {
        [self.origin.x, self.origin.y, self.width, self.height]
            .iter()
            .all(|value| value.is_finite())
            && self.width > 0.
            && self.height > 0.
    }

    pub fn contains(self, point: Position) -> bool {
        point.x >= self.origin.x
            && point.x < self.origin.x + self.width
            && point.y >= self.origin.y
            && point.y < self.origin.y + self.height
    }

    pub fn union(self, other: Self) -> Self {
        let left = self.origin.x.min(other.origin.x);
        let top = self.origin.y.min(other.origin.y);
        Self {
            origin: Position { x: left, y: top },
            width: (self.origin.x + self.width).max(other.origin.x + other.width) - left,
            height: (self.origin.y + self.height).max(other.origin.y + other.height) - top,
        }
    }

    fn overlaps(self, other: Self) -> bool {
        self.origin.x < other.origin.x + other.width
            && other.origin.x < self.origin.x + self.width
            && self.origin.y < other.origin.y + other.height
            && other.origin.y < self.origin.y + self.height
    }

    pub fn move_by(self, travel: Position, pitch: Option<f64>, center_on: Option<Self>) -> Self {
        let mut origin = Position {
            x: snapped(round(self.origin.x + travel.x), pitch),
            y: snapped(round(self.origin.y + travel.y), pitch),
        };
        if let Some(area) = center_on.filter(|_| pitch.is_some()) {
            let center = self.aligned(area, Anchor::Center, Anchor::Center);
            if (origin.x - center.x).abs() < 24. {
                origin.x = center.x;
            }
            if (origin.y - center.y).abs() < 24. {
                origin.y = center.y;
            }
        }
        Self { origin, ..self }
    }

    pub fn nudge(self, direction: Position, large: bool, grid: EditorGrid) -> Self {
        let pitch = grid.pitch();
        let step = pitch.map_or(if large { 10. } else { 1. }, |pitch| {
            pitch * if large { 5. } else { 1. }
        });
        let origin = Position {
            x: if direction.x == 0. {
                self.origin.x
            } else {
                snapped(self.origin.x, pitch) + direction.x * step
            },
            y: if direction.y == 0. {
                self.origin.y
            } else {
                snapped(self.origin.y, pitch) + direction.y * step
            },
        };
        Self { origin, ..self }
    }

    pub fn aligned(self, area: Self, horizontal: Anchor, vertical: Anchor) -> Position {
        Position {
            x: area.origin.x + horizontal.offset(area.width - self.width),
            y: area.origin.y + vertical.offset(area.height - self.height),
        }
    }

    pub fn clamped(self, area: Self, rule: ResizeRule) -> Self {
        let visible_width = if matches!(rule, ResizeRule::Content) {
            self.width.min(24.)
        } else {
            self.width
        };
        let visible_height = if matches!(rule, ResizeRule::Content | ResizeRule::AutoHeight) {
            self.height.min(24.)
        } else {
            self.height
        };
        Self {
            origin: Position {
                x: self
                    .origin
                    .x
                    .clamp(0., (area.width - visible_width).max(0.)),
                y: self
                    .origin
                    .y
                    .clamp(0., (area.height - visible_height).max(0.)),
            },
            ..self
        }
    }
}

#[derive(Clone, Copy)]
pub enum Anchor {
    Start,
    Center,
    End,
}

impl Anchor {
    fn offset(self, space: f64) -> f64 {
        match self {
            Self::Start => 8.,
            Self::Center => round(space / 2.),
            Self::End => space - 8.,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    pub scale: f64,
    origin: Position,
}

impl Viewport {
    pub fn fit(world: Geometry, pane: Geometry) -> Option<Self> {
        if !world.valid() || !pane.valid() {
            return None;
        }
        let scale = (pane.width / world.width).min(pane.height / world.height);
        Some(Self {
            scale,
            origin: Position {
                x: pane.origin.x + (pane.width - world.width * scale) / 2. - world.origin.x * scale,
                y: pane.origin.y + (pane.height - world.height * scale) / 2.
                    - world.origin.y * scale,
            },
        })
    }

    pub fn project(self, world: Geometry) -> Geometry {
        Geometry {
            origin: Position {
                x: self.origin.x + world.origin.x * self.scale,
                y: self.origin.y + world.origin.y * self.scale,
            },
            width: world.width * self.scale,
            height: world.height * self.scale,
        }
    }

    pub fn world(self, screen: Position) -> Position {
        Position {
            x: (screen.x - self.origin.x) / self.scale,
            y: (screen.y - self.origin.y) / self.scale,
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Edge {
    #[default]
    Fixed,
    Start,
    End,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Handle {
    pub horizontal: Edge,
    pub vertical: Edge,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ResizeRule {
    Free,
    AutoHeight,
    Height,
    Aspect,
    Content,
}

impl ResizeRule {
    pub fn for_widget(kind: &str) -> Self {
        match kind {
            "crew-radio" | "radio" | "incident-tracker" => Self::Content,
            "coach" | "battery" | "flat-flags" | "engine-panel" | "fuel" | "timer"
            | "pit-service" | "wheel-to-wheel" | "sector-matrix" | "weather" => Self::AutoHeight,
            "g-meter" | "proximity-radar" | "race-dash" => Self::Aspect,
            "input-trace" | "invisible-dash" => Self::Height,
            _ => Self::Free,
        }
    }

    pub fn outline(self, stored: Geometry, drawn: Geometry) -> Geometry {
        if !drawn.valid() {
            return stored;
        }
        match self {
            Self::Content => Geometry {
                origin: stored.origin,
                ..drawn
            },
            Self::AutoHeight => Geometry {
                height: drawn.height,
                ..stored
            },
            _ => stored,
        }
    }

    pub fn handles(self) -> impl Iterator<Item = Handle> {
        [Edge::Start, Edge::Fixed, Edge::End]
            .into_iter()
            .flat_map(move |vertical| {
                [Edge::Start, Edge::Fixed, Edge::End]
                    .into_iter()
                    .filter_map(move |horizontal| {
                        let allowed = match self {
                            Self::Content => horizontal != Edge::Fixed && vertical != Edge::Fixed,
                            Self::AutoHeight => {
                                horizontal != Edge::Fixed && vertical == Edge::Fixed
                            }
                            Self::Height | Self::Aspect => horizontal != Edge::Fixed,
                            Self::Free => horizontal != Edge::Fixed || vertical != Edge::Fixed,
                        };
                        allowed.then_some(Handle {
                            horizontal,
                            vertical,
                        })
                    })
            })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WidgetOutline {
    Rounded,
    Circle,
    RaceDash,
    SteeringPlate,
}

#[derive(Clone, Copy, PartialEq)]
pub struct EditorWidgetGeometry {
    pub frame: Geometry,
    pub design: Geometry,
    pub rule: ResizeRule,
    pub outline: WidgetOutline,
}

impl From<&Widget> for EditorWidgetGeometry {
    fn from(widget: &Widget) -> Self {
        let frame = Geometry::from(&widget.frame);
        let design = widget.design.as_ref().map_or(frame, |size| Geometry {
            width: size.width,
            height: size.height,
            ..frame
        });
        let outline = match widget.r#type.as_str() {
            "g-meter" | "proximity-radar" => WidgetOutline::Circle,
            "race-dash" => WidgetOutline::RaceDash,
            "input-trace"
                if widget
                    .settings
                    .get("showSteering")
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(true) =>
            {
                WidgetOutline::SteeringPlate
            }
            _ => WidgetOutline::Rounded,
        };

        Self {
            frame,
            design,
            rule: ResizeRule::for_widget(&widget.r#type),
            outline,
        }
    }
}

impl EditorWidgetGeometry {
    pub fn drag(self, drawn: Geometry, handle: Option<Handle>, pitch: Option<f64>) -> WidgetDrag {
        if let Some(handle) = handle {
            WidgetDrag::Resize(Resize {
                start: self.frame,
                drawn,
                design: self.design,
                handle,
                rule: self.rule,
                pitch,
            })
        } else {
            WidgetDrag::Move {
                start: self.frame,
                drawn,
                rule: self.rule,
            }
        }
    }
}

#[derive(Clone, Copy)]
pub enum WidgetDrag {
    Move {
        start: Geometry,
        drawn: Geometry,
        rule: ResizeRule,
    },
    Resize(Resize),
}

impl WidgetDrag {
    pub fn frame(
        self,
        travel: Position,
        grid: EditorGrid,
        area: Option<Geometry>,
        keep_ratio: bool,
    ) -> Geometry {
        match self {
            Self::Move { start, drawn, rule } => {
                let next = Geometry {
                    origin: drawn.move_by(travel, grid.pitch(), area).origin,
                    ..start
                };
                area.map_or(next, |area| next.clamped(area, rule))
            }
            Self::Resize(resize) => {
                let next = resize.apply(travel, keep_ratio);
                area.filter(|_| next.origin != resize.start.origin)
                    .map_or(next, |area| next.clamped(area, resize.rule))
            }
        }
    }
}

#[derive(Clone, Copy)]
pub struct Resize {
    pub start: Geometry,
    pub drawn: Geometry,
    pub design: Geometry,
    pub handle: Handle,
    pub rule: ResizeRule,
    pub pitch: Option<f64>,
}

impl Resize {
    pub fn apply(self, travel: Position, keep_ratio: bool) -> Geometry {
        let Self {
            start,
            drawn,
            design,
            handle,
            rule,
            pitch,
        } = self;
        if !start.valid() || !design.valid() {
            return start;
        }
        let min_width = round(design.width * 0.2).max(20.);
        let min_height = round(design.height * 0.2).max(20.);
        let west = handle.horizontal == Edge::Start;
        let north = handle.vertical == Edge::Start;
        if matches!(rule, ResizeRule::Content) {
            if !drawn.valid() {
                return start;
            }
            let span = resize_span(
                start.origin.x,
                drawn.width,
                travel.x,
                min_width * drawn.width / start.width,
                handle.horizontal,
                pitch,
            );
            let width = round(start.width * span / drawn.width).max(min_width);
            let factor = width / start.width;
            return Geometry {
                origin: Position {
                    x: anchored(start.origin.x, drawn.width, drawn.width * factor, west),
                    y: anchored(start.origin.y, drawn.height, drawn.height * factor, north),
                },
                width,
                height: round(start.height * factor),
            };
        }
        let mut width = resize_span(
            start.origin.x,
            start.width,
            travel.x,
            min_width,
            handle.horizontal,
            pitch,
        );
        let mut height = resize_span(
            start.origin.y,
            start.height,
            travel.y,
            min_height,
            handle.vertical,
            pitch,
        );
        match rule {
            ResizeRule::Height => {
                height = if handle.vertical == Edge::Fixed {
                    start.height
                } else {
                    round(width * start.height / start.width).max(min_height)
                };
            }
            ResizeRule::Aspect => {
                height = round(width * design.height / design.width).max(min_height)
            }
            ResizeRule::Free | ResizeRule::AutoHeight if keep_ratio => {
                if handle.horizontal == Edge::Fixed {
                    width = round(height * start.width / start.height).max(min_width);
                } else {
                    height = round(width * start.height / start.width).max(min_height);
                }
            }
            _ => {}
        }
        Geometry {
            origin: Position {
                x: anchored(start.origin.x, start.width, width, west),
                y: anchored(start.origin.y, start.height, height, north),
            },
            width,
            height,
        }
    }
}

fn round(value: f64) -> f64 {
    // Match Math.round for negative virtual desktop coordinates.
    (value + 0.5).floor()
}

fn snapped(value: f64, pitch: Option<f64>) -> f64 {
    pitch.map_or(value, |pitch| round(value / pitch) * pitch)
}

fn anchored(origin: f64, old: f64, new: f64, at_end: bool) -> f64 {
    if at_end {
        round(origin + old - new)
    } else {
        origin
    }
}

fn resize_span(
    origin: f64,
    span: f64,
    travel: f64,
    minimum: f64,
    edge: Edge,
    pitch: Option<f64>,
) -> f64 {
    let (anchor, sign) = match edge {
        Edge::Fixed => return span,
        Edge::Start => (origin + span, -1.),
        Edge::End => (origin, 1.),
    };
    let next = span + sign * travel;
    if let Some(pitch) = pitch {
        let legal = ((sign * anchor + minimum) / pitch).ceil() * pitch - sign * anchor;
        return (sign * (snapped(anchor + sign * next, Some(pitch)) - anchor)).max(legal);
    }
    round(next).max(minimum)
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct InstanceId {
    pub screen: ScreenId,
    pub page: String,
    pub widget: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GeometryGesture(u64);

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct ScreenMove(u64);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum GestureSource {
    Layouts,
    Overlay,
}

#[derive(Clone)]
pub(super) struct ActiveGesture {
    token: GeometryGesture,
    target: InstanceId,
    source: GestureSource,
}

pub struct OverlayEditorScreen<'layout> {
    pub id: ScreenId,
    pub page: &'layout str,
    pub bounds: Geometry,
    pub widgets: Vec<&'layout Widget>,
}

pub struct PlacedWidget<'screen> {
    pub widget: &'screen Widget,
    pub ordinal: usize,
    pub copies: usize,
}

pub struct PlacedEditorScreen<'layout> {
    pub monitor: &'layout Monitor,
    pub target: ScreenId,
    pub page: &'layout str,
    pub rows: Vec<PlacedWidget<'layout>>,
}

impl Screens {
    pub fn editor_grid(&self) -> EditorGrid {
        EditorGrid {
            shown: self
                .data
                .app
                .get("editorShowGrid")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false),
            snap: self
                .data
                .app
                .get("editorSnapToGrid")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(true),
            step: self
                .data
                .app
                .get("editorGridSize")
                .and_then(serde_json::Value::as_u64)
                .and_then(|step| u32::try_from(step).ok())
                .filter(|step| GRID_STEPS.contains(step))
                .unwrap_or(20),
        }
    }

    pub fn set_editor_grid(&mut self, grid: EditorGrid) -> Result<()> {
        if !GRID_STEPS.contains(&grid.step) {
            return Err(Error::InvalidProfile);
        }
        self.data
            .app
            .insert("editorShowGrid".into(), grid.shown.into());
        self.data
            .app
            .insert("editorSnapToGrid".into(), grid.snap.into());
        self.data
            .app
            .insert("editorGridSize".into(), grid.step.into());
        self.grid_changed = true;
        Ok(())
    }

    pub fn editor_page(&self, screen: &ScreenId) -> Option<&str> {
        self.screen(screen).map(Monitor::permanent)
    }

    pub fn add_physical_screen(&mut self, id: &ScreenId, bounds: Geometry) -> Result<()> {
        let monitor = Monitor::physical(&id.name, bounds)?;
        let layout = self
            .data
            .layouts
            .iter_mut()
            .find(|layout| layout.id == id.layout)
            .ok_or(Error::Missing)?;
        if layout
            .monitors
            .iter()
            .any(|monitor| monitor.name == id.name)
        {
            return Err(Error::Duplicate);
        }
        layout.monitors.push(monitor);
        Ok(())
    }

    pub fn align_physical_screens(&mut self, attached: &[(String, Geometry)]) {
        for layout in &mut self.data.layouts {
            for screen in layout.monitors.iter_mut().filter(|screen| !screen.remote()) {
                let Some((_, bounds)) = attached
                    .iter()
                    .find(|(name, bounds)| *name == screen.name && bounds.valid())
                else {
                    continue;
                };
                let previous = Geometry::from(&screen.bounds);
                if previous == *bounds {
                    continue;
                }
                screen.bounds.x = bounds.origin.x;
                screen.bounds.y = bounds.origin.y;
                screen.bounds.width = bounds.width;
                screen.bounds.height = bounds.height;
                for widget in &mut screen.widgets {
                    let mut frame = Geometry::from(&widget.frame);
                    if previous.valid() {
                        frame.origin.x = round(frame.origin.x * bounds.width / previous.width);
                        frame.origin.y = round(frame.origin.y * bounds.height / previous.height);
                    }
                    let next = frame.clamped(*bounds, ResizeRule::for_widget(&widget.r#type));
                    widget.frame.x = next.origin.x;
                    widget.frame.y = next.origin.y;
                }
            }
        }
    }

    pub fn overlay_editor_screen(
        &self,
        name: &str,
        now: Instant,
    ) -> Option<OverlayEditorScreen<'_>> {
        let id = ScreenId::new(&self.active()?.id, name);
        let monitor = self.screen(&id).filter(|monitor| !monitor.remote())?;
        let page = self.visible(&id, now)?;
        let widgets = self.projection(&id, now)?;
        Some(OverlayEditorScreen {
            id,
            page,
            bounds: Geometry::from(&monitor.bounds),
            widgets,
        })
    }

    pub fn placed_editor_screens(
        &self,
        layout: &str,
        focused: Option<&str>,
        kept: &HashSet<InstanceId>,
    ) -> Vec<PlacedEditorScreen<'_>> {
        self.layout(layout)
            .into_iter()
            .flat_map(|layout| layout.monitors.iter())
            .filter(|monitor| focused.is_none_or(|name| monitor.name == name))
            .map(|monitor| {
                let target = ScreenId::new(layout, &monitor.name);
                let page = monitor.permanent();
                let mut groups = std::collections::BTreeMap::<&str, Vec<&Widget>>::new();
                for widget in monitor
                    .widgets
                    .iter()
                    .filter(|widget| widget.page_id.as_deref() == Some(page))
                {
                    groups.entry(&widget.r#type).or_default().push(widget);
                }
                let rows = groups
                    .into_values()
                    .filter(|widgets| {
                        widgets.iter().any(|widget| {
                            widget.enabled
                                || kept.contains(&InstanceId {
                                    screen: target.clone(),
                                    page: page.to_owned(),
                                    widget: widget.id.clone(),
                                })
                        })
                    })
                    .flat_map(|widgets| {
                        let copies = widgets.len();
                        widgets
                            .into_iter()
                            .enumerate()
                            .map(move |(index, widget)| PlacedWidget {
                                widget,
                                ordinal: index + 1,
                                copies,
                            })
                    })
                    .collect();

                PlacedEditorScreen {
                    monitor,
                    target,
                    page,
                    rows,
                }
            })
            .collect()
    }

    pub fn add_overlay_widget(
        &mut self,
        id: &ScreenId,
        page: &str,
        kind: &str,
        now: Instant,
    ) -> Result<String> {
        if self.active().is_none_or(|layout| layout.id != id.layout)
            || self.screen(id).is_none_or(Monitor::remote)
            || self.visible(id, now) != Some(page)
        {
            return Err(Error::Inactive);
        }

        self.add_widget(id, page, kind)
    }

    pub fn edit_overlay_widget(
        &mut self,
        target: &InstanceId,
        edit: WidgetEdit,
        now: Instant,
    ) -> Result<()> {
        self.overlay_instance(target, now).ok_or(Error::Inactive)?;
        self.edit_widget(
            &PanelTarget::Instance {
                layout: target.screen.layout.clone(),
                widget: target.widget.clone(),
            },
            edit,
        )
    }

    pub fn align_overlay_widget(
        &mut self,
        target: &InstanceId,
        drawn: Geometry,
        horizontal: Anchor,
        vertical: Anchor,
        now: Instant,
    ) -> Result<()> {
        let widget = self.overlay_instance(target, now).ok_or(Error::Inactive)?;
        let screen = self.screen(&target.screen).ok_or(Error::Missing)?;
        let area = Geometry {
            origin: Position::default(),
            ..Geometry::from(&screen.bounds)
        };
        let frame = Geometry {
            origin: drawn.aligned(area, horizontal, vertical),
            ..Geometry::from(&widget.frame)
        };
        self.place_overlay_instance(target, frame, now)
    }

    pub fn editor_widgets(&self, id: &ScreenId) -> Vec<&Widget> {
        let Some(screen) = self.screen(id) else {
            return Vec::new();
        };
        let page = screen.permanent();
        let mut widgets: Vec<_> = screen
            .widgets
            .iter()
            .filter(|widget| widget.enabled && widget.page_id.as_deref() == Some(page))
            .collect();
        widgets.sort_by(|left, right| {
            left.frame
                .z
                .unwrap_or_default()
                .total_cmp(&right.frame.z.unwrap_or_default())
        });
        widgets
    }

    pub fn editor_instance(&self, target: &InstanceId) -> Option<&Widget> {
        (self.editor_page(&target.screen) == Some(&target.page))
            .then(|| self.enabled_instance(target))
            .flatten()
    }

    pub fn overlay_instance(&self, target: &InstanceId, now: Instant) -> Option<&Widget> {
        (self.active()?.id == target.screen.layout
            && self.visible(&target.screen, now) == Some(&target.page))
        .then(|| self.enabled_instance(target))
        .flatten()
    }

    fn enabled_instance(&self, target: &InstanceId) -> Option<&Widget> {
        let widget = self.instance(&target.screen, &target.widget).ok()?;
        (widget.page_id.as_deref() == Some(&target.page) && widget.enabled).then_some(widget)
    }

    pub fn begin_geometry(
        &mut self,
        source: GestureSource,
        target: InstanceId,
    ) -> Result<GeometryGesture> {
        self.begin_geometry_at(source, target, Instant::now())
    }

    pub fn begin_geometry_at(
        &mut self,
        source: GestureSource,
        target: InstanceId,
        now: Instant,
    ) -> Result<GeometryGesture> {
        let current = match source {
            GestureSource::Layouts => self.editor(),
            GestureSource::Overlay => self.active().map(|layout| layout.id.as_str()),
        };
        if current != Some(&target.screen.layout) {
            return Err(Error::Inactive);
        }
        match source {
            GestureSource::Layouts => self.editor_instance(&target),
            GestureSource::Overlay => self.overlay_instance(&target, now),
        }
        .ok_or(Error::Missing)?;
        if self.has_geometry_gesture(&target.screen, &target.widget) {
            return Err(Error::Inactive);
        }
        self.gesture_sequence = self.gesture_sequence.wrapping_add(1);
        let token = GeometryGesture(self.gesture_sequence);
        self.gestures.push(ActiveGesture {
            token,
            target,
            source,
        });
        Ok(token)
    }

    pub fn update_geometry(&mut self, token: GeometryGesture, frame: Geometry) -> Result<()> {
        self.update_geometry_at(token, frame, Instant::now())
    }

    pub fn drag_geometry(
        &mut self,
        token: GeometryGesture,
        drag: WidgetDrag,
        travel: Position,
        keep_ratio: bool,
        now: Instant,
    ) -> Result<()> {
        let gesture = self
            .gestures
            .iter()
            .find(|gesture| gesture.token == token)
            .ok_or(Error::Missing)?;
        let area = self.screen(&gesture.target.screen).map(|monitor| Geometry {
            origin: Position::default(),
            ..Geometry::from(&monitor.bounds)
        });
        let next = drag.frame(travel, self.editor_grid(), area, keep_ratio);
        self.update_geometry_at(token, next, now)
    }

    pub fn update_geometry_at(
        &mut self,
        token: GeometryGesture,
        frame: Geometry,
        now: Instant,
    ) -> Result<()> {
        let gesture = self
            .gestures
            .iter()
            .find(|gesture| gesture.token == token)
            .ok_or(Error::Missing)?;
        let target = gesture.target.clone();
        if gesture.source == GestureSource::Overlay && self.overlay_instance(&target, now).is_none()
        {
            self.end_geometry(token);
            return Err(Error::Inactive);
        }
        self.write_geometry(&target, frame)
    }

    pub fn place_overlay_instance(
        &mut self,
        target: &InstanceId,
        frame: Geometry,
        now: Instant,
    ) -> Result<()> {
        self.overlay_instance(target, now).ok_or(Error::Inactive)?;
        if self.has_geometry_gesture(&target.screen, &target.widget) {
            return Err(Error::Inactive);
        }
        self.write_geometry(target, frame)
    }

    pub fn end_geometry(&mut self, token: GeometryGesture) {
        self.gestures.retain(|gesture| gesture.token != token);
    }

    pub(super) fn cancel_geometry_where(&mut self, predicate: impl Fn(&InstanceId) -> bool) {
        self.gestures.retain(|gesture| !predicate(&gesture.target));
    }

    pub(super) fn cancel_geometry_source(&mut self, source: GestureSource) {
        self.gestures.retain(|gesture| gesture.source != source);
    }

    pub(super) fn prune_geometry(&mut self) {
        let mut gestures = std::mem::take(&mut self.gestures);
        gestures.retain(|gesture| match gesture.source {
            GestureSource::Layouts => self.editor_instance(&gesture.target).is_some(),
            GestureSource::Overlay => self
                .overlay_instance(&gesture.target, Instant::now())
                .is_some(),
        });
        self.gestures = gestures;
    }

    pub(super) fn has_geometry_gesture(&self, screen: &ScreenId, widget: &str) -> bool {
        self.gestures
            .iter()
            .any(|gesture| gesture.target.screen == *screen && gesture.target.widget == widget)
    }

    pub fn place_instance(&mut self, target: &InstanceId, frame: Geometry) -> Result<()> {
        if self.has_geometry_gesture(&target.screen, &target.widget) {
            return Err(Error::Inactive);
        }
        self.editor_instance(target).ok_or(Error::Missing)?;
        self.write_geometry(target, frame)
    }

    pub fn restack(&mut self, target: &InstanceId, front: bool) -> Result<()> {
        let current = self.editor_instance(target).ok_or(Error::Missing)?;
        let extreme = self
            .editor_widgets(&target.screen)
            .into_iter()
            .filter(|widget| widget.id != current.id)
            .map(|widget| widget.frame.z.unwrap_or_default())
            .reduce(if front { f64::max } else { f64::min })
            .unwrap_or_default();
        let layer = if front { extreme + 1. } else { extreme - 1. };
        self.edit_widget(
            &PanelTarget::Instance {
                layout: target.screen.layout.clone(),
                widget: target.widget.clone(),
            },
            WidgetEdit::Layer(layer),
        )
    }

    fn write_geometry(&mut self, target: &InstanceId, frame: Geometry) -> Result<()> {
        if !frame.valid() {
            return Err(Error::InvalidProfile);
        }
        self.enabled_instance(target).ok_or(Error::Missing)?;
        let stored = &mut self.instance_mut(&target.screen, &target.widget)?.frame;
        stored.x = frame.origin.x;
        stored.y = frame.origin.y;
        stored.width = frame.width;
        stored.height = frame.height;
        Ok(())
    }

    pub fn begin_screen_move(&mut self, id: ScreenId) -> Result<ScreenMove> {
        if self.editor() != Some(&id.layout)
            || !self.screen(&id).is_some_and(Monitor::remote)
            || self.screen_moves.values().any(|target| target == &id)
        {
            return Err(Error::Inactive);
        }
        self.gesture_sequence = self.gesture_sequence.wrapping_add(1);
        let token = ScreenMove(self.gesture_sequence);
        self.screen_moves.insert(token, id);
        Ok(token)
    }

    pub fn finish_screen_move(
        &mut self,
        token: ScreenMove,
        proposed: Option<Geometry>,
    ) -> Result<()> {
        let target = self.screen_moves.remove(&token).ok_or(Error::Missing)?;
        if let Some(proposed) = proposed {
            self.move_remote_screen(&target, proposed)?;
        }
        Ok(())
    }

    pub fn move_remote_screen(&mut self, id: &ScreenId, proposed: Geometry) -> Result<()> {
        let layout = self.layout(&id.layout).ok_or(Error::Missing)?;
        let screen = self
            .screen(id)
            .filter(|screen| screen.remote())
            .ok_or(Error::Missing)?;
        let mut bounds = Geometry {
            origin: proposed.origin,
            ..Geometry::from(&screen.bounds)
        };
        if !bounds.valid() {
            return Err(Error::InvalidProfile);
        }
        let others: Vec<_> = layout
            .monitors
            .iter()
            .filter(|screen| screen.name != id.name)
            .map(|screen| Geometry::from(&screen.bounds))
            .filter(|bounds| bounds.valid())
            .collect();
        if others.iter().any(|other| bounds.overlaps(*other)) {
            let mut candidates = Vec::new();
            for other in &others {
                candidates.extend([
                    Position {
                        x: other.origin.x - bounds.width,
                        y: bounds.origin.y,
                    },
                    Position {
                        x: other.origin.x + other.width,
                        y: bounds.origin.y,
                    },
                    Position {
                        x: bounds.origin.x,
                        y: other.origin.y - bounds.height,
                    },
                    Position {
                        x: bounds.origin.x,
                        y: other.origin.y + other.height,
                    },
                ]);
            }
            bounds.origin = candidates
                .into_iter()
                .filter(|origin| {
                    others.iter().all(|other| {
                        !(Geometry {
                            origin: *origin,
                            ..bounds
                        })
                        .overlaps(*other)
                    })
                })
                .min_by(|left, right| {
                    let distance = |point: &Position| {
                        (point.x - proposed.origin.x).hypot(point.y - proposed.origin.y)
                    };
                    distance(left).total_cmp(&distance(right))
                })
                .ok_or(Error::InvalidProfile)?;
        }
        let screen = self.screen_mut(id)?;
        screen.bounds.x = bounds.origin.x;
        screen.bounds.y = bounds.origin.y;
        Ok(())
    }
}
