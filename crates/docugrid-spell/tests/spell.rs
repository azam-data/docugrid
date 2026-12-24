//! Spellcheck against the pinned dictionaries.
//!
//! The dictionaries are downloaded by `scripts/fetch-dictionaries.*`
//! into `dictionaries/` at the workspace root (or `DOCUGRID_DICTIONARIES`).
//! CI always fetches them; without them the tests that need them say so and
//! stop, so a fresh checkout still builds.

use std::path::PathBuf;

use docugrid_spell::{English, Language, SpellChecker, SpellError};

fn dir() -> Option<PathBuf> {
    let dir = std::env::var_os("DOCUGRID_DICTIONARIES").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../dictionaries"),
        PathBuf::from,
    );
    let ok = Language::ALL
        .iter()
        .all(|l| l.files().iter().all(|f| dir.join(f.name).is_file()));
    if ok {
        Some(dir)
    } else if std::env::var_os("CI").is_some() {
        panic!("dictionaries missing in CI: run scripts/fetch-dictionaries");
    } else {
        eprintln!("skipping: dictionaries not fetched");
        None
    }
}

#[test]
fn english() {
    let Some(dir) = dir() else { return };
    let sc = SpellChecker::new(dir);
    assert!(sc.check("revenue").expect("load"));
    assert!(sc.check("quarterly").expect("load"));
    assert!(!sc.check("reveneu").expect("load"));
    let s = sc.suggest("reveneu").expect("load");
    assert!(s.iter().any(|w| w == "revenue"), "{s:?}");
    // Acronyms and numbers are not flagged.
    assert!(sc.check("IFRS").expect("acronym"));
    assert!(sc.check("2026").expect("number"));
}

#[test]
fn either_english_or_only_one() {
    let Some(dir) = dir() else { return };
    let sc = SpellChecker::new(dir);
    let ok = |w: &str| sc.check(w).expect("load");
    let british = [
        "organisation",
        "programme",
        "colour",
        "centralised",
        "Labour’s",
    ];
    let american = ["color", "centralized", "favor"];
    // Unless told otherwise, both are right.
    assert!(british.iter().chain(&american).all(|w| ok(w)));
    assert!(!ok("organisatoin"));
    let better = sc.suggest("organisatoin").expect("load");
    assert!(better.iter().any(|w| w == "organisation"), "{better:?}");
    sc.set_english(English::American);
    assert!(british.iter().all(|w| !ok(w)) && american.iter().all(|w| ok(w)));
    sc.set_english(English::British);
    assert!(british.iter().all(|w| ok(w)) && american.iter().all(|w| !ok(w)));
    let better = sc.suggest("color").expect("load");
    assert!(better.iter().any(|w| w == "colour"), "{better:?}");
    assert!(ok("crore") && ok("বাংলা"), "the rest stays");
}

#[test]
fn bangla() {
    let Some(dir) = dir() else { return };
    let sc = SpellChecker::new(dir);
    for w in ["আমি", "বাংলা", "ভাষা", "বছর"] {
        assert!(sc.check(w).expect("load"), "{w} should be correct");
    }
    assert!(!sc.check("বাংলাাা").expect("load"));
}

#[test]
fn arabic() {
    let Some(dir) = dir() else { return };
    let sc = SpellChecker::new(dir);
    for w in ["العربية", "كتاب", "السنة"] {
        assert!(sc.check(w).expect("load"), "{w} should be correct");
    }
    // Diacritics are ignored as the dictionary says (IGNORE line).
    assert!(sc.check("كِتَاب").expect("load"));
    assert!(!sc.check("كتابببب").expect("load"));
}

#[test]
fn mixed_paragraph() {
    let Some(dir) = dir() else { return };
    let sc = SpellChecker::new(dir);
    let text = "Revenue grew 12%. রাজস্ব বেড়েছে বাংলাাা. الإيرادات ارتفعت كتابببب. Recieved IFRS.";
    let (bad, errors) = sc.check_text(text);
    assert!(errors.is_empty(), "{errors:?}");
    let words: Vec<_> = bad.iter().map(|m| (m.word.as_str(), m.lang)).collect();
    assert!(words.contains(&("Recieved", Language::En)), "{words:?}");
    assert!(words.contains(&("বাংলাাা", Language::Bn)), "{words:?}");
    assert!(words.contains(&("كتابببب", Language::Ar)), "{words:?}");
    for m in &bad {
        assert_eq!(&text[m.start..m.end], m.word);
    }
    // Personal dictionary.
    sc.set_personal(["Recieved"]);
    let (bad, _) = sc.check_text(text);
    assert!(!bad.iter().any(|m| m.word == "Recieved"));
}

