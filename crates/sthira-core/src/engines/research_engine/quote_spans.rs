//! Host-owned verbatim source spans. IDs bind raw document bytes and paragraph bounds.
use super::*;
use sha2::{Digest, Sha256};

#[derive(Serialize)]
pub(super) struct SourceSpan<'a> {
    pub id: String,
    pub text: &'a str,
    pub source_context: Option<String>,
}

fn raw_digest(document: &ScrapedWebDocument) -> String {
    format!("{:x}", Sha256::digest(document.content_md.as_bytes()))
}

fn span_id(digest: &str, start: usize, end: usize) -> String {
    format!("q:{digest}:{start}:{end}")
}

pub(super) fn resolve(document: &ScrapedWebDocument, id: &str) -> Option<VerifiedQuote> {
    let mut parts = id.split(':');
    if parts.next()? != "q" || parts.next()? != raw_digest(document) {
        return None;
    }
    let start: usize = parts.next()?.parse().ok()?;
    let end: usize = parts.next()?.parse().ok()?;
    if parts.next().is_some() || end <= start || end.saturating_sub(start) > 24_000 {
        return None;
    }
    let text = document.content_md.get(start..end)?;
    let paragraph = passage_paragraphs(&document.content_md)
        .into_iter()
        .any(|paragraph| {
            let offset = paragraph.as_ptr() as usize - document.content_md.as_ptr() as usize;
            offset == start && offset + paragraph.len() == end
        });
    if !paragraph || !substantive_quote(&document.title, text) {
        return None;
    }
    let verified = VerifiedQuote::verify_exact(
        &document.content_md,
        &vault::compute_content_hash(&document.content_md),
        text,
    )
    .ok()?;
    (verified.start == start && verified.end == end).then_some(verified)
}

pub(super) fn context(document: &ScrapedWebDocument, offset: usize) -> Option<String> {
    passage_paragraphs(&document.content_md)
        .into_iter()
        .take_while(|paragraph| {
            (paragraph.as_ptr() as usize - document.content_md.as_ptr() as usize) < offset
        })
        .filter(|paragraph| {
            is_document_section_heading(paragraph) && paragraph.chars().count() <= 240
        })
        .last()
        .map(str::to_owned)
}

// Prefer the actual numbered section over a paragraph merely citing it.
// This recognizes explicit dotted identifiers, not arbitrary subject intent.
pub(super) fn requested_section(terms: &[String], heading: Option<&str>) -> bool {
    let Some(heading) = heading else {
        return false;
    };
    let number = heading
        .trim()
        .trim_start_matches('#')
        .split_whitespace()
        .next()
        .unwrap_or("")
        .trim_end_matches('.');
    number.contains('.')
        && number
            .bytes()
            .all(|byte| byte.is_ascii_digit() || byte == b'.')
        && terms.iter().any(|term| term == number)
}

pub(super) fn candidates<'a>(
    document: &'a ScrapedWebDocument,
    inquiry: &str,
    budget: usize,
) -> Vec<SourceSpan<'a>> {
    let terms = passage_terms(inquiry);
    let digest = raw_digest(document);
    let hash = vault::compute_content_hash(&document.content_md);
    let mut listing = false;
    let mut ranked = Vec::new();
    for (index, text) in passage_paragraphs(&document.content_md)
        .into_iter()
        .enumerate()
    {
        if is_document_section_heading(text) || is_reference_listing_heading(text) {
            listing = is_reference_listing_heading(text);
        }
        if !substantive_quote(&document.title, text)
            || text.chars().count() > budget.saturating_sub(120)
        {
            continue;
        }
        let offset = text.as_ptr() as usize - document.content_md.as_ptr() as usize;
        let source_context = context(document, offset);
        let score = passage_score(&terms, text)
            + source_context
                .as_deref()
                .map_or(0, |heading| passage_score(&terms, heading));
        // Grammar/index repetitions are not a substitute for the prose explaining a rule.
        let prose = is_explanatory_prose(text);
        ranked.push((
            listing,
            !requested_section(&terms, source_context.as_deref()),
            !prose,
            std::cmp::Reverse(score),
            index,
            text,
        ));
    }
    ranked.sort_by_key(|a| (a.0, a.1, a.2, a.3, a.4));
    let mut used = 0;
    let mut spans = Vec::new();
    for (_, _, _, _, _, text) in ranked.into_iter().take(24) {
        if spans.len() >= 8 {
            break;
        }
        let start = text.as_ptr() as usize - document.content_md.as_ptr() as usize;
        let end = start + text.len();
        let id = span_id(&digest, start, end);
        let source_context = context(document, start);
        let cost =
            text.chars().count() + id.len() + 30 + source_context.as_deref().map_or(0, str::len);
        if used + cost > budget {
            continue;
        }
        if !VerifiedQuote::verify_exact(&document.content_md, &hash, text)
            .is_ok_and(|quote| quote.start == start && quote.end == end)
        {
            continue;
        }
        used += cost;
        spans.push(SourceSpan {
            id,
            text,
            source_context,
        });
    }
    spans
}

#[cfg(test)]
mod scope_tests {
    use super::*;
    #[test]
    fn quotation_retains_source_section_in_extraction_and_synthesis_context() {
        let quote="If the condition is temporary, the server should indicate when the client may try again.";
        let doc=ScrapedWebDocument {url:"https://example.test/protocol.txt".into(),title:"Protocol".into(),content_md:format!("10.2.3. Retry-After\n\nThe field value indicates how long to wait after receiving the response.\n\n15.5.14. Content Too Large\n\n{quote}"),published_date:None,fetched_at:None,from_cache:false};
        let (findings, warning) = collect_model_findings(
            &doc,
            &serde_json::json!({"findings":[{"statement":quote,"exact_quote":quote}]}).to_string(),
        );
        assert!(warning.is_none());
        assert_eq!(findings.len(), 1);
        assert_eq!(
            serde_json::to_value(&findings[0]).unwrap()["source_context"],
            "15.5.14. Content Too Large"
        );
        assert!(
            format_numbered_findings(std::slice::from_ref(&doc), &findings)
                .contains("15.5.14. Content Too Large")
        );
        assert!(
            serde_json::to_string(&candidates(&doc, "retry after", 6000))
                .unwrap()
                .contains("15.5.14. Content Too Large")
        );
    }
    #[test]
    fn alternate_quote_delimiters_still_resolve_only_verified_host_ids() {
        let quote="A verified source paragraph remains unchanged when the renderer inserts its exact source bytes.";
        let doc = ScrapedWebDocument {
            url: "https://example.test/source".into(),
            title: "Source".into(),
            content_md: quote.into(),
            published_date: None,
            fetched_at: None,
            from_cache: false,
        };
        let (findings,_)=collect_model_findings(&doc,&serde_json::json!({"findings":[{"statement":"A verified paragraph.","exact_quote":quote}]}).to_string());
        let references = synthesis_review::catalog(std::slice::from_ref(&doc), &findings);
        let mut warnings = vec![];
        let rendered = synthesis_review::render(
            "[[quote:q1]] [[quote:invented]]",
            &references,
            &mut warnings,
        );
        assert!(rendered.contains(quote));
        assert!(rendered.contains("[Source 1]"));
        assert!(rendered.contains("[[quote:invented]]"));
        assert_eq!(warnings.len(), 1);
    }
}
