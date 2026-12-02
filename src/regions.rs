use std::collections::HashSet;

use crate::config::Config;

pub fn matches(config: &Config, node: &str) -> bool {
    if config.regions.is_empty() {
        return true;
    }
    if let Some(code) = config.node_regions.get(node) {
        return config.regions.contains(code);
    }
    matches_codes(&config.regions, node)
}

pub fn matches_codes(regions: &HashSet<String>, node: &str) -> bool {
    if regions.is_empty() {
        return true;
    }
    let mut detected = HashSet::new();
    let upper = node.to_ascii_uppercase();
    let tokens: HashSet<_> = upper
        .split(|character: char| !character.is_ascii_alphabetic())
        .collect();
    let aliases: &[(&str, &[&str], &[&str])] = &[
        ("HK", &["HKG", "HONGKONG"], &["香港"]),
        (
            "JP",
            &["JPN", "JAPAN", "TOKYO", "OSAKA"],
            &["日本", "东京", "東京", "大阪"],
        ),
        ("US", &["USA", "UNITEDSTATES"], &["美国", "美國"]),
        ("SG", &["SGP", "SINGAPORE"], &["新加坡", "狮城", "獅城"]),
        (
            "TW",
            &["TWN", "TAIWAN", "TAIPEI"],
            &["台湾", "台灣", "臺灣", "台北", "臺北"],
        ),
        (
            "KR",
            &["KOR", "KOREA", "SEOUL"],
            &["韩国", "韓國", "首尔", "首爾"],
        ),
        (
            "GB",
            &["UK", "GBR", "BRITAIN", "LONDON"],
            &["英国", "英國", "伦敦", "倫敦"],
        ),
        ("DE", &["DEU", "GERMANY"], &["德国", "德國"]),
        ("CA", &["CANADA"], &["加拿大"]),
        (
            "AU",
            &["AUS", "AUSTRALIA", "SYDNEY"],
            &["澳大利亚", "澳大利亞", "澳洲"],
        ),
        ("FR", &["FRA", "FRANCE", "PARIS"], &["法国", "法國", "巴黎"]),
        ("NL", &["NLD", "NETHERLANDS"], &["荷兰", "荷蘭"]),
        ("CN", &["CHN", "CHINA"], &["中国大陆", "中國大陸"]),
    ];
    for (code, ascii, localized) in aliases {
        if tokens.contains(code)
            || ascii.iter().any(|alias| tokens.contains(alias))
            || localized.iter().any(|alias| node.contains(alias))
        {
            detected.insert((*code).to_string());
        }
    }
    for code in regions {
        if tokens.contains(code.as_str()) {
            detected.insert(code.clone());
        }
    }
    let mut indicators = node.chars().peekable();
    while let Some(first) = indicators.next() {
        if let Some(a) = flag_letter(first) {
            if let Some(b) = indicators.peek().copied().and_then(flag_letter) {
                indicators.next();
                detected.insert([a, b].iter().collect());
            }
        }
    }
    for (name, code) in [
        ("HONG KONG", "HK"),
        ("UNITED STATES", "US"),
        ("UNITED KINGDOM", "GB"),
    ] {
        if upper.match_indices(name).any(|(start, phrase)| {
            let end = start + phrase.len();
            !upper
                .as_bytes()
                .get(start.wrapping_sub(1))
                .is_some_and(u8::is_ascii_alphabetic)
                && !upper
                    .as_bytes()
                    .get(end)
                    .is_some_and(u8::is_ascii_alphabetic)
        }) {
            detected.insert(code.to_string());
        }
    }
    detected.len() == 1 && detected.iter().any(|code| regions.contains(code))
}

fn flag_letter(character: char) -> Option<char> {
    ('🇦'..='🇿')
        .contains(&character)
        .then(|| char::from(b'A' + (character as u32 - '🇦' as u32) as u8))
}
