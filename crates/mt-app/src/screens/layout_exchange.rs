use super::*;
use crate::profile::schema::Rect;
use serde::Serialize;

const KIND: &str = "marble-trace-layout";
pub const MAX_LAYOUT_BYTES: usize = 8 * 1024 * 1024;
const MAX_SCREENS: usize = 64;
const MAX_PAGES: usize = 128;
const MAX_WIDGETS: usize = 4096;
const MAX_TEXT: usize = 1024;
const MAX_COORDINATE: f64 = 1_000_000.;

mod fields;

#[derive(Debug)]
pub enum LayoutFileError {
    Missing,
    TooLarge,
    Duplicate,
    Invalid(&'static str),
    InvalidSetting { kind: String, key: String },
    Json(serde_json::Error),
}

impl std::fmt::Display for LayoutFileError {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing => out.write_str("Layout was removed"),
            Self::TooLarge => out.write_str("Layout file exceeds the size limit"),
            Self::Duplicate => out.write_str("Duplicate or empty identifier"),
            Self::Invalid(reason) => out.write_str(reason),
            Self::InvalidSetting { kind, key } => write!(out, "Invalid {kind} setting: {key}"),
            Self::Json(error) => error.fmt(out),
        }
    }
}

impl std::error::Error for LayoutFileError {}

#[derive(Deserialize, Serialize)]
struct Document {
    kind: String,
    layout: Layout,
}

impl Screens {
    pub fn export_layout(&self, id: &str) -> std::result::Result<Vec<u8>, LayoutFileError> {
        encode_layout_file(self.layout(id).ok_or(LayoutFileError::Missing)?.clone())
    }

    pub fn import_layout(
        &mut self,
        bytes: &[u8],
        id: &str,
        created_at: u64,
    ) -> std::result::Result<(), LayoutFileError> {
        self.add_imported(IncomingLayout::decode(bytes)?, id, created_at)
            .map_err(|_| LayoutFileError::Duplicate)
    }

    pub fn add_imported(
        &mut self,
        incoming: IncomingLayout,
        id: &str,
        created_at: u64,
    ) -> Result<()> {
        if !identifier(id) || self.layout(id).is_some() {
            return Err(Error::Duplicate);
        }
        let mut layout = incoming.0;
        layout.id = id.into();
        layout.created_at = created_at.into();
        self.data.layouts.push(layout);
        Ok(())
    }
}

pub fn encode_layout_file(mut layout: Layout) -> std::result::Result<Vec<u8>, LayoutFileError> {
    strip_private_fields(&mut layout);
    validate(&layout)?;
    let document = Document {
        kind: KIND.into(),
        layout,
    };
    let bytes = serde_json::to_vec_pretty(&document).map_err(LayoutFileError::Json)?;
    if bytes.len() > MAX_LAYOUT_BYTES {
        return Err(LayoutFileError::TooLarge);
    }
    Ok(bytes)
}

pub struct IncomingLayout(Layout);

impl IncomingLayout {
    pub fn name(&self) -> &str {
        &self.0.name
    }

    pub fn decode(bytes: &[u8]) -> std::result::Result<Self, LayoutFileError> {
        if bytes.len() > MAX_LAYOUT_BYTES {
            return Err(LayoutFileError::TooLarge);
        }
        let bytes = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes);
        let Document { kind, mut layout } =
            serde_json::from_slice(bytes).map_err(LayoutFileError::Json)?;
        if kind != KIND {
            return Err(LayoutFileError::Invalid("Unsupported layout file format"));
        }
        validate(&layout)?;
        strip_private_fields(&mut layout);
        for screen in &mut layout.monitors {
            for widget in &mut screen.widgets {
                fields::strip_local_assets(widget);
            }
            screen.normalize();
        }
        Ok(Self(layout))
    }
}
fn strip_private_fields(layout: &mut Layout) {
    layout.extra.clear();
    for screen in &mut layout.monitors {
        screen.extra.retain(|key, _| {
            matches!(
                key.as_str(),
                "showPageButtons" | "swipePages" | "fittedToDevice" | "background"
            )
        });
        screen.bounds.extra.clear();
        for page in screen.pages.iter_mut().flatten() {
            page.extra.clear();
        }
        for widget in &mut screen.widgets {
            widget.extra.clear();
            widget.frame.extra.clear();
            if let Some(design) = &mut widget.design {
                design.extra.clear();
            }
        }
    }
}

