//! Host resolution and review of quotations in the generated narrative.
use super::*;
use regex::Regex;
use std::sync::OnceLock;

#[derive(Serialize)]
pub(super) struct Requirement {
    id: String,
    topic: String,
}

#[derive(Clone, Serialize, Deserialize, schemars::JsonSchema)]
pub(super) struct CoverageAnswer {
    pub requirement_id: String,
    pub status: String,
    pub answer: String,
    #[serde(default)]
    pub evidence_ids: Vec<String>,
}

fn cover_start(text: &str) -> Option<usize> {
    let lower = text.to_ascii_lowercase();
    lower.match_indices("cover ").find_map(|(index, _)| {
        (index == 0 || !lower[..index].chars().last().unwrap().is_alphanumeric())
            .then_some(index + 6)
    })
}
fn focus_terms(text: &str) -> Vec<String> {
    passage_terms(text)
        .into_iter()
        .filter(|term| {
            !matches!(
                term.as_str(),
                "research"
                    | "explain"
                    | "describe"
                    | "compare"
                    | "review"
                    | "reviews"
                    | "sources"
                    | "source"
                    | "project"
                    | "provide"
                    | "give"
                    | "current"
                    | "authoritative"
                    | "primary"
                    | "requested"
                    | "information"
                    | "details"
                    | "cover"
                    | "study"
            )
        })
        .collect()
}
fn attached_to_focus(inquiry: &str, owner: &str) -> bool {
    let Some(after_cover) = cover_start(owner) else {
        return false;
    };
    let prefix = owner[..after_cover - 6].trim_end_matches(|character: char| {
        character.is_whitespace() || matches!(character, '.' | '?' | '!' | ':' | ';')
    });
    let boundary = prefix
        .char_indices()
        .rev()
        .find_map(|(index, character)| {
            (matches!(character, ';' | '\n' | '?' | '!')
                || (character == '.'
                    && prefix[index + 1..]
                        .chars()
                        .next()
                        .is_some_and(char::is_whitespace)))
            .then_some(index + character.len_utf8())
        })
        .unwrap_or(0);
    let anchors = focus_terms(inquiry);
    let context = focus_terms(&prefix[boundary..]);
    let shared = anchors.iter().filter(|term| context.contains(term)).count();
    shared >= 2 || (anchors.len() == 1 && shared == 1)
}

// This is deliberately a bounded explicit-list recognizer, not general intent analysis.
fn cover_topics(text: &str) -> Vec<String> {
    let start = cover_start(text);
    let Some(start) = start else {
        return vec![];
    };
    let tail = &text[start..];
    let end = tail
        .char_indices()
        .find_map(|(index, character)| {
            (character == '\n'
                || (matches!(character, '.' | '?' | '!')
                    && tail[index + character.len_utf8()..]
                        .chars()
                        .next()
                        .is_none_or(char::is_whitespace)))
            .then_some(index)
        })
        .unwrap_or(tail.len());
    let mut seen = std::collections::BTreeSet::new();
    tail[..end]
        .replace(" and ", ",")
        .split(',')
        .map(str::trim)
        .map(|topic| topic.strip_prefix("and ").unwrap_or(topic).trim())
        .filter(|topic| !topic.is_empty() && topic.chars().count() <= 300)
        .filter(|topic| seen.insert(topic.to_ascii_lowercase()))
        .take(8)
        .map(str::to_string)
        .collect()
}

pub(super) fn requirements(inquiry: &str, owner_request: Option<&str>) -> Vec<Requirement> {
    let mut topics = cover_topics(inquiry);
    if let Some(owner) = owner_request {
        let mut owner_topics = cover_topics(owner);
        if !attached_to_focus(inquiry, owner) {
            let anchors = focus_terms(inquiry);
            owner_topics
                .retain(|topic| focus_terms(topic).iter().any(|term| anchors.contains(term)));
        }
        // A model's focused query cannot replace a related explicit owner list.
        if !owner_topics.is_empty() {
            topics = owner_topics;
        }
    }
    topics
        .into_iter()
        .enumerate()
        .map(|(index, topic)| Requirement {
            id: format!("r{}", index + 1),
            topic,
        })
        .collect()
}

