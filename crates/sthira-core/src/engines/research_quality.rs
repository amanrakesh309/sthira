use std::collections::HashMap;

/// Report selected-template headings absent from the model's own synthesis.
///
/// This checks heading occurrences, levels and visible text, not section order,
/// evidence support or the quality of the prose. The caller must exclude any
/// host-appended sections and account for any host-provided title separately.
/// It scans one heading line at a time; retained counts are limited to headings
/// from the frozen, domain-bounded template.
pub(crate) fn missing_template_headings(
    skeleton: &str,
    actual_synthesis: &str,
    title: &str,
) -> Vec<String> {
    let mut required = Vec::new();
    visit_headings(skeleton, |level, text| {
        let rendered = text
            .replace("{{title}}", title.trim())
            .replace("{Title}", title.trim());
        required.push((level, visible_text(&rendered)));
    });
    let mut available = HashMap::new();
    for heading in &required {
        available.entry(heading.clone()).or_insert(0usize);
    }
    visit_headings(actual_synthesis, |level, text| {
        if let Some(count) = available.get_mut(&(level, visible_text(text))) {
            *count += 1;
        }
    });
    required
        .into_iter()
        .filter_map(|heading| {
            let count = available.get_mut(&heading)?;
            if *count > 0 {
                *count -= 1;
                None
            } else {
                Some(format!("{} {}", "#".repeat(heading.0), heading.1))
            }
        })
        .collect()
}

fn visit_headings(markdown: &str, mut visit: impl FnMut(usize, &str)) {
    let mut fence = None;
    let mut previous = None;
    for line in markdown.lines() {
        let spaces = line.bytes().take_while(|byte| *byte == b' ').count();
        let top_level = spaces <= 3 && !line.starts_with('\t');
        let text = line[spaces..].trim_end();
        if let Some((marker, length)) = fence {
            if top_level {
                let run = text.bytes().take_while(|byte| *byte == marker).count();
                if run >= length && text[run..].trim().is_empty() {
                    fence = None;
                }
            }
            continue;
        }
        if !top_level || text.is_empty() || text.starts_with('>') {
            previous = None;
            continue;
        }
        let marker = text.as_bytes()[0];
        if matches!(marker, b'`' | b'~') {
            let run = text.bytes().take_while(|byte| *byte == marker).count();
            if run >= 3 && (marker != b'`' || !text[run..].contains('`')) {
                fence = Some((marker, run));
                previous = None;
                continue;
            }
        }
        let level = text.bytes().take_while(|byte| *byte == b'#').count();
        if (1..=6).contains(&level)
            && text[level..]
                .chars()
                .next()
                .is_none_or(|ch| ch == ' ' || ch == '\t')
        {
            let heading = text[level..].trim();
            let without_hashes = heading.trim_end_matches('#');
            let heading = if without_hashes.is_empty() || without_hashes.ends_with([' ', '\t']) {
                without_hashes.trim_end()
            } else {
                heading
            };
            visit(level, heading);
            previous = None;
        } else if matches!(marker, b'=' | b'-') && text.bytes().all(|byte| byte == marker) {
            if let Some(heading) = previous.take() {
                visit(if marker == b'=' { 1 } else { 2 }, heading);
            }
        } else {
            // Only a standalone, top-level text line can supply a Setext label.
            previous = (!text.starts_with(['#', '-', '*', '+'])
                && !text.starts_with(|ch: char| ch.is_ascii_digit()))
            .then_some(text);
        }
    }
}

