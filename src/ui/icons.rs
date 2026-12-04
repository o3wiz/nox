use gpui::{Hsla, Pixels, Styled, Svg, svg};

/// Consistent 24x24 vector icon catalog (Phosphor-inspired rounded stroke craft).
/// All SVGs render with explicit white geometry so GPUI tints their alpha mask
/// cleanly using `.text_color(...)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    NoxMark,
    Folder,
    FolderOpen,
    ClockHistory,
    StarFilled,
    FileText,
    Refresh,
    FollowTail,
    Bookmark,
    BookmarkFilled,
    Hash,
    Copy,
    CopyMatches,
    Close,
    Plus,
    Search,
    Regex,
    CaseSensitive,
    WholeWord,
    InvertMatch,
    Highlighter,
    ChevronUp,
    ChevronDown,
    ArrowRight,
    Download,
    ListFilter,
    Lines,
    AlertTriangle,
    MatchDot,
    Check,
    PanelExpand,
    PanelShrink,
    ZoomIn,
    ZoomOut,
    Settings,
    PanelLeft,
    Palette,
    Sliders,
    AppWindow,
    Keyboard,
    Trash,
    RotateCcw,
    Minus,
    Info,
    WindowMinimize,
    WindowMaximize,
    WindowRestore,
    WindowClose,
}

