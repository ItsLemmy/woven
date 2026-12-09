pub const PROMPT_LIMIT: usize = 8_000;
pub const COMMAND_TITLE: &str = "Send to T3 Code";
pub const COMMAND_DETAIL: &str = "This page and your selection";
const SCHEME_LINK: &str = "t3code://new";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Gate {
    pub t3_code_on: bool,
    pub command_on: bool,
    pub private: bool,
    pub installed: bool,
}

impl Gate {
    pub fn shown(self) -> bool {
        self.t3_code_on && self.command_on && self.installed && !self.private
    }
}

pub fn handler_present(query_output: &str) -> bool {
    query_output.trim().ends_with(".desktop")
}

pub fn matches(typed: &str) -> bool {
    let typed = typed.trim().to_lowercase();
    if typed.len() < 2 {
        return false;
    }
    let words: Vec<&str> = typed.split_whitespace().collect();
    let name = "send to t3 code";
    name.starts_with(&typed)
        || words.iter().all(|word| {
            name.split(' ').any(|part| part.starts_with(word)) || "t3code".starts_with(word)
        })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub href: String,
    pub cut: bool,
}

pub fn github_repository(page: &str) -> Option<String> {
    let rest = page
        .strip_prefix("https://github.com/")
        .or_else(|| page.strip_prefix("https://www.github.com/"))
        .or_else(|| page.strip_prefix("http://github.com/"))?;
    let rest = rest.split(['?', '#']).next()?;
    let mut parts = rest.split('/');
    let (owner, name) = (parts.next()?, parts.next()?);
    let name = name.strip_suffix(".git").unwrap_or(name);
    let owner_ok = !owner.is_empty()
        && owner.len() <= 39
        && owner.starts_with(|c: char| c.is_ascii_alphanumeric())
        && owner.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    let name_ok = !name.is_empty()
        && name.len() <= 100
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        && !name.chars().all(|c| c == '.');
    let reserved = matches!(
        owner,
        "settings"
            | "orgs"
            | "marketplace"
            | "notifications"
            | "topics"
            | "search"
            | "login"
            | "explore"
            | "sponsors"
            | "features"
            | "about"
            | "pulls"
            | "issues"
    );
    (owner_ok && name_ok && !reserved).then(|| format!("{owner}/{name}"))
}

fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

fn prompt_of(page: &str, title: &str, selection: &str) -> String {
    let title = title.trim();
    let mut prompt = match title.is_empty() {
        true => page.to_string(),
        false => format!("{title}\n{page}"),
    };
    if !selection.is_empty() {
        prompt.push_str("\n\n");
        prompt.push_str(selection);
    }
    prompt
}

fn cut_to(text: &str, max: usize) -> &str {
    let mut used = 0;
    for (at, c) in text.char_indices() {
        used += c.len_utf16();
        if used > max {
            return &text[..at];
        }
    }
    text
}

pub fn link(page: &str, title: &str, selection: Option<&str>) -> Option<Link> {
    let page = page.trim();
    if !matches!(page.split_once("://"), Some(("http" | "https", _))) {
        return None;
    }
    let selection = selection.map(str::trim).unwrap_or("");
    let head = prompt_of(page, title, "");
    if units(&head) > PROMPT_LIMIT {
        let bare = prompt_of(page, "", "");
        return (units(&bare) <= PROMPT_LIMIT).then(|| build(&bare, page, false));
    }
    let full = prompt_of(page, title, selection);
    if units(&full) <= PROMPT_LIMIT {
        return Some(build(&full, page, false));
    }
    let room = PROMPT_LIMIT - units(&head) - units("\n\n");
    let kept = cut_to(selection, room).trim_end();
    let prompt = prompt_of(page, title, kept);
    Some(build(&prompt, page, true))
}

fn build(prompt: &str, page: &str, cut: bool) -> Link {
    let mut href = format!("{SCHEME_LINK}?prompt={}", encode(prompt));
    if let Some(repo) = github_repository(page) {
        href.push_str("&repo=");
        href.push_str(&encode(&repo));
    }
    Link { href, cut }
}

fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 3);
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

pub const CUT_NOTE: &str = "The selection was long, so only the start went to T3 Code.";

#[cfg(test)]
mod tests {
    use super::*;

    fn decoded(href: &str) -> (String, Option<String>) {
        let query = href.strip_prefix("t3code://new?").expect("local scheme");
        let mut prompt = None;
        let mut repo = None;
        for pair in query.split('&') {
            let (key, value) = pair.split_once('=').unwrap();
            let mut bytes = Vec::new();
            let raw = value.as_bytes();
            let mut at = 0;
            while at < raw.len() {
                if raw[at] == b'%' {
                    bytes.push(u8::from_str_radix(&value[at + 1..at + 3], 16).unwrap());
                    at += 3;
                } else {
                    bytes.push(raw[at]);
                    at += 1;
                }
            }
            let value = String::from_utf8(bytes).unwrap();
            match key {
                "prompt" => prompt = Some(value),
                "repo" => repo = Some(value),
                other => panic!("unexpected {other}"),
            }
        }
        (prompt.unwrap(), repo)
    }

    #[test]
    fn page_and_selection_make_one_prompt() {
        let made = link(
            "https://example.com/a?b=1",
            "Example",
            Some("  hello\nworld "),
        )
        .unwrap();
        assert!(!made.cut);
        let (prompt, repo) = decoded(&made.href);
        assert_eq!(prompt, "Example\nhttps://example.com/a?b=1\n\nhello\nworld");
        assert_eq!(repo, None);
    }

