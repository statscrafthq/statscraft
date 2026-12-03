//! `resolve` runs for every line of a syntax file; its short form must give what the plain one
//! (which makes a list of each name's words) gives, for names, abbreviations, cases and junk.

use super::*;

/// The first version of `resolve`, as it was.
fn plain(words: &[&str]) -> Resolution {
    let mut best = Vec::new();
    let mut best_rank = (0, false);
    for (name, spec) in names() {
        let parts: Vec<&str> = name.split(' ').collect();
        let pairs = || parts.iter().zip(words);
        if parts.len() > words.len() || !pairs().all(|(part, word)| matches_keyword(word, part)) {
            continue;
        }
        let exact = pairs().all(|(part, word)| word.eq_ignore_ascii_case(part));
        if !exact && IN_FULL.contains(&name) {
            continue;
        }
        let rank = (parts.len(), exact);
        if rank > best_rank {
            best.clear();
            best_rank = rank;
        }
        if rank == best_rank {
            best.push((name, spec));
        }
    }
    match best.as_slice() {
        [] => Resolution::Unknown,
        [(_, Some(spec))] => Resolution::Supported(spec, best_rank.0),
        [(name, None)] => Resolution::Unsupported(name, best_rank.0),
        many => Resolution::Ambiguous(many.iter().map(|(name, _)| *name).collect()),
    }
}

/// A comparable form of a resolution.
fn shown(r: Resolution) -> String {
    match r {
        Resolution::Supported(spec, n) => format!("supported {} {n}", spec.name),
        Resolution::Unsupported(name, n) => format!("unsupported {name} {n}"),
        Resolution::Ambiguous(names) => format!("ambiguous {names:?}"),
        Resolution::Unknown => "unknown".to_string(),
    }
}

#[test]
fn the_short_resolve_gives_what_the_plain_one_gives() {
    let mut inputs: Vec<Vec<String>> = vec![
        vec![],
        vec![String::new()],
        vec!["a".into()],
        vec!["zzz".into()],
        vec!["FREQ".into(), "FOO".into()],
        vec!["T-TEST".into()],
        vec!["ÅÄÖ".into()],
        vec!["é".into(), "x".into()],
    ];
    for (name, _) in names() {
        let words: Vec<&str> = name.split(' ').collect();
        for upper in [true, false] {
            let cased = |w: &str| {
                if upper {
                    w.to_uppercase()
                } else {
                    w.to_lowercase()
                }
            };
            // in full, with a word after it, and with only the first words
            let full: Vec<String> = words.iter().map(|w| cased(w)).collect();
            inputs.push(full.clone());
            inputs.push([full.clone(), vec!["x".into()]].concat());
            inputs.push(full[..1].to_vec());
            // every word cut to three letters, and to each length between
            for cut in 1..=12 {
                inputs.push(
                    words
                        .iter()
                        .map(|w| cased(&w[..w.len().min(cut)]))
                        .collect(),
                );
                inputs.push(
                    words
                        .iter()
                        .enumerate()
                        .map(|(i, w)| cased(&w[..if i == 0 { w.len().min(cut) } else { w.len() }]))
                        .collect(),
                );
            }
        }
    }
    // the cuts of a short name repeat each other (and the full name): each input once
    inputs.sort();
    inputs.dedup();
    assert!(inputs.len() > 5000, "{} inputs", inputs.len());
    for words in &inputs {
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        assert_eq!(
            shown(resolve(&words)),
            shown(plain(&words)),
            "words {words:?}"
        );
    }
}
