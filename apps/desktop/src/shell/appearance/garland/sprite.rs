use gpui::{
    point, px, radians, App, Bounds, Hsla, Pixels, Point, SharedString, Size, TransformationMatrix,
    Window,
};

pub(super) struct Mask {
    key: SharedString,
    svg: String,
}

impl Mask {
    pub(super) fn new(
        name: &str,
        dimensions: Size<f32>,
        pivot: Point<f32>,
        geometry: &str,
    ) -> Self {
        let Size { width, height } = dimensions;
        let Point { x, y } = -pivot;
        Self {
            key: format!("__binary_svg__marble-trace-{name}").into(),
            svg: format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="{x} {y} {width} {height}">{geometry}</svg>"#,
            ),
        }
    }

    pub(super) fn paint(&self, sprite: &Sprite, color: Hsla, window: &mut Window, cx: &App) {
        let _ = window.paint_svg(
            sprite.bounds,
            self.key.clone(),
            Some(self.svg.as_bytes()),
            sprite.transform,
            color,
            cx,
        );
    }
}

pub(super) struct Sprite {
    bounds: Bounds<Pixels>,
    transform: TransformationMatrix,
}

impl Sprite {
    pub(super) fn new(
        dimensions: Size<f32>,
        pivot: Point<f32>,
        anchor: Point<Pixels>,
        angle: f32,
        scale: Size<f32>,
        display_scale: f32,
    ) -> Self {
        Self {
            // Fixed raster dimensions let GPUI share the mask in its per-DPI
            // atlas. The transform carries each decoration's motion and size.
            bounds: Bounds::new(point(px(0.), px(0.)), dimensions.map(px)),
            transform: TransformationMatrix::unit()
                .translate(anchor.scale(display_scale))
                .rotate(radians(angle))
                .scale(scale)
                .translate((-pivot).map(px).scale(display_scale)),
        }
    }
}