pub(super) fn requirements_prompt(requirements: &[Requirement]) -> String {
    serde_json::to_string(requirements).unwrap_or_default()
}

pub(super) fn constrain_schema(
    schema: &mut serde_json::Value,
    requirements: &[Requirement],
    references: &[QuoteReference<'_>],
) {
    if requirements.is_empty() {
        return;
    }
    schema["properties"]["synthesis"]["description"] = serde_json::json!("The complete source-grounded main narrative, answering each supplied requirement in the selected template. Explain requested use, meaning, conditions and limits here; coverage entries index these answers and cannot replace them.");
    let ids = requirements
        .iter()
        .map(|requirement| requirement.id.as_str())
        .collect::<Vec<_>>();
    let mut evidence = serde_json::json!({"type":"array","items":{"type":"string"}});
    if references.is_empty() {
        evidence["maxItems"] = serde_json::json!(0);
    } else {
        evidence["items"]["enum"] = serde_json::json!(references
            .iter()
            .map(|reference| reference.id.as_str())
            .collect::<Vec<_>>());
    }
    schema["properties"]["coverage"] = serde_json::json!({"type":"array","minItems":ids.len(),"maxItems":ids.len(),"items":{"type":"object","additionalProperties":false,"required":["requirement_id","status","answer","evidence_ids"],"properties":{"requirement_id":{"type":"string","enum":ids},"status":{"type":"string","enum":["addressed","missing"]},"answer":{"type":"string","minLength":1},"evidence_ids":evidence}}});
    let required = schema
        .as_object_mut()
        .unwrap()
        .entry("required")
        .or_insert_with(|| serde_json::json!([]))
        .as_array_mut()
        .unwrap();
    if !required.iter().any(|field| field == "coverage") {
        required.push(serde_json::json!("coverage"));
    }
}

pub(super) fn validate_coverage(
    answers: &[CoverageAnswer],
    requirements: &[Requirement],
    references: &[QuoteReference<'_>],
) -> Result<(), String> {
    if requirements.is_empty() {
        return Ok(());
    }
    if answers.len() != requirements.len() {
        return Err("The revision omitted or added coverage-report entries.".into());
    }
    for requirement in requirements {
        let matching = answers
            .iter()
            .filter(|answer| answer.requirement_id == requirement.id)
            .collect::<Vec<_>>();
        if matching.len() != 1 {
            return Err(
                "The revision returned missing, duplicate or unknown coverage identities.".into(),
            );
        }
        let answer = matching[0];
        if !matches!(answer.status.as_str(), "addressed" | "missing")
            || answer.answer.trim().is_empty()
            || (answer.status == "addressed" && answer.evidence_ids.is_empty())
            || answer
                .evidence_ids
                .iter()
                .any(|id| !references.iter().any(|reference| reference.id == *id))
        {
            return Err("The revision's coverage entry lacks a valid status, explanation or supplied evidence identity.".into());
        }
    }
    Ok(())
}

pub(super) struct QuoteReference<'a> {
    id: String,
    quote: &'a str,
    source: usize,
}

pub(super) fn catalog<'a>(
    documents: &[ScrapedWebDocument],
    findings: &'a [WebResearchFinding],
) -> Vec<QuoteReference<'a>> {
    findings
        .iter()
        .enumerate()
        .filter_map(|(index, finding)| {
            let source = documents
                .iter()
                .position(|document| document.url == finding.source_url)?;
            let document = &documents[source];
            let (start, end) = finding.quote_start.zip(finding.quote_end)?;
            if document.content_md.get(start..end) != Some(finding.quote.as_str()) {
                return None;
            }
            let verified = VerifiedQuote::verify_exact(
                &document.content_md,
                &vault::compute_content_hash(&document.content_md),
                &finding.quote,
            )
            .ok()?;
            (verified.start == start && verified.end == end).then(|| QuoteReference {
                id: format!("q{}", index + 1),
                quote: &finding.quote,
                source: source + 1,
            })
        })
        .collect()
}

