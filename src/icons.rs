use rune::Icon;

pub static TYPE: Icon = Icon {
    name: "pace-type",
    view: 24.0,
    body: r#"<path d="M4 7V4h16v3M9 20h6M12 4v16" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub static CLOCK: Icon = Icon {
    name: "pace-clock",
    view: 24.0,
    body: r#"<circle cx="12" cy="12" r="10" stroke="currentColor" stroke-width="2"/><path d="M12 6v6l4 2" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub static INFINITY: Icon = Icon {
    name: "pace-infinity",
    view: 24.0,
    body: r#"<path d="M12 12c-2-2.67-4-4-6-4a4 4 0 1 0 0 8c2 0 4-1.33 6-4Zm0 0c2 2.67 4 4 6 4a4 4 0 0 0 0-8c-2 0-4 1.33-6 4Z" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub static PUNCTUATION: Icon = Icon {
    name: "pace-punctuation",
    view: 24.0,
    body: r#"<circle cx="12" cy="12" r="4" stroke="currentColor" stroke-width="2"/><path d="M16 8v5a3 3 0 0 0 6 0v-1a10 10 0 1 0-4 8" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub static NUMBERS: Icon = Icon {
    name: "pace-numbers",
    view: 24.0,
    body: r#"<path d="M4 9h16M4 15h16M10 3 8 21M16 3l-2 18" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub static GLOBE: Icon = Icon {
    name: "pace-globe",
    view: 24.0,
    body: r#"<circle cx="12" cy="12" r="10" stroke="currentColor" stroke-width="2"/><path d="M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20M2 12h20" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub static SEARCH: Icon = Icon {
    name: "pace-search",
    view: 24.0,
    body: r#"<circle cx="11" cy="11" r="8" stroke="currentColor" stroke-width="2"/><path d="m21 21-4.3-4.3" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub static ROTATE_CW: Icon = Icon {
    name: "pace-rotate-cw",
    view: 24.0,
    body: r#"<path d="M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M21 3v5h-5" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub static CHART: Icon = Icon {
    name: "pace-chart",
    view: 24.0,
    body: r#"<path d="M6 20v-6M12 20V4M18 20v-10" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub static SETTINGS: Icon = Icon {
    name: "pace-settings",
    view: 24.0,
    body: r#"<circle cx="12" cy="12" r="3" stroke="currentColor" stroke-width="2"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9c.26.6.85 1 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1Z" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub static ARROW_LEFT: Icon = Icon {
    name: "pace-arrow-left",
    view: 24.0,
    body: r#"<path d="M19 12H5m6 6-6-6 6-6" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub static CHEVRON_DOWN: Icon = Icon {
    name: "pace-chevron-down",
    view: 24.0,
    body: r#"<path d="m6 9 6 6 6-6" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub static CHEVRON_RIGHT: Icon = Icon {
    name: "pace-chevron-right",
    view: 24.0,
    body: r#"<path d="m9 18 6-6-6-6" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub static CHECK: Icon = Icon {
    name: "pace-check",
    view: 24.0,
    body: r#"<path d="m5 12.5 4.5 4.5L19 7.5" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub static SLIDERS: Icon = Icon {
    name: "pace-sliders",
    view: 24.0,
    body: r#"<path d="M21 4h-7M10 4H3M21 12h-9M8 12H3M21 20h-5M12 20H3M14 2v4M8 10v4M16 18v4" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub static PALETTE: Icon = Icon {
    name: "pace-palette",
    view: 24.0,
    body: r#"<path d="M12 3a9 9 0 1 0 0 18c1.1 0 2-.9 2-2v-.5c0-.5.2-1 .6-1.3.4-.4.9-.5 1.4-.5h1.5a4.5 4.5 0 0 0 4.5-4.5C22 7 17.5 3 12 3Z" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"/><circle cx="8.5" cy="10.5" r="1.25" fill="currentColor"/><circle cx="13" cy="8.5" r="1.25" fill="currentColor"/><circle cx="7.5" cy="15" r="1.25" fill="currentColor"/>"#,
};

pub static KEYBOARD: Icon = Icon {
    name: "pace-keyboard",
    view: 24.0,
    body: r#"<rect x="2" y="6" width="20" height="12" rx="2" stroke="currentColor" stroke-width="1.9" stroke-linejoin="round"/><circle cx="6.5" cy="10.5" r="1" fill="currentColor"/><circle cx="10" cy="10.5" r="1" fill="currentColor"/><circle cx="14" cy="10.5" r="1" fill="currentColor"/><circle cx="17.5" cy="10.5" r="1" fill="currentColor"/><path d="M7.5 14.5h9" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"/>"#,
};

