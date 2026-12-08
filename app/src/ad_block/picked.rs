use std::cell::RefCell;

pub const MOST: usize = 5;

pub fn candidates(selector: &str) -> Vec<String> {
    let parts: Vec<&str> = (selector.split(" > ").map(str::trim))
        .filter(|part| !part.is_empty())
        .collect();
    let mut found: Vec<String> = Vec::new();
    for taken in 1..=parts.len() {
        let tail = &parts[parts.len() - taken..];
        let every_tag = taken == 1 && taken < parts.len() && is_tag(tail[0]);
        let candidate = tail.join(" > ");
        if !every_tag && candidate != "body" && !found.contains(&candidate) {
            found.push(candidate);
        }
    }
    let past = found.len().saturating_sub(MOST);
    found.split_off(past)
}

fn is_tag(part: &str) -> bool {
    part.bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

pub fn filter_line(site: &str, selector: &str) -> String {
    format!("{site}##{selector}")
}

pub fn site_and_selector(line: &str) -> Option<(&str, &str)> {
    let (site, selector) = line.trim().split_once("##")?;
    let named = !site.is_empty() && !site.contains(',') && !site.starts_with('~');
    (named && !selector.is_empty() && !selector.starts_with("+js(")).then_some((site, selector))
}

pub fn with_filter(filters: &str, line: &str) -> Option<String> {
    if filters.lines().any(|each| each.trim() == line) {
        return None;
    }
    let kept = filters.trim_end();
    Some(match kept.is_empty() {
        true => line.to_owned(),
        false => format!("{kept}\n{line}"),
    })
}

pub fn without_filter(filters: &str, line: &str) -> String {
    (filters.lines())
        .filter(|each| each.trim() != line.trim())
        .collect::<Vec<_>>()
        .join("\n")
}

#[derive(Default)]
pub struct Hidden {
    shown: Vec<(u64, String, String)>,
}

impl Hidden {
    pub fn hide(&mut self, profile: u64, site: &str, selector: &str) -> bool {
        let kept = (profile, site.to_owned(), selector.to_owned());
        let new = !self.shown.contains(&kept);
        if new {
            self.shown.push(kept);
        }
        new
    }

    pub fn forget(&mut self, line: &str) -> Vec<(u64, String)> {
        let Some((site, selector)) = site_and_selector(line) else {
            return Vec::new();
        };
        let mut sites = Vec::new();
        self.shown.retain(|(profile, each, hidden)| {
            let gone = each == site && hidden == selector;
            if gone && !sites.contains(&(*profile, site.to_owned())) {
                sites.push((*profile, site.to_owned()));
            }
            !gone
        });
        sites
    }

    pub fn css(&self, profile: u64, site: &str, css: &str) -> String {
        let mut css = css.to_owned();
        for (_, _, selector) in (self.shown.iter()).filter(|it| it.0 == profile && it.1 == site) {
            if !css.is_empty() && !css.ends_with('\n') {
                css.push('\n');
            }
            css.push_str(&format!("{selector} {{ display: none !important; }}\n"));
        }
        css
    }
}

thread_local! {
    static HIDDEN: RefCell<Hidden> = RefCell::default();
}

pub fn with<R>(change: impl FnOnce(&mut Hidden) -> R) -> R {
    HIDDEN.with_borrow_mut(change)
}

pub fn show(profile: u64, site: &str) {
    let css = crate::boosts::with(|boosts| boosts.shown_css(profile, site));
    let css = with(|hidden| hidden.css(profile, site, &css));
    _ = crate::bc_safe::profile_set_boost(profile, site, &css);
}

pub fn add(profile: u64, site: &str, selector: &str) {
    let line = filter_line(site, selector);
    if let Some(filters) = with_filter(&crate::bc_safe::ad_block_filters(), &line) {
        crate::bc_safe::set_ad_block_filters(&filters);
        log!("browser: ad block filter added for {site}");
    }
    if with(|hidden| hidden.hide(profile, site, selector)) {
        show(profile, site);
    }
}

pub fn remove(line: &str) {
    let filters = without_filter(&crate::bc_safe::ad_block_filters(), line);
    crate::bc_safe::set_ad_block_filters(&filters);
    for (profile, site) in with(|hidden| hidden.forget(line)) {
        show(profile, &site);
    }
}

#[cfg(test)]
mod tests;
