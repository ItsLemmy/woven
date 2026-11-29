//! What each provider says of itself, which the UI reads and never matches on (#4394): who makes
//! its models, what its assistant is called, its maker's mark and the efforts its program takes.
//! Today a table keyed by provider id; slice 5 (#4465) makes each row its adapter's Caps, and a new
//! provider is one more row, with no change to a menu, chip or Settings row.

use crate::shell::MakerMark;
use crate::tokens::menu::{
    CLAUDE_MARK, CLAUDE_MARK_INK, OPENAI_MARK, OPENAI_MARK_DARK, OPENAI_MARK_LIGHT,
};

/// One provider's own data.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Caps {
    /// The id ilo keeps it by, as Settings and kept threads name it.
    pub id: &'static str,
    /// Who makes its models, which a screen reader says before each of them (Z54).
    pub maker: &'static str,
    /// Its maker's name for its assistant, as its rows say it, in text only.
    pub assistant: &'static str,
    /// The plan the user signs in to, which every line naming a sign-in says as `{provider}`.
    pub provider: &'static str,
    /// Its maker's mark, before each of its models' names, as its maker publishes it (assets.rs
    /// MAKERS).
    pub mark: MakerMark,
    /// The effort levels its program takes at start, under the names its help gives them, in
    /// order; none where it takes no effort setting (#4140).
    pub efforts: &'static [&'static str],
    /// The one of `efforts` its program runs at when given none, for each model, as its maker
    /// documents it: by the model's name with its version (`Opus 5.5`), the first that fits, where
    /// a name alone (`Fable`) is the rest of that family. Only the effort menu's check and its
    /// trigger's name read it: the checked default passes no level, so the program's own default
    /// runs, and a stale row here can mislabel but never changes what runs. A model with none
    /// reads `Effort`.
    pub effort_defaults: &'static [(&'static str, &'static str)],
    /// Whether its program takes images with a message, which a composer's paste holds for it:
    /// where it doesn't, a pasted image is said not taken, never dropped (pastes.rs).
    pub images_in: bool,
}

impl Caps {
    /// The level `model`, by name, runs at when given none, where `effort_defaults` has it.
    pub fn effort_default(&self, model: &str) -> Option<&'static str> {
        let family = model.split_once(' ').map(|(family, _)| family);
        (self.effort_defaults.iter())
            .find(|(name, _)| match name.contains(' ') {
                true => *name == model,
                // A family stands for its versions alone: a name with none could be any of them.
                false => Some(*name) == family,
            })
            .map(|&(_, level)| level)
            .filter(|level| self.efforts.contains(level))
    }
}

/// Who a model menu's group is, as its rows say it: a provider's, or an account's in ilo's own
/// loop (#4465), named as its account is and with no mark.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Group<'a> {
    pub mark: Option<MakerMark>,
    /// Who makes its models, which a screen reader says before each of them (Z54).
    pub maker: &'a str,
    /// The name its one row has while it lists no model.
    pub assistant: &'a str,
}

impl<'a> From<&'a Caps> for Group<'a> {
    fn from(caps: &'a Caps) -> Self {
        Group {
            mark: Some(caps.mark),
            maker: caps.maker,
            assistant: caps.assistant,
        }
    }
}

/// The providers ilo has, in Settings' order.
pub const PROVIDERS: &[Caps] = &[
    Caps {
        id: "claude",
        maker: "Anthropic",
        assistant: "Claude Code",
        provider: "Claude",
        mark: MakerMark {
            path: "makers/claude-spark.svg",
            size: CLAUDE_MARK,
            light: CLAUDE_MARK_INK,
            dark: CLAUDE_MARK_INK,
        },
        // Claude Code's `--effort` lists these.
        efforts: &["low", "medium", "high", "xhigh", "max"],
        // Claude Code tells its default level nowhere it answers (not its help, not initialize's
        // models, not a run's init), so these are its documented ones: step 5 of "Effort
        // resolution order", code.claude.com/docs/en/model-config. Other models in that page's
        // effort table default to high; models not in it take no effort and have none here.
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
        // Claude Code's stream-json takes image blocks; Codex's app-server image items.
        images_in: true,
    },
    Caps {
        id: "codex",
        maker: "OpenAI",
        assistant: "Codex",
        provider: "ChatGPT",
        mark: MakerMark {
            path: "makers/openai-blossom.svg",
            size: OPENAI_MARK,
            light: OPENAI_MARK_LIGHT,
            dark: OPENAI_MARK_DARK,
        },
        // Codex's help names no effort option.
        efforts: &[],
        effort_defaults: &[],
        images_in: true,
    },
];

/// The provider kept by `id`, none for an id ilo has no provider by.
pub fn caps(id: &str) -> Option<&'static Caps> {
    PROVIDERS.iter().find(|caps| caps.id == id)
}