#[test]
fn altered_or_missing_dictionary_is_refused() {
    let tmp = std::env::temp_dir().join(format!("dg-spell-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).expect("tmp");
    let sc = SpellChecker::new(&tmp);
    assert!(sc.installed().is_empty());
    assert!(matches!(
        sc.load(Language::En),
        Err(SpellError::Missing { .. })
    ));

    // Same size, different content.
    let [aff, dic] = Language::En.files();
    std::fs::write(tmp.join(aff.name), vec![b'#'; aff.size as usize]).expect("aff");
    std::fs::write(tmp.join(dic.name), vec![b'1'; dic.size as usize]).expect("dic");
    let sc = SpellChecker::new(&tmp);
    assert!(matches!(
        sc.load(Language::En),
        Err(SpellError::HashMismatch { .. })
    ));
    // Words in that language are skipped, not flagged, and the error is reported once.
    let (bad, errors) = sc.check_text("Teh quick brwn fox");
    assert!(bad.is_empty());
    let missing: Vec<_> = errors.keys().copied().collect();
    assert_eq!(missing, [Language::En, Language::EnGb]);
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn script_detection() {
    assert_eq!(Language::of_word("hello"), Some(Language::En));
    assert_eq!(Language::of_word("বাংলা"), Some(Language::Bn));
    assert_eq!(Language::of_word("العربية"), Some(Language::Ar));
    assert_eq!(Language::of_word("abcবাংলা"), None);
    assert_eq!(Language::of_word("১২৩"), None);
    assert_eq!(Language::of_word("٢٠٢٦"), None);
    assert_eq!(Language::of_word("中文"), None);
}

#[test]
fn everyday_text_is_left_alone() {
    let Some(dir) = dir() else { return };
    let sc = SpellChecker::new(dir);
    let bad = |text: &str| -> Vec<String> {
        let (bad, errors) = sc.check_text(text);
        assert!(errors.is_empty(), "{errors:?}");
        bad.into_iter().map(|m| m.word).collect()
    };
    // Acronyms with an ending, possessives, curly quotes, amounts.
    let fine = "The Bank’s NPLs and ALCO's SMEs don’t need Tk 5bn (or 12 lakh taka) in repo. FINTECH’s x-axis.";
    assert_eq!(bad(fine), Vec::<String>::new());
    // Addresses, with a mistake after them that still shows.
    let addresses =
        "See https://exampel.com/repotr, mail trezury@exampel.com or C:\\Repotrs\\x now. Repotr";
    assert_eq!(bad(addresses), ["Repotr"]);
    // One Bangla word written both ways, and with a joiner.
    for w in [
        "হয়েছে",
        "হ\u{9af}\u{9bc}েছে",
        "ব\u{9a1}\u{9bc}",
        "র\u{200d}্যাব",
    ] {
        assert!(sc.check(w).expect("load"), "{w}");
    }
}

#[test]
fn personal_words_match_in_every_form() {
    let Some(dir) = dir() else { return };
    let sc = SpellChecker::new(dir);
    let ok = |w: &str| sc.check(w).expect("load");
    assert!(!ok("mudarib") && !ok("Azamco"));
    sc.set_personal(["mudarib", " Azamco ", "", "পর্যাপ্ততা"]);
    for w in [
        "mudarib",
        "Mudarib",
        "MUDARIB",
        "mudarib’s",
        "Azamco",
        "AZAMCO",
        "Azamco's",
        "পর্যাপ্ততা",
    ] {
        assert!(ok(w), "{w}");
    }
    assert!(!ok("azamco"), "a name keeps its capital");
    // Set again: the words before are gone.
    sc.set_personal(["Azamco"]);
    assert!(!ok("mudarib") && ok("Azamco"));
}
