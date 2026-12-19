use gpui::RenderImage;
use resvg::{tiny_skia, usvg};
use std::sync::Arc;
pub fn fonts() -> usvg::Options<'static> {
    let mut options = usvg::Options::default();
    for font in [
        include_bytes!("../assets/inter600.ttf").as_slice(),
        include_bytes!("../assets/inter700.ttf").as_slice(),
    ] {
        options.fontdb_mut().load_font_data(font.to_vec());
    }
    options
}
pub fn raster(
    svg: String,
    options: &usvg::Options<'_>,
    size: f32,
    pixels: u32,
) -> Option<Arc<RenderImage>> {
    raster_panel(svg, options, size, pixels, pixels)
}

pub fn raster_panel(
    svg: String,
    options: &usvg::Options<'_>,
    size: f32,
    pixels: u32,
    height: u32,
) -> Option<Arc<RenderImage>> {
    let tree = usvg::Tree::from_str(&svg, options)
        .map_err(|error| eprintln!("{error}"))
        .ok()?;
    let mut surface = tiny_skia::Pixmap::new(pixels, height)?;
    let scale = pixels as f32 / size;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut surface.as_mut(),
    );
    let buffer = image::RgbaImage::from_fn(pixels, height, |column, row| {
        let color = surface.pixels()[(row * pixels + column) as usize].demultiply();
        image::Rgba([color.blue(), color.green(), color.red(), color.alpha()])
    });
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])))
}

// Replacing the Arc alone leaves its tile in the DirectX sprite atlas.
// Keep the previous image until render has access to its owning window.
#[derive(Default)]
pub struct Layer {
    pub image: Option<Arc<RenderImage>>,
    pixels: Option<u32>,
}

impl Layer {
    pub fn invalidate(&mut self) {
        self.pixels = None;
    }

    pub fn prepare(&mut self, window: &mut gpui::Window, pixels: u32) -> bool {
        if self.pixels != Some(pixels) {
            if let Some(previous) = self.image.take() {
                if let Err(error) = window.drop_image(previous) {
                    eprintln!("Could not release HUD image: {error}");
                }
            }
            self.pixels = Some(pixels);
        }
        self.image.is_none()
    }
}
