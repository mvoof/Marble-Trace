use std::{borrow::Cow, cell::RefCell, collections::HashMap, str, sync::Arc};

use gpui::{prelude::*, *};
use gpui_kit_assets::{icon_assets, IconName};

macro_rules! icons {
    ($($name:ident => $source:ident),+ $(,)?) => {
        icon_assets!(ShellIcons, [$($source),+]);

        #[derive(Clone, Copy, PartialEq, Eq, Hash)]
        pub(crate) enum Icon {
            $($name,)+
            Brand,
            GitHub,
            Discord,
        }

        impl Icon {
            fn svg(self) -> Option<Cow<'static, [u8]>> {
                let name = match self {
                    $(Self::$name => IconName::$source,)+
                    Self::Brand => return Some(Cow::Borrowed(include_bytes!("../../../../src/assets/brand-mark.svg"))),
                    Self::GitHub => return Some(Cow::Borrowed(include_bytes!("../../../../src/assets/github-mark.svg"))),
                    Self::Discord => return Some(Cow::Borrowed(include_bytes!("../../../../src/assets/discord-mark.svg"))),
                };
                ShellIcons.load(&name.path()).ok().flatten()
            }
        }
    };
}

icons!(
    House => House,
    Widgets => LayoutGrid,
    Layouts => Layers,
    Headset => Headset,
    Activity => Activity,
    Settings => Settings,
    Messages => MessagesSquare,
    Minus => Minus,
    Square => Square,
    Copy => Copy,
    Pencil => Pencil,
    Type => Type,
    Download => Download,
    Upload => Upload,
    Trash => Trash,
    CircleAlert => CircleAlert,
    CircleCheck => CircleCheck,
    Repeat => Repeat,
    Image => Image,
    ImageOff => ImageOff,
    Close => X,
    General => SlidersHorizontal,
    Pointer => MousePointer2,
    Keyboard => Keyboard,
    MonitorSmartphone => MonitorSmartphone,
    MessageSquare => MessageSquare,
    AppWindow => AppWindow,
    Route => Route,
    Settings2 => Settings2,
    FileStack => FileStack,
    Files => Files,
    Tablet => Tablet,
    RefreshCw => RefreshCw,
    Wrench => Wrench,
    Info => Info,
    Globe => Globe,
    ChevronDown => ChevronDown,
    ChevronUp => ChevronUp,
    ChevronLeft => ChevronLeft,
    ChevronRight => ChevronRight,
    Search => Search,
    PanelLeft => PanelLeft,
    PanelTop => PanelTop,
    Shrink => Shrink,
    Maximize => Maximize,
    Check => Check,
    Plus => Plus,
    ArrowLeft => ArrowLeft,
    ArrowRight => ArrowRight,
    ArrowUp => ArrowUp,
    ArrowDown => ArrowDown,
    ArrowUpLeft => ArrowUpLeft,
    ArrowUpRight => ArrowUpRight,
    ArrowDownLeft => ArrowDownLeft,
    ArrowDownRight => ArrowDownRight,
    SquareArrowUp => SquareArrowUp,
    SquareArrowDown => SquareArrowDown,
    SquareArrowLeft => SquareArrowLeft,
    SquareArrowRight => SquareArrowRight,
    BringToFront => BringToFront,
    SendToBack => SendToBack,
    RotateCcw => RotateCcw,
    PanelRight => PanelRight,
    Monitor => Monitor,
    Overview => LayoutDashboard,
    More => Ellipsis,
    Grid => Grid3x3,
    Magnet => Magnet,
    Play => Play,
    Eye => Eye,
    EyeOff => EyeOff,
);

type Images = RefCell<HashMap<(Icon, u32, u32), Arc<RenderImage>>>;

thread_local! {
    static IMAGES: Images = RefCell::new(HashMap::new());
}

pub(crate) fn icon(symbol: Icon, extent: f32, color: u32, window: &Window) -> Div {
    let pixels = (extent * window.scale_factor()).round().max(1.) as u32;
    let image = IMAGES.with_borrow_mut(|images| {
        let key = (symbol, pixels, color);
        if let Some(image) = images.get(&key) {
            return Some(image.clone());
        }

        let bytes = symbol.svg()?;
        let svg = str::from_utf8(&bytes)
            .ok()?
            .replace("currentColor", &format!("#{color:06x}"));
        let svg = if symbol == Icon::Brand {
            svg.replace("width=\"200\" height=\"224\"", "width=\"24\" height=\"24\"")
        } else {
            svg
        };
        let image = crate::disc::raster(svg, &Default::default(), 24., pixels)?;
        images.insert(key, image.clone());
        Some(image)
    });
    div()
        .size(px(extent))
        .flex_shrink_0()
        .children(image.map(|image| img(image).size_full()))
}
