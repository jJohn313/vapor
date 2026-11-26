use rune::{Color, El, Icon, icon};

pub fn svg(i: &'static Icon, size: f32, color: Color) -> El {
    icon(i, size).color(color)
}

pub static PLAY: Icon = Icon {
    name: "play",
    view: 16.0,
    body: r#"<path fill="currentColor" d="M4.2 2.6L13.4 8L4.2 13.4V2.6Z"/>"#,
};

pub static PAUSE: Icon = Icon {
    name: "pause",
    view: 16.0,
    body: r#"<rect x="3.5" y="2.8" width="3.2" height="10.4" rx="1" fill="currentColor"/><rect x="9.3" y="2.8" width="3.2" height="10.4" rx="1" fill="currentColor"/>"#,
};

pub static DOWNLOAD: Icon = Icon {
    name: "download",
    view: 16.0,
    body: r#"<path d="M8 2.2V10.2M4.6 7.2L8 10.6L11.4 7.2M2.8 13.2H13.2" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub static UPDATE: Icon = Icon {
    name: "update",
    view: 16.0,
    body: r#"<path d="M8 3L13.5 12.6H2.5L8 3Z" fill="currentColor"/>"#,
};

pub static DOT: Icon = Icon {
    name: "dot",
    view: 16.0,
    body: r#"<circle cx="8" cy="8" r="4.2" fill="currentColor"/>"#,
};

pub static SETTINGS: Icon = Icon {
    name: "settings",
    view: 16.0,
    body: r#"<path d="M8 1.6L13.5 4.8V11.2L8 14.4L2.5 11.2V4.8L8 1.6Z" stroke="currentColor" stroke-width="1.4"/><circle cx="8" cy="8" r="2.2" stroke="currentColor" stroke-width="1.4"/>"#,
};

pub static SEARCH: Icon = Icon {
    name: "search",
    view: 16.0,
    body: r#"<circle cx="7" cy="7" r="4.4" stroke="currentColor" stroke-width="1.5"/><path d="M10.4 10.4L13.8 13.8" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/>"#,
};

pub static FOLDER: Icon = Icon {
    name: "folder",
    view: 16.0,
    body: r#"<path d="M1.6 3.4H6.4L7.9 5H14.4V12.8H1.6V3.4Z" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round"/>"#,
};

pub static EXTERNAL: Icon = Icon {
    name: "external",
    view: 16.0,
    body: r#"<path d="M6.2 3.2H12.8V9.8M12.6 3.4L4.2 11.8" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub static REFRESH: Icon = Icon {
    name: "refresh",
    view: 16.0,
    body: r#"<path d="M13 8A5 5 0 1 1 11.5 4.4M13 2.8V5.6H10.2" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub static TRASH: Icon = Icon {
    name: "trash",
    view: 16.0,
    body: r#"<path d="M2.8 4.4H13.2M5.8 4.4V2.6H10.2V4.4M4.4 4.4V13.4H11.6V4.4" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub static CHECK: Icon = Icon {
    name: "check",
    view: 16.0,
    body: r#"<path d="M3.2 8.4L6.4 11.6L12.8 4.4" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub static CLOSE: Icon = Icon {
    name: "close",
    view: 16.0,
    body: r#"<path d="M4 4L12 12M12 4L4 12" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/>"#,
};

pub static ARROW_LEFT: Icon = Icon {
    name: "arrow-left",
    view: 16.0,
    body: r#"<path d="M13 8H3M7.2 3.8L3 8L7.2 12.2" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub static USER: Icon = Icon {
    name: "user",
    view: 16.0,
    body: r#"<circle cx="8" cy="5.2" r="2.6" stroke="currentColor" stroke-width="1.4"/><path d="M2.8 13.6C2.8 10.8 5.1 9.1 8 9.1C10.9 9.1 13.2 10.8 13.2 13.6" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"/>"#,
};

pub static TROPHY: Icon = Icon {
    name: "trophy",
    view: 16.0,
    body: r#"<path d="M4.5 2.4H11.5V6.4C11.5 8.3 9.9 9.9 8 9.9C6.1 9.9 4.5 8.3 4.5 6.4V2.4ZM8 9.9V13.4M5.4 13.4H10.6M4.5 3.8H2.5V5.8C2.5 6.9 3.4 7.8 4.5 7.8M11.5 3.8H13.5V5.8C13.5 6.9 12.6 7.8 11.5 7.8" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub static SPARKLE: Icon = Icon {
    name: "sparkle",
    view: 16.0,
    body: r#"<path d="M8 1.4L9.7 6.3L14.6 8L9.7 9.7L8 14.6L6.3 9.7L1.4 8L6.3 6.3L8 1.4Z" fill="currentColor"/>"#,
};

pub static PLUS: Icon = Icon {
    name: "plus",
    view: 16.0,
    body: r#"<path d="M8 3V13M3 8H13" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/>"#,
};

pub static STAR: Icon = Icon {
    name: "star",
    view: 16.0,
    body: r#"<path d="M8 1.8L9.9 5.6L14.1 6.2L11 9.2L11.7 13.4L8 11.4L4.3 13.4L5 9.2L1.9 6.2L6.1 5.6L8 1.8Z" fill="currentColor"/>"#,
};

pub static GLOBE: Icon = Icon {
    name: "globe",
    view: 16.0,
    body: r#"<circle cx="8" cy="8" r="5.8" stroke="currentColor" stroke-width="1.35"/><ellipse cx="8" cy="8" rx="2.4" ry="5.8" stroke="currentColor" stroke-width="1.35"/><path d="M2.4 8H13.6" stroke="currentColor" stroke-width="1.35"/>"#,
};

pub static SLASH: Icon = Icon {
    name: "slash",
    view: 16.0,
    body: r#"<path d="M6.2 13.4L9.8 2.6M10.2 13.4L13.8 2.6" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/>"#,
};

pub static BOOKMARK: Icon = Icon {
    name: "bookmark",
    view: 16.0,
    body: r#"<path d="M4.2 2.4H11.8V13.8L8 11.1L4.2 13.8V2.4Z" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round"/>"#,
};

pub static BOOKMARK_FILL: Icon = Icon {
    name: "bookmark-fill",
    view: 16.0,
    body: r#"<path d="M4.2 2.4H11.8V13.8L8 11.1L4.2 13.8V2.4Z" fill="currentColor"/>"#,
};

pub static CHEVRON_LEFT: Icon = Icon {
    name: "chevron-left",
    view: 16.0,
    body: r#"<path d="M10.2 3.4L5.6 8L10.2 12.6" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub static CHEVRON_RIGHT: Icon = Icon {
    name: "chevron-right",
    view: 16.0,
    body: r#"<path d="M5.8 3.4L10.4 8L5.8 12.6" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub static DISCOUNT_TAG: Icon = Icon {
    name: "discount-tag",
    view: 24.0,
    body: r#"<polygon points="4,2 24,2 20,22 0,22" fill="currentColor"/>"#,
};
