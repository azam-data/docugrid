//! What the grammar check finds in a report, and what it leaves alone.

use docugrid_grammar::{Checker, Issue, Options, is_english};
use docugrid_spell::English;

fn check(text: &str) -> Vec<Issue> {
    Checker::default().check(text, &Options::default())
}

fn pieces(text: &str) -> Vec<&str> {
    check(text).iter().map(|i| &text[i.start..i.end]).collect()
}

#[test]
fn everyday_slips_are_found_with_a_fix() {
    for (text, piece, fix) in [
        ("The reason for the the decline is clear.", "the the", "the"),
        ("An deposit was opened.", "An", "A"),
        ("A increase in rates helps the Bank.", "A", "An"),
        ("The Board could of approved it.", "could of", "could have"),
        ("The Board met, but it's members were late.", "it's", "its"),
        // Letters of more than one byte before the mistake.
        (
            "‘টাকা’: the Board should of approved it.",
            "should of",
            "should have",
        ),
    ] {
        let found = check(text);
        assert_eq!(found.len(), 1, "{text}: {found:?}");
        assert_eq!(&text[found[0].start..found[0].end], piece, "{text}");
        assert_eq!(
            found[0].fixes.first().map(String::as_str),
            Some(fix),
            "{text}"
        );
        assert!(!found[0].message.contains('`'), "{found:?}");
    }
}

#[test]
fn good_business_english_is_left_alone() {
    for text in [
        "The Bank's liquidity coverage ratio (LCR) stood at 123.45% as of 30 June 2026.",
        "Deposits grew by Tk 1,250 crore, driven by low-cost CASA mobilisation.",
        "ALCO reviewed the repricing gap and EVE sensitivity under a 200 bps shock.",
        "Gap = RSA − RSL; a positive gap benefits from rising rates.",
        "The interbank rate, data source and file name are below. Press Ctrl+S.",
        "The organisation favours centralised management of deposits, loans and bonds.",
        "The organization favors centralized management.",
        "Source: Bangladesh Bank, MCR 2026",
        "The roadmap is in C:\\Reports\\alm\\config.json and at https://exampel.com/a/config.",
        "loans and advances",
        "Ref: BA/TSY/ALCO/2026/07",
    ] {
        assert_eq!(pieces(text), Vec::<&str>::new(), "{text}");
    }
}

#[test]
fn only_english_text_is_checked() {
    assert!(is_english("Net profit rose, নিট মুনাফা too."));
    for text in [
        "",
        "a",
        "12.5% (0)",
        "ব্যাংকের আমানত বেড়েছে CASA the the.",
        "ارتفعت الودائع the the.",
    ] {
        assert!(!is_english(text), "{text}");
        assert!(check(text).is_empty(), "{text}");
    }
}

#[test]
fn options_apply_to_texts_checked_before() {
    let mut checker = Checker::default();
    let mut options = Options::default();
    let text = "An deposit was opened for the the client.";
    let all = checker.check(text, &options);
    assert_eq!(all.len(), 2, "{all:?}");
    assert_eq!(checker.check(text, &options), all, "remembered");
    options.off.push(all[1].rule.clone());
    assert_eq!(checker.check(text, &options), all[..1]);
    options.off.clear();
    options.english = English::American;
    assert_eq!(checker.check(text, &options).len(), 2);
}

#[test]
fn many_texts_side_by_side_give_the_same() {
    let texts: Vec<String> = (0..70)
        .map(|n| match n % 3 {
            0 => format!("In year {n} the the rate rose."),
            1 => format!("In year {n} the rate rose."),
            _ => format!("সাল {n} the the"),
        })
        .collect();
    let texts: Vec<&str> = texts.iter().chain(&texts).map(String::as_str).collect();
    let options = Options::default();
    let mut one = Checker::default();
    let one_by_one: Vec<_> = texts.iter().map(|t| one.check(t, &options)).collect();
    assert_eq!(Checker::default().check_all(&texts, &options), one_by_one);
}