pub static VOLUME: Icon = Icon {
    name: "pace-volume",
    view: 24.0,
    body: r#"<path d="M11 5 6 9H3v6h3l5 4V5Z" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"/><path d="M15.5 8.5a5 5 0 0 1 0 7M18.5 5.5a9 9 0 0 1 0 13" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub static COMMAND: Icon = Icon {
    name: "pace-command",
    view: 24.0,
    body: r#"<path d="M18 3a3 3 0 0 0-3 3v12a3 3 0 0 0 3 3 3 3 0 0 0 3-3 3 3 0 0 0-3-3H6a3 3 0 0 0-3 3 3 3 0 0 0 3 3 3 3 0 0 0 3-3V6a3 3 0 0 0-3-3 3 3 0 0 0-3 3 3 3 0 0 0 3 3h12a3 3 0 0 0 3-3 3 3 0 0 0-3-3Z" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub static INFO: Icon = Icon {
    name: "pace-info",
    view: 24.0,
    body: r#"<circle cx="12" cy="12" r="10" stroke="currentColor" stroke-width="1.9"/><path d="M12 16v-4" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"/><circle cx="12" cy="8.2" r="1.1" fill="currentColor"/>"#,
};

pub static CROWN: Icon = Icon {
    name: "pace-crown",
    view: 24.0,
    body: r#"<path d="M3.5 18.5 2 7.5l5.5 4L12 5l4.5 6.5L22 7.5l-1.5 11a1 1 0 0 1-1 .85h-15a1 1 0 0 1-1-.85Z" fill="currentColor"/>"#,
};

pub static ALERT_TRIANGLE: Icon = Icon {
    name: "pace-alert-triangle",
    view: 24.0,
    body: r#"<path d="M10.29 3.86 1.82 18a2 2 0 0 0 1.71 3h16.94a2 2 0 0 0 1.71-3L13.71 3.86a2 2 0 0 0-3.42 0Z" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M12 9v4" stroke="currentColor" stroke-width="2" stroke-linecap="round"/><circle cx="12" cy="17.2" r="1.1" fill="currentColor"/>"#,
};

pub static GIT_BRANCH: Icon = Icon {
    name: "pace-git-branch",
    view: 24.0,
    body: r#"<path d="M6 3v12" stroke="currentColor" stroke-width="2" stroke-linecap="round"/><circle cx="18" cy="6" r="3" stroke="currentColor" stroke-width="2"/><circle cx="6" cy="18" r="3" stroke="currentColor" stroke-width="2"/><path d="M18 9a9 9 0 0 1-9 9" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>"#,
};

pub static STAR: Icon = Icon {
    name: "pace-star",
    view: 24.0,
    body: r#"<path d="m12 3 2.7 5.5 6.1.9-4.4 4.3 1 6.1L12 16.9l-5.4 2.9 1-6.1-4.4-4.3 6.1-.9L12 3Z" stroke="currentColor" stroke-width="2" stroke-linejoin="round"/>"#,
};

pub static TARGET: Icon = Icon {
    name: "pace-target",
    view: 24.0,
    body: r#"<circle cx="12" cy="12" r="9" stroke="currentColor" stroke-width="2"/><circle cx="12" cy="12" r="5" stroke="currentColor" stroke-width="2"/><circle cx="12" cy="12" r="1.5" fill="currentColor"/>"#,
};

pub static GAUGE: Icon = Icon {
    name: "pace-gauge",
    view: 24.0,
    body: r#"<path d="M12 14l4-4" stroke="currentColor" stroke-width="2" stroke-linecap="round"/><path d="M3.34 19a10 10 0 1 1 17.32 0" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>"#,
};

pub static EYE_OFF: Icon = Icon {
    name: "pace-eye-off",
    view: 24.0,
    body: r#"<path d="M10.7 5.1A9.8 9.8 0 0 1 12 5c6.5 0 10 7 10 7a17 17 0 0 1-2.2 3.2M6.6 6.6A17 17 0 0 0 2 12s3.5 7 10 7a9.7 9.7 0 0 0 5.4-1.6M9.9 9.9a3 3 0 0 0 4.2 4.2M3 3l18 18" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub static SHIELD: Icon = Icon {
    name: "pace-shield",
    view: 24.0,
    body: r#"<path d="M12 3 4.5 6v5.5c0 4.9 3.2 8.7 7.5 9.8 4.3-1.1 7.5-4.9 7.5-9.8V6L12 3Z" stroke="currentColor" stroke-width="2" stroke-linejoin="round"/>"#,
};

