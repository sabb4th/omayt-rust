//! Single-codepoint icons keep the menu columns predictable in both styles.
pub struct Icons {
    pub id: &'static str,
    pub name: &'static str,
    pub filters: [&'static str; 10],
    pub brand: &'static str,
    pub search: &'static str,
    pub resume: &'static str,
    pub video: &'static str,
    pub history: &'static str,
    pub music: &'static str,
    pub link: &'static str,
    pub downloads: &'static str,
    pub settings: &'static str,
    pub quit: &'static str,
    pub info: &'static str,
    pub filter: &'static str,
    pub channel: &'static str,
    pub cover: &'static str,
    pub tags: &'static str,
    pub image: &'static str,
    pub language: &'static str,
    pub volume: &'static str,
    pub more: &'static str,
    pub album: &'static str,
    pub time: &'static str,
    pub size: &'static str,
    pub chapters: &'static str,
    pub date: &'static str,
    pub file: &'static str,
    pub views: &'static str,
}

pub static NERD: Icons = Icons {
    id: "nerd",
    name: "Nerd Fonts",
    filters: ["󰍉", "󰃭", "󰃮", "󰃯", "󰃰", "󰈈", "󰔟", "󰥔", "󰦖", "󰑋"],
    brand: "󰗃",
    search: "",
    resume: "󰑈",
    video: "󰕧",
    history: "󰋚",
    music: "󰎆",
    link: "󰌷",
    downloads: "󰇚",
    settings: "󰒓",
    quit: "󰗼",
    info: "󰋼",
    filter: "󰈲",
    channel: "󰠃",
    cover: "󰋩",
    tags: "󰓹",
    image: "󰥶",
    language: "󰖟",
    volume: "󰕾",
    more: "󰐕",
    album: "󰀥",
    time: "󰥔",
    size: "󰋊",
    chapters: "󰷐",
    date: "󰃭",
    file: "󰈔",
    views: "󰈈",
};

pub static EMOJI: Icons = Icons {
    id: "emoji",
    name: "Emoji",
    filters: ["🔍", "📅", "📆", "🌙", "🎉", "👀", "⏳", "🕒", "🕕", "🔴"],
    brand: "📺",
    search: "🔍",
    resume: "🔁",
    video: "🎬",
    history: "🕘",
    music: "🎵",
    link: "🔗",
    downloads: "📥",
    settings: "🔧",
    quit: "🚪",
    info: "💡",
    filter: "🔎",
    channel: "👤",
    cover: "💿",
    tags: "🔖",
    image: "🌄",
    language: "🌍",
    volume: "🔊",
    more: "➕",
    album: "📀",
    time: "🕒",
    size: "💾",
    chapters: "📚",
    date: "📅",
    file: "📄",
    views: "👀",
};

impl Icons {
    pub fn next(&self) -> &'static Icons {
        if self.id == NERD.id {
            &EMOJI
        } else {
            &NERD
        }
    }
}

pub fn from_id(id: &str) -> &'static Icons {
    if id == EMOJI.id {
        &EMOJI
    } else {
        &NERD
    }
}