    #[test]
    fn no_selection_or_title_leaves_just_the_address() {
        let made = link("https://example.com/", "  ", None).unwrap();
        assert_eq!(decoded(&made.href).0, "https://example.com/");
        let blank = link("https://example.com/", "T", Some("   ")).unwrap();
        assert_eq!(decoded(&blank.href).0, "T\nhttps://example.com/");
    }

    #[test]
    fn only_web_pages_are_sent() {
        for page in [
            "file:///etc/passwd",
            "about:blank",
            "chrome://settings",
            "javascript:1",
            "",
        ] {
            assert_eq!(link(page, "t", None), None, "{page}");
        }
    }

    #[test]
    fn the_link_stays_on_this_computer() {
        let made = link("https://example.com/", "t", Some("x")).unwrap();
        assert!(made.href.starts_with("t3code://new?prompt="));
        assert!(!made.href.contains("app.t3.codes"));
    }

    #[test]
    fn reserved_and_unicode_text_round_trips() {
        let selection = "a&b=c#d%e 日本語 🙂\"'<>";
        let made = link("https://example.com/", "T&T", Some(selection)).unwrap();
        let (prompt, _) = decoded(&made.href);
        assert_eq!(prompt, format!("T&T\nhttps://example.com/\n\n{selection}"));
        assert!(!made.href.contains(' ') && !made.href.contains('#'));
    }

    #[test]
    fn github_pages_name_their_repository() {
        for (page, repo) in [
            (
                "https://github.com/tielemans-dev/woven/pull/12",
                "tielemans-dev/woven",
            ),
            (
                "https://github.com/tielemans-dev/woven/issues/3#issuecomment-1",
                "tielemans-dev/woven",
            ),
            ("https://github.com/o/r.git", "o/r"),
            ("https://github.com/o/r?tab=readme", "o/r"),
            ("https://www.github.com/o/r/actions/runs/1", "o/r"),
        ] {
            assert_eq!(github_repository(page).as_deref(), Some(repo), "{page}");
        }
        for page in [
            "https://github.com/",
            "https://github.com/o",
            "https://github.com/settings/profile",
            "https://github.com/-bad/r",
            "https://gist.github.com/o/r",
            "https://example.com/o/r",
            "https://github.com/o/..",
        ] {
            assert_eq!(github_repository(page), None, "{page}");
        }
    }

    #[test]
    fn a_github_page_opens_the_draft_for_its_repository() {
        let made = link("https://github.com/o/r/issues/9", "Bug", None).unwrap();
        assert_eq!(decoded(&made.href).1.as_deref(), Some("o/r"));
        assert!(made.href.ends_with("&repo=o%2Fr"));
    }

    #[test]
    fn a_long_selection_is_cut_and_the_page_stays_whole() {
        let page = "https://example.com/p";
        let selection = "é".repeat(PROMPT_LIMIT);
        let made = link(page, "Title", Some(&selection)).unwrap();
        assert!(made.cut);
        let (prompt, _) = decoded(&made.href);
        assert!(units(&prompt) <= PROMPT_LIMIT);
        assert!(prompt.starts_with("Title\nhttps://example.com/p\n\né"));
        assert!(units(&prompt) > PROMPT_LIMIT - 4);
    }

    #[test]
    fn astral_characters_are_never_split() {
        let selection = "🙂".repeat(PROMPT_LIMIT);
        let made = link("https://example.com/", "", Some(&selection)).unwrap();
        let (prompt, _) = decoded(&made.href);
        assert!(units(&prompt) <= PROMPT_LIMIT);
        assert!(made.cut);
    }

    #[test]
    fn a_selection_that_just_fits_is_not_reported_cut() {
        let head = "https://example.com/\n\n";
        let selection = "x".repeat(PROMPT_LIMIT - units(head));
        let made = link("https://example.com/", "", Some(&selection)).unwrap();
        assert!(!made.cut);
        assert_eq!(units(&decoded(&made.href).0), PROMPT_LIMIT);
    }

    #[test]
    fn an_oversized_title_gives_way_before_the_address() {
        let title = "t".repeat(PROMPT_LIMIT);
        let made = link("https://example.com/", &title, Some("sel")).unwrap();
        assert_eq!(decoded(&made.href).0, "https://example.com/");
    }

    #[test]
    fn an_address_too_long_for_the_link_sends_nothing() {
        let page = format!("https://example.com/{}", "a".repeat(PROMPT_LIMIT));
        assert_eq!(link(&page, "t", None), None);
    }

    #[test]
    fn the_command_shows_only_when_everything_allows_it() {
        let all = Gate {
            t3_code_on: true,
            command_on: true,
            private: false,
            installed: true,
        };
        assert!(all.shown());
        assert!(!Gate::default().shown());
        assert!(
            !Gate {
                t3_code_on: false,
                ..all
            }
            .shown()
        );
        assert!(
            !Gate {
                command_on: false,
                ..all
            }
            .shown()
        );
        assert!(
            !Gate {
                installed: false,
                ..all
            }
            .shown()
        );
        assert!(
            !Gate {
                private: true,
                ..all
            }
            .shown()
        );
    }

    #[test]
    fn the_scheme_handler_query_is_read() {
        assert!(handler_present("t3-code.desktop\n"));
        assert!(handler_present("com.t3tools.T3Code.desktop"));
        assert!(!handler_present(""));
        assert!(!handler_present("\n"));
    }

    #[test]
    fn typing_finds_the_command() {
        for typed in [
            "send to t3 code",
            "Send to T3",
            "t3",
            "send t3",
            "t3 code",
            "t3code",
            "sen",
        ] {
            assert!(matches(typed), "{typed}");
        }
        for typed in ["", " ", "t", "google", "github.com", "send to slack"] {
            assert!(!matches(typed), "{typed}");
        }
    }
}
