#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Caps {
    pub id: &'static str,
    pub maker: &'static str,
    pub assistant: &'static str,
    pub provider: &'static str,
    pub efforts: &'static [&'static str],
    pub effort_defaults: &'static [(&'static str, &'static str)],
    pub images_in: bool,
    pub context: u32,
}

impl Caps {
    pub fn effort_default(&self, model: &str) -> Option<&'static str> {
        let family = model.split_once(' ').map(|(family, _)| family);
        (self.effort_defaults.iter())
            .find(|(name, _)| match name.contains(' ') {
                true => *name == model,
                false => Some(*name) == family,
            })
            .map(|&(_, level)| level)
            .filter(|level| self.efforts.contains(level))
    }
}

pub const PROVIDERS: &[Caps] = &[
    Caps {
        id: "claude",
        maker: "Anthropic",
        assistant: "Claude Code",
        provider: "Claude",
        efforts: &["low", "medium", "high", "xhigh", "max"],
        effort_defaults: &[
            ("Fable 5.2", "medium"),
            ("Opus 5.5", "medium"),
            ("Sonnet 5.5", "medium"),
            ("Haiku 5.5", "medium"),
            ("Opus 4.7", "xhigh"),
            ("Fable", "high"),
            ("Opus 5", "high"),
            ("Sonnet 5", "high"),
            ("Opus 4.8", "high"),
            ("Opus 4.6", "high"),
            ("Sonnet 4.6", "high"),
        ],
        images_in: true,
        context: 200_000,
    },
    Caps {
        id: "codex",
        maker: "OpenAI",
        assistant: "Codex",
        provider: "ChatGPT",
        efforts: &[],
        effort_defaults: &[],
        images_in: true,
        context: 272_000,
    },
    Caps {
        id: "agy",
        maker: "Google",
        assistant: "Antigravity",
        provider: "Antigravity",
        efforts: &["low", "medium", "high", "xhigh", "max"],
        effort_defaults: &[
            ("Gemini 4 Neon", "medium"),
            ("Gemini 4 Carbon", "medium"),
            ("Gemini 4 Hydrogen", "medium"),
        ],
        images_in: false,
        context: 1_000_000,
    },
];

pub fn caps(id: &str) -> Option<&'static Caps> {
    PROVIDERS.iter().find(|caps| caps.id == id)
}
