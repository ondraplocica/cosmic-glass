//! The kit's line icons: Lucide's, version 1.94.0 (ISC licence, `icons/lucide/LICENSE`),
//! with their lines 2.25 units wide instead of 2, so that at 16 px they are 1.5 px, as
//! heavy as the text beside them. As symbolic icons, libcosmic draws them in the colour
//! of what lies around them.
//!
//! An app that asks the icon theme by name can ask [`Icon::for_name`] first.

use cosmic::widget::icon::{self, Handle};

macro_rules! icons {
    ($($icon:ident => $file:literal,)*) => {
        /// A line icon of the kit.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Icon {
            $($icon,)*
        }

        impl Icon {
            /// Every icon.
            pub const ALL: &[Icon] = &[$(Icon::$icon,)*];

            /// The icon's SVG, drawn in `currentColor`.
            pub fn svg(self) -> &'static [u8] {
                match self {
                    $(Icon::$icon => include_bytes!(concat!("../icons/lucide/", $file, ".svg")),)*
                }
            }
        }
    };
}

icons! {
    AppWindow => "app-window",
    ArrowDownWideNarrow => "arrow-down-wide-narrow",
    ArrowUpNarrowWide => "arrow-up-narrow-wide",
    Check => "check",
    ChevronDown => "chevron-down",
    ChevronLeft => "chevron-left",
    ChevronRight => "chevron-right",
    ChevronUp => "chevron-up",
    Clapperboard => "clapperboard",
    Clock => "clock",
    Cloud => "cloud",
    Copy => "copy",
    Disc => "disc",
    Download => "download",
    Eject => "eject",
    EllipsisVertical => "ellipsis-vertical",
    File => "file",
    FileText => "file-text",
    Folder => "folder",
    FolderPlus => "folder-plus",
    Globe => "globe",
    HardDrive => "hard-drive",
    House => "house",
    Image => "image",
    LayoutGrid => "layout-grid",
    LayoutTemplate => "layout-template",
    List => "list",
    Maximize => "maximize",
    Maximize2 => "maximize-2",
    MemoryStick => "memory-stick",
    Minimize2 => "minimize-2",
    Minus => "minus",
    Monitor => "monitor",
    Music => "music",
    Network => "network",
    PanelLeftClose => "panel-left-close",
    PanelLeftOpen => "panel-left-open",
    Pause => "pause",
    Pencil => "pencil",
    Play => "play",
    RefreshCw => "refresh-cw",
    Search => "search",
    Server => "server",
    Share2 => "share-2",
    Smartphone => "smartphone",
    Trash2 => "trash-2",
    Usb => "usb",
    X => "x",
}

impl Icon {
    /// The icon as a symbolic handle.
    pub fn handle(self) -> Handle {
        let mut handle = icon::from_svg_bytes(self.svg());
        handle.symbolic = true;
        handle
    }

    /// The kit's icon for a freedesktop icon name, with or without `-symbolic`.
    pub fn for_name(name: &str) -> Option<Icon> {
        let name = name.strip_suffix("-symbolic").unwrap_or(name);
        Some(match name {
            "go-next" | "pan-end" => Icon::ChevronRight,
            "go-previous" | "pan-start" => Icon::ChevronLeft,
            "go-down" | "pan-down" => Icon::ChevronDown,
            "go-up" | "pan-up" => Icon::ChevronUp,
            "window-close" | "edit-clear" => Icon::X,
            "window-minimize" => Icon::Minus,
            "window-maximize" => Icon::Maximize2,
            "window-restore" => Icon::Minimize2,
            "view-fullscreen" => Icon::Maximize,
            "system-search" | "edit-find" => Icon::Search,
            "view-more" | "open-menu" => Icon::EllipsisVertical,
            "view-list" => Icon::List,
            "view-grid" => Icon::LayoutGrid,
            "navbar-open" => Icon::PanelLeftClose,
            "navbar-closed" => Icon::PanelLeftOpen,
            "view-sort-ascending" => Icon::ArrowUpNarrowWide,
            "view-sort-descending" => Icon::ArrowDownWideNarrow,
            "view-refresh" => Icon::RefreshCw,
            "media-playback-start" => Icon::Play,
            "media-playback-pause" => Icon::Pause,
            "media-eject" => Icon::Eject,
            "edit" | "document-edit" => Icon::Pencil,
            "edit-copy" => Icon::Copy,
            "checkbox-checked" | "object-select" => Icon::Check,
            "application-x-executable" => Icon::AppWindow,
            "text-x-generic" => Icon::File,
            "document-open-recent" => Icon::Clock,
            "user-trash" | "user-trash-full" => Icon::Trash2,
            "user-home" => Icon::House,
            "user-desktop" => Icon::Monitor,
            "folder" => Icon::Folder,
            "folder-new" => Icon::FolderPlus,
            "folder-documents" => Icon::FileText,
            "folder-download" => Icon::Download,
            "folder-music" => Icon::Music,
            "folder-pictures" => Icon::Image,
            "folder-publicshare" => Icon::Share2,
            "folder-templates" => Icon::LayoutTemplate,
            "folder-videos" => Icon::Clapperboard,
            "folder-remote" | "network-server" => Icon::Server,
            "network-workgroup" => Icon::Network,
            "drive" | "drive-harddisk" | "drive-harddisk-solidstate" | "drive-multidisk" => {
                Icon::HardDrive
            }
            "drive-removable-media" | "drive-removable-media-usb" | "media-removable" => Icon::Usb,
            "media-flash" => Icon::MemoryStick,
            "drive-optical" | "media-optical" => Icon::Disc,
            "phone" | "multimedia-player" => Icon::Smartphone,
            _ => return None,
        })
    }
}