pub(super) fn prompt(references: &[QuoteReference<'_>]) -> String {
    serde_json::to_string(&references.iter().map(|reference|serde_json::json!({"quote_id":reference.id,"finding_number":reference.id.trim_start_matches('q'),"source_number":reference.source})).collect::<Vec<_>>()).unwrap_or_default()
}

fn placeholder_regex() -> &'static Regex {
    static REGEX: OnceLock<Regex> = OnceLock::new();
    REGEX.get_or_init(|| {
        Regex::new(r"\{\{quote:([A-Za-z0-9_-]{1,32})\}\}|\[\[quote:([A-Za-z0-9_-]{1,32})\]\]")
            .unwrap()
    })
}

fn quoted_regex() -> &'static Regex {
    static REGEX: OnceLock<Regex> = OnceLock::new();
    REGEX.get_or_init(|| Regex::new(r#""([^"]*)"|“([^”]*)”"#).unwrap())
}

fn citation_regex() -> &'static Regex {
    static REGEX: OnceLock<Regex> = OnceLock::new();
    REGEX.get_or_init(|| Regex::new(r"\[Source ([1-9][0-9]*)\]").unwrap())
}

fn retyped_quote_count(text: &str, documents: &[ScrapedWebDocument]) -> usize {
    if documents.is_empty() {
        return 0;
    }
    quoted_regex()
        .captures_iter(text)
        .take(128)
        .filter(|capture| {
            let quote = capture.get(1).or_else(|| capture.get(2)).unwrap().as_str();
            if !(24..=2000).contains(&quote.chars().take(2001).count())
                || quote.split_whitespace().count() < 4
            {
                return false;
            }
            let matched = capture.get(0).unwrap();
            let start = text[..matched.start()]
                .rfind("\n\n")
                .map(|start| start + 2)
                .unwrap_or(0);
            let end = text[matched.end()..]
                .find("\n\n")
                .map(|end| matched.end() + end)
                .unwrap_or(text.len());
            let source_numbers = citation_regex()
                .captures_iter(&text[start..end])
                .filter_map(|capture| capture[1].parse::<usize>().ok())
                .collect::<Vec<_>>();
            !documents.iter().enumerate().any(|(index, document)| {
                (source_numbers.is_empty() || source_numbers.contains(&(index + 1)))
                    && document.content_md.contains(quote)
                    && VerifiedQuote::verify_exact(
                        &document.content_md,
                        &vault::compute_content_hash(&document.content_md),
                        quote,
                    )
                    .is_ok()
            })
        })
        .count()
}

pub(super) fn render(
    text: &str,
    references: &[QuoteReference<'_>],
    warnings: &mut Vec<String>,
) -> String {
    let rendered = placeholder_regex().replace_all(text, |capture: &regex::Captures<'_>| {
        let id=capture.get(1).or_else(||capture.get(2)).unwrap().as_str();
        if let Some(reference) = references.iter().find(|reference|reference.id == id) {
            let quote = reference.quote.split('\n').map(|line|format!("> {line}")).collect::<Vec<_>>().join("\n");
            format!("\n\n{quote}\n\n[Source {}]\n\n",reference.source)
        } else {
            warnings.push(format!("Unresolved source quote reference {} was retained in the draft. Review it before accepting.",id));
            capture[0].to_string()
        }
    }).into_owned();
    if (rendered.contains("{{quote:") || rendered.contains("[[quote:"))
        && !warnings
            .iter()
            .any(|warning| warning.starts_with("Unresolved source quote"))
    {
        warnings.push("An unsupported source quote reference was retained in the draft. Review it before accepting.".into());
    }
    rendered
}