fn visible_text(markdown: &str) -> String {
    let mut output = String::new();
    let mut remaining = markdown;
    while !remaining.is_empty() {
        let ch = remaining.chars().next().unwrap();
        remaining = &remaining[ch.len_utf8()..];
        if ch == '\\' {
            if let Some(escaped) = remaining.chars().next().filter(char::is_ascii_punctuation) {
                output.push(escaped);
                remaining = &remaining[escaped.len_utf8()..];
                continue;
            }
        }
        if ch == '[' {
            if let Some(label_end) = remaining.find("](") {
                let destination = &remaining[label_end + 2..];
                if let Some(destination_end) = destination.find(')') {
                    output.push_str(&remaining[..label_end]);
                    remaining = &destination[destination_end + 1..];
                    continue;
                }
            }
        }
        if matches!(ch, '*' | '_' | '`') {
            let run = 1 + remaining.chars().take_while(|next| *next == ch).count();
            let delimiter = ch.to_string().repeat(run);
            let rest = &remaining[run - 1..];
            if ch == '_'
                && output.chars().last().is_some_and(char::is_alphanumeric)
                && rest.chars().next().is_some_and(char::is_alphanumeric)
            {
                output.push_str(&delimiter);
                remaining = rest;
                continue;
            }
            if let Some(end) = rest.find(&delimiter) {
                output.push_str(&rest[..end]);
                remaining = &rest[end + delimiter.len()..];
                continue;
            }
        }
        output.push(ch);
    }
    output.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::missing_template_headings;

    #[test]
    fn reports_missing_custom_headings_in_frozen_template_order() {
        let skeleton =
            "# {{title}}\n\n## Borrowed moonlight\n\n### 731 / Hold-Window?\n\n## Sources";
        let synthesis = "# A narrow inquiry\n\n## Sources\n\nSome evidence.";
        assert_eq!(
            missing_template_headings(skeleton, synthesis, "A narrow inquiry"),
            ["## Borrowed moonlight", "### 731 / Hold-Window?"]
        );
    }

    #[test]
    fn requires_heading_level_and_an_actual_markdown_heading() {
        let skeleton = "## Findings\n\n### Limits\n\n## Case matters";
        let synthesis = "Findings appear in prose.\n\n## Limits\n\n## case matters";
        assert_eq!(
            missing_template_headings(skeleton, synthesis, "Inquiry"),
            ["## Findings", "### Limits", "## Case matters"]
        );
    }

    #[test]
    fn substitutes_only_the_supported_title_placeholders() {
        let skeleton = "# {{title}}\n\n## {Title}\n\n### {unknown}";
        let synthesis = "# 鳥 & stars\n\n## 鳥 & stars\n\n### {unknown}";
        assert!(missing_template_headings(skeleton, synthesis, "鳥 & stars").is_empty());
        assert_eq!(
            missing_template_headings(skeleton, "# {{title}}\n\n## {Title}", "鳥 & stars"),
            ["# 鳥 & stars", "## 鳥 & stars", "### {unknown}"]
        );
    }

    #[test]
    fn ignores_fenced_heading_examples_on_both_sides() {
        let skeleton = "## Required\n\n````markdown\n## Literal\n```\n## Still literal\n````\n\n~~~\n## Tilde literal\n~~~~\n\n## After examples";
        let synthesis = "```markdown\n## Required\n```\n\n## After examples";
        assert_eq!(
            missing_template_headings(skeleton, synthesis, "Inquiry"),
            ["## Required"]
        );
    }

    #[test]
    fn counts_duplicate_headings_without_treating_reordering_as_absence() {
        let skeleton = "## Repeated\n\n## Elsewhere\n\n## Repeated\n\n## Repeated";
        let synthesis = "## Elsewhere\n\n## Repeated\n\n## Repeated";
        assert_eq!(
            missing_template_headings(skeleton, synthesis, "Inquiry"),
            ["## Repeated"]
        );
        assert!(missing_template_headings(
            "## First\n\n## Second",
            "## Second\n\n## First",
            "Inquiry"
        )
        .is_empty());
    }

    #[test]
    fn accepts_equivalent_visible_heading_text_and_setext_levels() {
        let skeleton = "# A **careful** inquiry\n\n## [Evidence](https://example.test) and `limits`\n\n### A   quiet\tquestion ###";
        let synthesis =
            "A careful inquiry\n===\n\nEvidence and limits\n---\n\n   ### A quiet question";
        assert!(missing_template_headings(skeleton, synthesis, "Inquiry").is_empty());
    }

    #[test]
    fn excludes_indented_code_quotes_and_invalid_atx_markers() {
        let skeleton =
            "    ## Code\n\t## More code\n> ## Quoted\n####### Too deep\n##No space\n\n## Required";
        assert_eq!(
            missing_template_headings(skeleton, "    ## Required", "Inquiry"),
            ["## Required"]
        );
    }

    #[test]
    fn plain_or_empty_structures_add_no_heading_requirements() {
        for skeleton in ["", "Write a useful answer.", "```\n## Example\n```"] {
            assert!(missing_template_headings(skeleton, "", "Inquiry").is_empty());
        }
    }

    #[test]
    fn preserves_literal_underscores_inside_custom_heading_words() {
        assert_eq!(
            missing_template_headings(
                "## one_two_three\n\n## alpha__beta__gamma",
                "## onetwothree\n\n## alphabetagamma",
                "Inquiry"
            ),
            ["## one_two_three", "## alpha__beta__gamma"]
        );
    }
}