impl Icon {
    #[cfg(test)]
    pub const ALL: &'static [Icon] = &[
        Icon::NoxMark,
        Icon::Folder,
        Icon::FolderOpen,
        Icon::ClockHistory,
        Icon::StarFilled,
        Icon::FileText,
        Icon::Refresh,
        Icon::FollowTail,
        Icon::Bookmark,
        Icon::BookmarkFilled,
        Icon::Hash,
        Icon::Copy,
        Icon::CopyMatches,
        Icon::Close,
        Icon::Plus,
        Icon::Search,
        Icon::Regex,
        Icon::CaseSensitive,
        Icon::WholeWord,
        Icon::InvertMatch,
        Icon::Highlighter,
        Icon::ChevronUp,
        Icon::ChevronDown,
        Icon::ArrowRight,
        Icon::Download,
        Icon::ListFilter,
        Icon::Lines,
        Icon::AlertTriangle,
        Icon::MatchDot,
        Icon::Check,
        Icon::PanelExpand,
        Icon::PanelShrink,
        Icon::ZoomIn,
        Icon::ZoomOut,
        Icon::Settings,
        Icon::PanelLeft,
        Icon::Palette,
        Icon::Sliders,
        Icon::AppWindow,
        Icon::Keyboard,
        Icon::Trash,
        Icon::RotateCcw,
        Icon::Minus,
        Icon::Info,
        Icon::WindowMinimize,
        Icon::WindowMaximize,
        Icon::WindowRestore,
        Icon::WindowClose,
    ];

    pub fn svg_bytes(self) -> &'static [u8] {
        match self {
            Icon::NoxMark => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none"><path d="M20.354 15.354A9 9 0 0 1 8.646 3.646 9.003 9.003 0 0 0 12 21a9.003 9.003 0 0 0 8.354-5.646Z" fill="#ffffff"/><circle cx="17.5" cy="6.5" r="1.5" fill="#ffffff"/></svg>"##,

            Icon::Folder => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M3 7a2 2 0 0 1 2-2h4.2a2 2 0 0 1 1.6.8l1.2 1.6a2 2 0 0 0 1.6.8H19a2 2 0 0 1 2 2v7a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7Z"/></svg>"##,

            Icon::FolderOpen => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M3 7a2 2 0 0 1 2-2h4.2a2 2 0 0 1 1.6.8l1.2 1.6a2 2 0 0 0 1.6.8H19a2 2 0 0 1 2 2v1"/><path d="M3 10.5V17a2 2 0 0 0 2 2h12.6a2 2 0 0 0 1.94-1.52l1.2-4.8A1.5 1.5 0 0 0 19.28 11H6.1a1.5 1.5 0 0 0-1.45 1.13L3 18.5"/></svg>"##,

            Icon::ClockHistory => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M3 12a9 9 0 1 0 3-6.7L3 8"/><path d="M3 3v5h5"/><path d="M12 7v5l3.5 2"/></svg>"##,

            Icon::StarFilled => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><polygon points="12 2.5 14.95 8.48 21.55 9.44 16.77 14.09 17.9 20.66 12 17.56 6.1 20.66 7.23 14.09 2.45 9.44 9.05 8.48 12 2.5"/></svg>"##,

            Icon::FileText => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M14 2.5H6.5A2 2 0 0 0 4.5 4.5v15a2 2 0 0 0 2 2h11a2 2 0 0 0 2-2V8Z"/><polyline points="14 2.5 14 8 19.5 8"/><line x1="8.5" y1="13" x2="15.5" y2="13"/><line x1="8.5" y1="16.5" x2="13.5" y2="16.5"/></svg>"##,

            Icon::Refresh => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M21 12a9 9 0 0 0-15.5-6.3L3 8"/><path d="M3 3v5h5"/><path d="M3 12a9 9 0 0 0 15.5 6.3L21 16"/><path d="M21 21v-5h-5"/></svg>"##,

            Icon::FollowTail => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><line x1="12" y1="4" x2="12" y2="15.5"/><polyline points="7.5 11.5 12 16 16.5 11.5"/><line x1="5" y1="20" x2="19" y2="20"/></svg>"##,

            Icon::Bookmark => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M6.5 4.5A1.5 1.5 0 0 1 8 3h8a1.5 1.5 0 0 1 1.5 1.5v16.5L12 17l-5.5 4V4.5Z"/></svg>"##,

            Icon::BookmarkFilled => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><path d="M6.5 4.5A1.5 1.5 0 0 1 8 3h8a1.5 1.5 0 0 1 1.5 1.5v16.5L12 17l-5.5 4V4.5Z"/></svg>"##,

            Icon::Hash => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><line x1="4.5" y1="9" x2="19.5" y2="9"/><line x1="4.5" y1="15" x2="19.5" y2="15"/><line x1="10" y1="3.5" x2="8" y2="20.5"/><line x1="16" y1="3.5" x2="14" y2="20.5"/></svg>"##,

            Icon::Copy => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><rect x="9" y="9" width="11" height="11" rx="2"/><path d="M5.5 15H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h8a2 2 0 0 1 2 2v.5"/></svg>"##,

            Icon::CopyMatches => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><rect x="9" y="9" width="11" height="11" rx="2" fill="#ffffff"/><path d="M5.5 15H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h8a2 2 0 0 1 2 2v.5"/></svg>"##,

            Icon::Close => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="6.5" y1="6.5" x2="17.5" y2="17.5"/><line x1="17.5" y1="6.5" x2="6.5" y2="17.5"/></svg>"##,

            Icon::Plus => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="12" y1="5.5" x2="12" y2="18.5"/><line x1="5.5" y1="12" x2="18.5" y2="12"/></svg>"##,

            Icon::Search => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><circle cx="10.75" cy="10.75" r="6.75"/><line x1="15.8" y1="15.8" x2="20.5" y2="20.5"/></svg>"##,

            Icon::Regex => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><circle cx="6.25" cy="17.25" r="1.75" fill="#ffffff" stroke="none"/><line x1="15.5" y1="5.5" x2="15.5" y2="14.5"/><line x1="11.6" y1="7.75" x2="19.4" y2="12.25"/><line x1="19.4" y1="7.75" x2="11.6" y2="12.25"/></svg>"##,

            Icon::CaseSensitive => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M3.5 17.5 7.5 6.5l4 11"/><line x1="5" y1="14" x2="10" y2="14"/><circle cx="17.25" cy="14.25" r="3.25"/><path d="M20.5 11v6.5"/></svg>"##,

            Icon::WholeWord => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M4 16v2.5h16V16"/><path d="M5.5 13 8 6.5l2.5 6.5"/><line x1="6.4" y1="10.8" x2="9.6" y2="10.8"/><path d="M13.5 6.5V13"/><path d="M13.5 10.2a2.4 2.4 0 1 1 0 2.8"/></svg>"##,

            Icon::InvertMatch => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="8.5"/><line x1="6.2" y1="17.8" x2="17.8" y2="6.2"/></svg>"##,

            Icon::Highlighter => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M15 3.5 20.5 9 12 17.5 6.5 12 15 3.5Z"/><path d="M6.5 12 4 17.5 6.5 20 12 17.5"/><line x1="6.5" y1="20" x2="20" y2="20"/></svg>"##,

            Icon::ChevronUp => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="6.5 14.5 12 9 17.5 14.5"/></svg>"##,

            Icon::ChevronDown => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="6.5 9.5 12 15 17.5 9.5"/></svg>"##,

            Icon::ArrowRight => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.95" stroke-linecap="round" stroke-linejoin="round"><line x1="5" y1="12" x2="19" y2="12"/><polyline points="13 6 19 12 13 18"/></svg>"##,

            Icon::Download => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M12 4v11"/><polyline points="7.5 10.5 12 15 16.5 10.5"/><path d="M4.5 16.5v2a2 2 0 0 0 2 2h11a2 2 0 0 0 2-2v-2"/></svg>"##,

            Icon::ListFilter => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><line x1="4" y1="6.5" x2="20" y2="6.5"/><line x1="7" y1="12" x2="17" y2="12"/><line x1="10" y1="17.5" x2="14" y2="17.5"/></svg>"##,

            Icon::Lines => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><line x1="4.5" y1="6.5" x2="19.5" y2="6.5"/><line x1="4.5" y1="12" x2="19.5" y2="12"/><line x1="4.5" y1="17.5" x2="14.5" y2="17.5"/></svg>"##,

            Icon::AlertTriangle => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M10.3 4.1 2.7 17.5a2 2 0 0 0 1.7 3h15.2a2 2 0 0 0 1.7-3L13.7 4.1a2 2 0 0 0-3.4 0Z"/><line x1="12" y1="9.5" x2="12" y2="13.5"/><circle cx="12" cy="17" r="1" fill="#ffffff" stroke="none"/></svg>"##,

            Icon::MatchDot => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><circle cx="12" cy="12" r="4.5"/></svg>"##,

            Icon::Check => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><polyline points="5 12.5 9.8 17.2 19 7.5"/></svg>"##,

            Icon::PanelExpand => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.95" stroke-linecap="round" stroke-linejoin="round"><line x1="5" y1="6" x2="19" y2="6"/><polyline points="7.5 15.5 12 10.5 16.5 15.5"/></svg>"##,

            Icon::PanelShrink => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.95" stroke-linecap="round" stroke-linejoin="round"><polyline points="7.5 8.5 12 13.5 16.5 8.5"/><line x1="5" y1="18" x2="19" y2="18"/></svg>"##,

            Icon::ZoomIn => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><circle cx="10.75" cy="10.75" r="6.75"/><line x1="15.8" y1="15.8" x2="20.5" y2="20.5"/><line x1="10.75" y1="8" x2="10.75" y2="13.5"/><line x1="8" y1="10.75" x2="13.5" y2="10.75"/></svg>"##,

            Icon::ZoomOut => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><circle cx="10.75" cy="10.75" r="6.75"/><line x1="15.8" y1="15.8" x2="20.5" y2="20.5"/><line x1="8" y1="10.75" x2="13.5" y2="10.75"/></svg>"##,

            Icon::Settings => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1Z"/></svg>"##,

            Icon::PanelLeft => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="4" width="18" height="16" rx="2"/><line x1="9" y1="4" x2="9" y2="20"/></svg>"##,

            Icon::Palette => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3a9 9 0 1 0 0 18h1.2a2.3 2.3 0 0 0 2.3-2.3c0-.58-.22-1.12-.58-1.52a1.7 1.7 0 0 1 1.28-2.83H18a3 3 0 0 0 3-3A8.35 8.35 0 0 0 12 3Z"/><circle cx="7.5" cy="10.5" r="1" fill="#ffffff" stroke="none"/><circle cx="10.5" cy="7.5" r="1" fill="#ffffff" stroke="none"/><circle cx="14.5" cy="7.5" r="1" fill="#ffffff" stroke="none"/><circle cx="16.5" cy="10.5" r="1" fill="#ffffff" stroke="none"/></svg>"##,

            Icon::Sliders => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><line x1="4" y1="7" x2="20" y2="7"/><circle cx="9" cy="7" r="2" fill="#ffffff"/><line x1="4" y1="12" x2="20" y2="12"/><circle cx="15" cy="12" r="2" fill="#ffffff"/><line x1="4" y1="17" x2="20" y2="17"/><circle cx="10" cy="17" r="2" fill="#ffffff"/></svg>"##,

            Icon::AppWindow => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="4" width="18" height="16" rx="2"/><line x1="3" y1="9" x2="21" y2="9"/><circle cx="6.5" cy="6.5" r="0.8" fill="#ffffff" stroke="none"/><circle cx="9.5" cy="6.5" r="0.8" fill="#ffffff" stroke="none"/></svg>"##,

            Icon::Keyboard => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><rect x="2.5" y="5.5" width="19" height="13" rx="2"/><line x1="6.5" y1="9.5" x2="7.5" y2="9.5"/><line x1="10.5" y1="9.5" x2="11.5" y2="9.5"/><line x1="14.5" y1="9.5" x2="15.5" y2="9.5"/><line x1="17.5" y1="9.5" x2="17.5" y2="9.5"/><line x1="6.5" y1="13" x2="7.5" y2="13"/><line x1="10.5" y1="13" x2="13.5" y2="13"/><line x1="16.5" y1="13" x2="17.5" y2="13"/><line x1="8" y1="15.5" x2="16" y2="15.5"/></svg>"##,

            Icon::Trash => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><polyline points="4 7 20 7"/><path d="M9 7V5a1.5 1.5 0 0 1 1.5-1.5h3A1.5 1.5 0 0 1 15 5v2"/><path d="M6.5 7 7.5 19a2 2 0 0 0 2 1.8h5a2 2 0 0 0 2-1.8L17.5 7"/><line x1="10" y1="11" x2="10" y2="16.5"/><line x1="14" y1="11" x2="14" y2="16.5"/></svg>"##,

            Icon::RotateCcw => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M3 12a9 9 0 1 0 3-6.7L3 8"/><path d="M3 3v5h5"/></svg>"##,

            Icon::Minus => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="5.5" y1="12" x2="18.5" y2="12"/></svg>"##,

            Icon::Info => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="8.5"/><line x1="12" y1="11.2" x2="12" y2="16"/><circle cx="12" cy="8.2" r="1" fill="#ffffff" stroke="none"/></svg>"##,

            Icon::WindowMinimize => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.8"><line x1="4" y1="12" x2="20" y2="12"/></svg>"##,

            Icon::WindowMaximize => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.8"><rect x="4.5" y="4.5" width="15" height="15" rx="1"/></svg>"##,

            Icon::WindowRestore => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.8"><rect x="4.5" y="7.5" width="12" height="12" rx="1"/><path d="M8.5 7.5V5.5a1 1 0 0 1 1-1h9a1 1 0 0 1 1 1v9a1 1 0 0 1-1 1h-2"/></svg>"##,

            Icon::WindowClose => br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.8"><line x1="5" y1="5" x2="19" y2="19"/><line x1="19" y1="5" x2="5" y2="19"/></svg>"##,
        }
    }

    /// Builds an `Svg` element tinted directly with `color`.
    /// GPUI's `Svg::paint` reads `style.text.color` from the `Svg` itself rather than
    /// inheriting parent text color, so `color` is always applied directly here.
    pub fn element(self, size: Pixels, color: Hsla) -> Svg {
        svg()
            .data(self.svg_bytes())
            .size(size)
            .flex_shrink_0()
            .text_color(color)
    }
}