pub(super) fn wording_issues(
    output: &ResearchSynthesisOutput,
    documents: &[ScrapedWebDocument],
    references: &[QuoteReference<'_>],
) -> Vec<String> {
    let evidence = super::wording_review::Evidence::new(documents);
    let mut issues = evidence.issues(&output.synthesis, &[]);
    for answer in output.coverage.iter().take(16) {
        let sources = answer
            .evidence_ids
            .iter()
            .filter_map(|id| {
                references
                    .iter()
                    .find(|reference| reference.id == *id)
                    .map(|reference| reference.source)
            })
            .collect::<Vec<_>>();
        issues.extend(evidence.issues(&answer.answer, &sources));
    }
    for note in output.contradictions_and_evolution.iter().take(16) {
        issues.extend(evidence.issues(note, &[]));
    }
    issues.sort();
    issues.dedup();
    issues.truncate(8);
    issues
}

pub(super) fn apply(
    output: &mut ResearchSynthesisOutput,
    documents: &[ScrapedWebDocument],
    references: &[QuoteReference<'_>],
    requirements: &[Requirement],
) {
    for warning in wording_issues(output, documents, references) {
        if !output.review_warnings.contains(&warning) {
            output.review_warnings.push(warning);
        }
    }
    output.template_basis = output.synthesis.clone();
    let retyped = retyped_quote_count(&output.synthesis, documents)
        + output
            .coverage
            .iter()
            .take(16)
            .map(|answer| retyped_quote_count(&answer.answer, documents))
            .sum::<usize>()
        + output
            .contradictions_and_evolution
            .iter()
            .chain(&output.open_questions)
            .map(|text| retyped_quote_count(text, documents))
            .sum::<usize>();
    if retyped > 0 {
        output.review_warnings.push(format!("Draft quotation review: {retyped} quoted passage(s) were not found verbatim in the cited supplied source text. The original model wording was retained; use host-resolved quote references or review these passages before accepting."));
    }
    output.synthesis = render(&output.synthesis, references, &mut output.review_warnings);
    for text in output
        .contradictions_and_evolution
        .iter_mut()
        .chain(&mut output.open_questions)
    {
        *text = render(text, references, &mut output.review_warnings);
    }
    if requirements.is_empty() {
        return;
    }
    output.synthesis.push_str("\n\n## Requested coverage\n\n_Model-reported coverage; review answers and citations before accepting._\n\n");
    for requirement in requirements {
        let answers = output
            .coverage
            .iter()
            .filter(|answer| answer.requirement_id == requirement.id)
            .take(16)
            .collect::<Vec<_>>();
        let valid = answers.len() == 1
            && answers[0].status == "addressed"
            && !answers[0].answer.trim().is_empty()
            && !answers[0].evidence_ids.is_empty()
            && answers[0]
                .evidence_ids
                .iter()
                .all(|id| references.iter().any(|reference| reference.id == *id));
        let label = requirement
            .topic
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        output.synthesis.push_str(&format!("### {label}\n\n"));
        if !valid {
            output.review_warnings.push(format!("Coverage gap: {} — no single complete coverage-report entry with known evidence references was supplied for this explicit requirement. The draft and any model answer were retained for review.",requirement.topic));
        }
        if answers.is_empty() || answers.iter().all(|answer| answer.answer.trim().is_empty()) {
            output.synthesis.push_str("No structured coverage answer was supplied; review the narrative for this requirement.\n\n");
        } else {
            if !valid {
                output.synthesis.push_str(
                    "_Needs review; the model's coverage-report entry is incomplete or has unknown evidence references._\n\n",
                );
            }
            for answer in answers {
                output.synthesis.push_str(&render(
                    &answer.answer,
                    references,
                    &mut output.review_warnings,
                ));
                let sources = answer
                    .evidence_ids
                    .iter()
                    .filter_map(|id| {
                        references
                            .iter()
                            .find(|reference| reference.id == *id)
                            .map(|reference| reference.source)
                    })
                    .collect::<std::collections::BTreeSet<_>>();
                for source in sources {
                    output.synthesis.push_str(&format!(" [Source {source}]"));
                }
                output.synthesis.push_str("\n\n");
            }
        }
    }
    let extra = output
        .coverage
        .iter()
        .filter(|answer| {
            !requirements
                .iter()
                .any(|requirement| requirement.id == answer.requirement_id)
        })
        .count();
    if extra > 0 {
        output.review_warnings.push(format!("The model returned {extra} coverage entry or entries outside the explicit requested list; they do not establish requested coverage."));
    }
}