pub static WINDOW_MINIMIZE: Icon = Icon {
    name: "pace-win-minimize",
    view: 24.0,
    body: r#"<path d="M5 12h14" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>"#,
};

pub static WINDOW_MAXIMIZE: Icon = Icon {
    name: "pace-win-maximize",
    view: 24.0,
    body: r#"<rect x="5" y="5" width="14" height="14" rx="2" stroke="currentColor" stroke-width="2" stroke-linejoin="round"/>"#,
};

pub static WINDOW_RESTORE: Icon = Icon {
    name: "pace-win-restore",
    view: 24.0,
    body: r#"<path d="M9 5h8a2 2 0 0 1 2 2v8" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><rect x="5" y="9" width="10" height="10" rx="1.5" stroke="currentColor" stroke-width="2" stroke-linejoin="round"/>"#,
};

pub static WINDOW_CLOSE: Icon = Icon {
    name: "pace-win-close",
    view: 24.0,
    body: r#"<path d="M6 6l12 12M18 6 6 18" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>"#,
};

/// 12 radial spokes matching the classic Apple/iOS spinner (clockwise from 12 o'clock).
pub static SPINNER_SPOKES: [Icon; 12] = [
    Icon {
        name: "pace-spoke-0",
        view: 24.0,
        body: r#"<path d="M12.00 6.40L12.00 1.60" stroke="currentColor" stroke-width="2.1" stroke-linecap="round"/>"#,
    },
    Icon {
        name: "pace-spoke-1",
        view: 24.0,
        body: r#"<path d="M14.80 7.15L17.20 2.99" stroke="currentColor" stroke-width="2.1" stroke-linecap="round"/>"#,
    },
    Icon {
        name: "pace-spoke-2",
        view: 24.0,
        body: r#"<path d="M16.85 9.20L21.01 6.80" stroke="currentColor" stroke-width="2.1" stroke-linecap="round"/>"#,
    },
    Icon {
        name: "pace-spoke-3",
        view: 24.0,
        body: r#"<path d="M17.60 12.00L22.40 12.00" stroke="currentColor" stroke-width="2.1" stroke-linecap="round"/>"#,
    },
    Icon {
        name: "pace-spoke-4",
        view: 24.0,
        body: r#"<path d="M16.85 14.80L21.01 17.20" stroke="currentColor" stroke-width="2.1" stroke-linecap="round"/>"#,
    },
    Icon {
        name: "pace-spoke-5",
        view: 24.0,
        body: r#"<path d="M14.80 16.85L17.20 21.01" stroke="currentColor" stroke-width="2.1" stroke-linecap="round"/>"#,
    },
    Icon {
        name: "pace-spoke-6",
        view: 24.0,
        body: r#"<path d="M12.00 17.60L12.00 22.40" stroke="currentColor" stroke-width="2.1" stroke-linecap="round"/>"#,
    },
    Icon {
        name: "pace-spoke-7",
        view: 24.0,
        body: r#"<path d="M9.20 16.85L6.80 21.01" stroke="currentColor" stroke-width="2.1" stroke-linecap="round"/>"#,
    },
    Icon {
        name: "pace-spoke-8",
        view: 24.0,
        body: r#"<path d="M7.15 14.80L2.99 17.20" stroke="currentColor" stroke-width="2.1" stroke-linecap="round"/>"#,
    },
    Icon {
        name: "pace-spoke-9",
        view: 24.0,
        body: r#"<path d="M6.40 12.00L1.60 12.00" stroke="currentColor" stroke-width="2.1" stroke-linecap="round"/>"#,
    },
    Icon {
        name: "pace-spoke-10",
        view: 24.0,
        body: r#"<path d="M7.15 9.20L2.99 6.80" stroke="currentColor" stroke-width="2.1" stroke-linecap="round"/>"#,
    },
    Icon {
        name: "pace-spoke-11",
        view: 24.0,
        body: r#"<path d="M9.20 7.15L6.80 2.99" stroke="currentColor" stroke-width="2.1" stroke-linecap="round"/>"#,
    },
];
