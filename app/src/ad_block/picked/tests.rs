use super::*;

#[test]
fn a_picked_selector_offers_its_tails_from_broad_to_narrow() {
    assert_eq!(
        candidates("#main > div:nth-of-type(2) > aside:nth-of-type(3)"),
        [
            "aside:nth-of-type(3)",
            "div:nth-of-type(2) > aside:nth-of-type(3)",
            "#main > div:nth-of-type(2) > aside:nth-of-type(3)",
        ]
    );
    assert_eq!(candidates("#ad"), ["#ad"]);
    assert_eq!(candidates("#sponsor > iframe"), ["#sponsor > iframe"]);
}

#[test]
fn a_bare_tag_alone_is_never_offered_since_it_would_hide_every_one() {
    assert_eq!(
        candidates("body > main > aside"),
        ["main > aside", "body > main > aside"]
    );
    assert_eq!(candidates("body > div"), ["body > div"]);
    assert_eq!(candidates("custom-ad"), ["custom-ad"]);
    assert!(candidates("body").is_empty());
    assert!(candidates("").is_empty());
    assert!(candidates(" > ").is_empty());
}

#[test]
fn a_deep_pick_keeps_the_narrowest_few() {
    let deep = "body > div > div > div > div > div > div > section";
    let offered = candidates(deep);
    assert_eq!(offered.len(), MOST);
    assert_eq!(offered.last().unwrap(), deep, "the exact pick stays");
    assert_eq!(offered[0], "div > div > div > section");
    assert!(
        offered
            .windows(2)
            .all(|pair| pair[1].ends_with(pair[0].as_str()) && pair[1].len() > pair[0].len()),
        "each candidate narrows the one before it: {offered:?}"
    );
}

#[test]
fn a_filter_names_its_site_then_the_selector() {
    assert_eq!(filter_line("example.com", "#ad"), "example.com###ad");
    assert_eq!(
        filter_line("news.example", "main > aside:nth-of-type(2)"),
        "news.example##main > aside:nth-of-type(2)"
    );
    assert_eq!(
        site_and_selector("news.example##main > aside"),
        Some(("news.example", "main > aside"))
    );
    for not_one in [
        "##.ad",
        "example.com##",
        "||ads.example^",
        "a.example,b.example##.ad",
        "~a.example##.ad",
        "example.com##+js(set, x, 1)",
    ] {
        assert_eq!(site_and_selector(not_one), None, "{not_one}");
    }
}

#[test]
fn adding_a_filter_appends_it_and_keeps_every_rule_already_there() {
    assert_eq!(
        with_filter("", "example.com##.ad").as_deref(),
        Some("example.com##.ad")
    );
    let mine = "! my own\n||tracker.example^\nnews.example##.promo\n\n";
    assert_eq!(
        with_filter(mine, "example.com##.ad").as_deref(),
        Some("! my own\n||tracker.example^\nnews.example##.promo\nexample.com##.ad")
    );
    assert_eq!(
        with_filter(mine, "news.example##.promo"),
        None,
        "a filter already there isn't added twice"
    );
}

#[test]
fn removing_a_filter_takes_only_that_line() {
    let mine = "||tracker.example^\nexample.com##.ad\nnews.example##.promo";
    assert_eq!(
        without_filter(mine, "example.com##.ad"),
        "||tracker.example^\nnews.example##.promo"
    );
    assert_eq!(without_filter(mine, "absent.example##.x"), mine);
}

#[test]
fn a_picked_element_hides_on_its_site_now_and_comes_back_when_its_filter_goes() {
    let mut hidden = Hidden::default();
    assert!(hidden.hide(1, "example.com", "#ad"));
    assert!(!hidden.hide(1, "example.com", "#ad"), "once is enough");
    assert!(hidden.hide(2, "example.com", "#ad"));
    assert!(hidden.hide(1, "example.com", "aside"));
    assert_eq!(
        hidden.css(1, "example.com", ".boosted { color: red; }"),
        ".boosted { color: red; }\n#ad { display: none !important; }\n\
         aside { display: none !important; }\n"
    );
    assert_eq!(hidden.css(1, "other.example", ""), "");
    assert_eq!(
        hidden.forget("example.com###ad"),
        [(1, "example.com".to_owned()), (2, "example.com".to_owned())]
    );
    assert_eq!(
        hidden.css(1, "example.com", ""),
        "aside { display: none !important; }\n"
    );
    assert_eq!(hidden.css(2, "example.com", ".kept {}"), ".kept {}");
    assert!(hidden.forget("example.com###ad").is_empty());
    assert!(hidden.forget("||tracker.example^").is_empty());
}