fn identifier(value: &str) -> bool {
    !value.trim().is_empty() && value.len() <= MAX_TEXT && !value.chars().any(char::is_control)
}

fn valid_slug(slug: &str) -> bool {
    identifier(slug)
        && !slug.starts_with('-')
        && !slug.ends_with('-')
        && !matches!(slug, "assets" | "fonts" | "public" | "src" | "node_modules")
        && slug
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

fn extent(value: f64) -> bool {
    value.is_finite() && value > 0. && value <= MAX_COORDINATE
}

fn valid_rect(rect: &Rect) -> bool {
    extent(rect.width)
        && extent(rect.height)
        && rect.x.abs() <= MAX_COORDINATE
        && rect.y.abs() <= MAX_COORDINATE
        && rect.z.is_none_or(|value| value.abs() <= MAX_COORDINATE)
}

fn validate(layout: &Layout) -> std::result::Result<(), LayoutFileError> {
    use LayoutFileError as FileError;
    if !identifier(&layout.id) || !identifier(&layout.name) || layout.created_at.as_u64().is_none()
    {
        return Err(FileError::Invalid("Invalid layout identity"));
    }
    if layout.monitors.len() > MAX_SCREENS
        || layout
            .monitors
            .iter()
            .map(|screen| screen.widgets.len())
            .sum::<usize>()
            > MAX_WIDGETS
    {
        return Err(FileError::TooLarge);
    }

    let mut names = HashSet::new();
    let mut slugs = HashSet::new();
    let mut widgets = HashSet::new();
    for screen in &layout.monitors {
        if !identifier(&screen.name) || !names.insert(&screen.name) {
            return Err(FileError::Duplicate);
        }
        if !valid_rect(&screen.bounds)
            || !matches!(screen.kind.as_deref(), None | Some("display" | "remote"))
        {
            return Err(FileError::Invalid("Invalid screen geometry or type"));
        }
        if screen.remote() {
            let Some(slug) = screen.slug.as_deref().filter(|name| valid_slug(name)) else {
                return Err(FileError::Invalid("Missing remote screen address"));
            };
            if !slugs.insert(slug) {
                return Err(FileError::Duplicate);
            }
        }
        for key in ["showPageButtons", "swipePages", "fittedToDevice"] {
            if screen
                .extra
                .get(key)
                .is_some_and(|value| !value.is_boolean())
            {
                return Err(FileError::Invalid("Invalid screen options"));
            }
        }
        if screen
            .extra
            .get("background")
            .is_some_and(|value| value.as_str().is_none_or(|value| value.len() > MAX_TEXT))
        {
            return Err(FileError::Invalid("Invalid remote background"));
        }

        let pages = screen.ordered();
        if pages.len() > MAX_PAGES {
            return Err(FileError::TooLarge);
        }
        let mut page_ids = HashSet::new();
        for page in pages {
            if !identifier(&page.id)
                || page.name.len() > MAX_TEXT
                || !page_ids.insert(page.id.as_str())
            {
                return Err(FileError::Duplicate);
            }
        }
        if page_ids.is_empty() {
            page_ids.insert("first");
        }
        for page in [
            screen.last_page_id.as_deref(),
            screen.start_page_id.as_deref(),
        ]
        .into_iter()
        .flatten()
        {
            if !page_ids.contains(page) {
                return Err(FileError::Invalid("Invalid selected page"));
            }
        }
        for widget in &screen.widgets {
            if !identifier(&widget.id) || !widgets.insert(&widget.id) {
                return Err(FileError::Duplicate);
            }
            fields::validate(widget)?;
            if !valid_rect(&widget.frame)
                || widget
                    .design
                    .as_ref()
                    .is_some_and(|size| !extent(size.width) || !extent(size.height))
            {
                return Err(FileError::Invalid("Invalid widget geometry"));
            }
            if widget
                .page_id
                .as_deref()
                .is_some_and(|page| !page_ids.contains(page))
            {
                return Err(FileError::Invalid("Widget refers to a missing page"));
            }
        }
    }
    Ok(())
}
