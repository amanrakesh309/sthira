//! Bounded wording audit, not a semantic entailment verifier.
use super::ScrapedWebDocument;
use regex::Regex;
use std::sync::OnceLock;

fn words() -> &'static Regex {
    static WORDS: OnceLock<Regex> = OnceLock::new();
    WORDS.get_or_init(|| Regex::new(r"[\p{L}\p{N}]+(?:[-'][\p{L}\p{N}]+)*").unwrap())
}
fn citations() -> &'static Regex {
    static CITATIONS: OnceLock<Regex> = OnceLock::new();
    CITATIONS.get_or_init(|| Regex::new(r"\[Source ([1-9][0-9]*)\]").unwrap())
}
fn quote_tokens() -> &'static Regex {
    static TOKENS: OnceLock<Regex> = OnceLock::new();
    TOKENS.get_or_init(|| {
        Regex::new(r"\{\{quote:[A-Za-z0-9_-]{1,32}\}\}|\[\[quote:[A-Za-z0-9_-]{1,32}\]\]").unwrap()
    })
}
// A wording aid only: tolerate a regular trailing-s inflection in longer English
// tokens (record/records, representation/representations). This does not prove
// that an actor, quantifier or paraphrase preserves the source's meaning.
fn normalized_word(word: &str) -> String {
    let lower = word.to_lowercase();
    if lower.is_ascii()
        && lower.len() > 4
        && lower.ends_with('s')
        && !lower.ends_with("ss")
        && !lower.ends_with("us")
        && !lower.ends_with("is")
    {
        lower[..lower.len() - 1].to_owned()
    } else {
        lower
    }
}
fn normalized(text: &str) -> String {
    let words = words()
        .find_iter(text)
        .map(|word| normalized_word(word.as_str()))
        .collect::<Vec<_>>();
    format!(" {} ", words.join(" "))
}
fn advice_label(text: &str) -> bool {
    matches!(
        normalized(text).trim(),
        "advice" | "suggestion" | "suggestions" | "implementation advice"
    )
}

pub(super) struct Evidence {
    sources: Vec<String>,
}
impl Evidence {
    pub(super) fn new(documents: &[ScrapedWebDocument]) -> Self {
        Self {
            sources: documents
                .iter()
                .map(|doc| normalized(&doc.content_md))
                .collect(),
        }
    }
    pub(super) fn issues(&self, text: &str, preferred_sources: &[usize]) -> Vec<String> {
        if self.sources.is_empty() {
            return vec![];
        }
        let mut issues = vec![];
        let mut fence: Option<(u8, usize)> = None;
        let mut advisory_heading: Option<usize> = None;
        for line in text.lines() {
            let indent = line.bytes().take_while(|byte| *byte == b' ').count();
            if indent > 3 || line.starts_with('\t') {
                continue;
            }
            let line = &line[indent..];
            if let Some(marker @ (b'`' | b'~')) = line.bytes().next() {
                let count = line.bytes().take_while(|byte| *byte == marker).count();
                if count >= 3 {
                    match fence {
                        Some((open, size))
                            if marker == open
                                && count >= size
                                && line[count..].trim().is_empty() =>
                        {
                            fence = None
                        }
                        None if marker != b'`' || !line[count..].contains('`') => {
                            fence = Some((marker, count))
                        }
                        _ => {}
                    }
                    continue;
                }
            }
            if fence.is_some() {
                continue;
            }
            let level = line.bytes().take_while(|byte| *byte == b'#').count();
            if (1..=6).contains(&level)
                && line
                    .as_bytes()
                    .get(level)
                    .is_some_and(|byte| matches!(byte, b' ' | b'\t'))
            {
                if advisory_heading.is_some_and(|prior| level <= prior) {
                    advisory_heading = None;
                }
                if advice_label(&line[level..]) {
                    advisory_heading = Some(level);
                }
                continue;
            }
            if advisory_heading.is_some()
                || line
                    .split_once(':')
                    .is_some_and(|(label, _)| label.len() < 64 && advice_label(label))
            {
                continue;
            }
            let cited = citations()
                .captures_iter(line)
                .filter_map(|capture| capture[1].parse::<usize>().ok())
                .collect::<Vec<_>>();
            let selected = if cited.is_empty() {
                preferred_sources.to_vec()
            } else if preferred_sources.is_empty() {
                cited
            } else {
                cited
                    .into_iter()
                    .filter(|id| preferred_sources.contains(id))
                    .collect()
            };
            let constrained = !preferred_sources.is_empty() || citations().is_match(line);
            let clean = citations().replace_all(line, " ");
            let clean = quote_tokens().replace_all(&clean, " ");
            for clause in clean.split_inclusive(['.', '!', '?']) {
                if clause.trim_end().ends_with('?') {
                    continue;
                }
                let tokens = words()
                    .find_iter(clause)
                    .map(|word| word.as_str())
                    .collect::<Vec<_>>();
                for (index, word) in tokens.iter().enumerate() {
                    if !word.eq_ignore_ascii_case("must")
                        && !matches!(*word, "SHOULD" | "SHALL" | "REQUIRED" | "RECOMMENDED")
                    {
                        continue;
                    }
                    let window = tokens[index.saturating_sub(2)..(index + 5).min(tokens.len())]
                        .iter()
                        .map(|word| normalized_word(word))
                        .collect::<Vec<_>>()
                        .join(" ");
                    let needle = format!(" {window} ");
                    if self.sources.iter().enumerate().any(|(source, body)| {
                        (!constrained || selected.contains(&(source + 1))) && body.contains(&needle)
                    }) {
                        continue;
                    }
                    let excerpt = clause
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" ")
                        .chars()
                        .take(180)
                        .collect::<String>();
                    let warning = format!("Source wording review: “{excerpt}” uses {word} without matching wording in the cited source. Use a verified quote or label advice; review the claim's scope.");
                    if !issues.contains(&warning) {
                        issues.push(warning);
                    }
                    if issues.len() == 8 {
                        return issues;
                    }
                }
            }
        }
        issues
    }
}
