//! Bounded publication lookup identity and quote-coverage metadata.
//! A title/URL identifier match never establishes primary-source authority or entailment.
use super::research_engine::{ResearchSource, WebResearchFinding};
use regex::Regex;
use std::{collections::HashSet, ops::Range, sync::LazyLock};

const MAX_QUERY_COUNT: usize = 3;
const MAX_COVERAGE_DETAILS: usize = 16;

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
enum Publication {
    Rfc(String),
    Doi(String),
    Arxiv(String),
}
impl Publication {
    fn query(&self) -> String {
        match self {
            Self::Rfc(id) => format!("RFC {id}"),
            Self::Doi(id) => format!("DOI {id}"),
            Self::Arxiv(id) => format!("arXiv:{id}"),
        }
    }
    fn matches(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Arxiv(requested), Self::Arxiv(found)) => {
                let versioned = requested.rsplit_once('v').is_some_and(|(_, version)| {
                    !version.is_empty() && version.bytes().all(|byte| byte.is_ascii_digit())
                });
                requested == found
                    || !versioned
                        && found
                            .rsplit_once('v')
                            .map_or(found.as_str(), |(base, _)| base)
                            == requested
            }
            _ => self == other,
        }
    }
}
struct Mention {
    publication: Publication,
    range: Range<usize>,
}

fn valid_identifier_end(text: &str, end: usize) -> bool {
    let mut next = text[end..].chars();
    match next.next() {
        Some(character) if character.is_alphanumeric() || character == '_' => false,
        Some('.') => !next
            .next()
            .is_some_and(|character| character.is_ascii_digit()),
        _ => true,
    }
}
fn trim_doi(text: &str) -> &str {
    let mut trimmed = text.trim_end_matches(['.', ',', ';', ':', '!', '?']);
    for (open, close) in [('(', ')'), ('[', ']'), ('{', '}')] {
        while trimmed.ends_with(close)
            && trimmed
                .chars()
                .filter(|character| *character == close)
                .count()
                > trimmed
                    .chars()
                    .filter(|character| *character == open)
                    .count()
        {
            trimmed = &trimmed[..trimmed.len() - close.len_utf8()];
        }
    }
    trimmed
}
fn mentions(text: &str) -> Vec<Mention> {
    static RFC: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)\brfc[\s:-]*([0-9]{1,6})\b").unwrap());
    static DOI: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?i)(?:\bdoi\s*:?\s*)?(10\.[0-9]{4,9}\s*/\s*[^\s<>\"']+)"#).unwrap()
    });
    static ARXIV: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)(?:\barxiv\s*:?\s*|/(?:abs|pdf)/)((?:[0-9]{4}\.[0-9]{4,5}|[a-z][a-z.-]*/[0-9]{7})(?:v[0-9]+)?)").unwrap()
    });
    let mut found = Vec::new();
    for captures in RFC.captures_iter(text) {
        let whole = captures.get(0).unwrap();
        let id = captures.get(1).unwrap();
        if valid_identifier_end(text, id.end()) {
            if let Ok(number) = id.as_str().parse::<u32>() {
                found.push(Mention {
                    publication: Publication::Rfc(number.to_string()),
                    range: whole.range(),
                });
            }
        }
    }
    for captures in DOI.captures_iter(text) {
        let whole = captures.get(0).unwrap();
        if text[..whole.start()]
            .chars()
            .next_back()
            .is_some_and(|character| character.is_alphanumeric() || character == '_')
        {
            continue;
        }
        let id = captures.get(1).unwrap();
        let trimmed = trim_doi(id.as_str());
        let canonical = trimmed
            .split_whitespace()
            .collect::<String>()
            .to_lowercase();
        if canonical
            .split_once('/')
            .is_some_and(|(_, suffix)| !suffix.is_empty())
        {
            found.push(Mention {
                publication: Publication::Doi(canonical),
                range: whole.start()..id.start() + trimmed.len(),
            });
        }
    }
    for captures in ARXIV.captures_iter(text) {
        let whole = captures.get(0).unwrap();
        let id = captures.get(1).unwrap();
        if valid_identifier_end(text, id.end()) {
            found.push(Mention {
                publication: Publication::Arxiv(id.as_str().to_lowercase()),
                range: whole.range(),
            });
        }
    }
    found.sort_by_key(|mention| mention.range.start);
    found
}

fn exclusion_before(prefix: &str) -> bool {
    static NEGATIVE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)\b(?:do\s+not|don't|never|not|without|avoid|exclude|excluding|except|rather\s+than)\s+(?:(?:use|using|include|including|cite|citing|read|consult|refer\s+to|look\s+up)\s+)?(?:the\s+)?$").unwrap()
    });
    static DOUBLE_NEGATIVE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)\b(?:do\s+not|don't|never|without|avoid)\s+exclud(?:e|ing)\s+$").unwrap()
    });
    !DOUBLE_NEGATIVE.is_match(prefix) && NEGATIVE.is_match(prefix)
}
fn requests(inquiry: &str) -> (Vec<Publication>, HashSet<Publication>) {
    static CONNECTOR: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)^\s*,?\s*(?:(?:and|or)\s*)?$").unwrap());
    let found = mentions(inquiry);
    let mut requested = Vec::new();
    let mut excluded = HashSet::new();
    let mut previous: Option<(&Mention, bool)> = None;
    for mention in &found {
        let negative = exclusion_before(&inquiry[..mention.range.start])
            || previous.is_some_and(|(previous, negative)| {
                negative && CONNECTOR.is_match(&inquiry[previous.range.end..mention.range.start])
            });
        if negative {
            excluded.insert(mention.publication.clone());
        } else if !requested.contains(&mention.publication) {
            requested.push(mention.publication.clone());
        }
        previous = Some((mention, negative));
    }
    requested.retain(|publication| {
        !excluded
            .iter()
            .any(|excluded| excluded.matches(publication))
    });
    (requested, excluded)
}
fn query_key(query: &str) -> String {
    query
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Put inquiry-supplied identifiers first; never turn model-invented identifiers
/// into requirements. Replacements of section/keyword variants are canonicalization.
/// Skips count omitted raw proposals plus newly inserted required lookups that did
/// not fit, without double-counting required lookups already represented in a proposal.
pub(crate) fn prioritize_publication_queries(
    inquiry: &str,
    proposed: Vec<String>,
    limit: usize,
) -> (Vec<String>, usize) {
    let original_count = proposed.len();
    let (requested, excluded) = requests(inquiry);
    let proposed = proposed
        .into_iter()
        .filter_map(|query| {
            let query = query.split_whitespace().collect::<Vec<_>>().join(" ");
            if query.is_empty() {
                return None;
            }
            let identifiers = mentions(&query);
            if identifiers.iter().any(|identifier| {
                excluded
                    .iter()
                    .any(|excluded| excluded.matches(&identifier.publication))
            }) {
                return None;
            }
            if requested.is_empty() {
                return Some(query);
            }
            if identifiers
                .iter()
                .any(|identifier| !requested.contains(&identifier.publication))
            {
                return None;
            }
            let mut distinct = Vec::new();
            for identifier in identifiers {
                if !distinct.contains(&identifier.publication) {
                    distinct.push(identifier.publication);
                }
            }
            if distinct.len() == 1 {
                Some(distinct[0].query())
            } else {
                Some(query)
            }
        })
        .collect::<Vec<_>>();
    let existing = proposed
        .iter()
        .map(|query| query_key(query))
        .collect::<HashSet<_>>();
    let inserted = requested
        .iter()
        .filter(|publication| !existing.contains(&query_key(&publication.query())))
        .count();
    let mut seen = HashSet::new();
    let queries = requested
        .iter()
        .map(Publication::query)
        .chain(proposed)
        .filter(|query| seen.insert(query_key(query)))
        .take(limit.min(MAX_QUERY_COUNT))
        .collect::<Vec<_>>();
    let skipped = original_count
        .saturating_add(inserted)
        .saturating_sub(queries.len());
    (queries, skipped)
}

/// Select a known publication candidate's text representation without adding a
/// network target from inquiry text. This does not establish source authority.
pub(crate) fn canonical_publication_url(candidate_url: &str) -> String {
    let unchanged = || candidate_url.to_owned();
    if candidate_url.contains('\\') || candidate_url.chars().any(char::is_whitespace) {
        return unchanged();
    }
    let Ok(mut url) = reqwest::Url::parse(candidate_url) else {
        return unchanged();
    };
    if !matches!(url.scheme(), "http" | "https")
        || !matches!(
            url.host_str(),
            Some("rfc-editor.org" | "www.rfc-editor.org")
        )
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return unchanged();
    }
    static RFC_PATH: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^/(?:info/rfc([0-9]{1,6})/?|rfc/rfc([0-9]{1,6})(?:\.html|\.txt|/)?)$").unwrap()
    });
    let Some(captures) = RFC_PATH.captures(url.path()) else {
        return unchanged();
    };
    let number = captures
        .get(1)
        .or_else(|| captures.get(2))
        .unwrap()
        .as_str()
        .parse::<u32>()
        .expect("bounded decimal publication identifier");
    url.set_path(&format!("/rfc/rfc{number}.txt"));
    url.to_string()
}

/// Reject only explicitly excluded, recognized publication metadata identities.
/// The complete document body is never scanned as a publication identity.
pub(crate) fn publication_source_allowed(inquiry: &str, title: &str, url: &str) -> bool {
    let (_, excluded) = requests(inquiry);
    if excluded.is_empty() {
        return true;
    }
    // A discussion's query/fragment or body can mention another publication;
    // only the same bounded title/resource-path identity used by coverage counts.
    let path = reqwest::Url::parse(url)
        .ok()
        .map(|url| url.path().to_owned())
        .unwrap_or_default();
    let identity = format!("{title}\n{path}");
    !mentions(&identity).iter().any(|found| {
        excluded
            .iter()
            .any(|excluded| excluded.matches(&found.publication))
    })
}

fn has_body_quote(source: &ResearchSource, finding: &WebResearchFinding) -> bool {
    let quote = finding.quote.trim();
    finding.source_url == source.url
        && !finding.statement.trim().is_empty()
        && quote.chars().count() >= 12
        && !quote.starts_with(['#', '['])
        && !quote.starts_with("http")
        && query_key(quote) != query_key(&source.title)
        && query_key(quote) != query_key(&finding.title)
        && finding
            .quote_start
            .zip(finding.quote_end)
            .is_some_and(|(start, end)| end > start && end - start == finding.quote.len())
}

/// This checks literal publication identity plus a caller-verified body quotation,
/// not whether a publisher is primary/authoritative or whether a statement is entailed.
/// The caller must first reject title/navigation/irrelevant findings against documents.
pub(crate) fn requested_source_gaps(
    inquiry: &str,
    sources: &[ResearchSource],
    findings: &[WebResearchFinding],
) -> Vec<String> {
    let (requested, _) = requests(inquiry);
    let mut gaps = Vec::new();
    for publication in requested.iter().take(MAX_COVERAGE_DETAILS) {
        let covered = sources.iter().any(|source| {
            // Query/fragment mentions in a discussion URL are not source identities.
            let path = reqwest::Url::parse(&source.url)
                .ok()
                .map(|url| url.path().to_string())
                .unwrap_or_default();
            let identity = format!("{}\n{path}", source.title);
            mentions(&identity)
                .iter()
                .any(|candidate| publication.matches(&candidate.publication))
                && findings
                    .iter()
                    .any(|finding| has_body_quote(source, finding))
        });
        if !covered {
            gaps.push(format!("Requested publication {}: matching source identity and a substantive verified quotation were not confirmed. A title or URL match alone does not establish primary-source authority.",publication.query()));
        }
    }
    if requested.len() > MAX_COVERAGE_DETAILS {
        gaps.push(format!("{} additional requested publication identifiers were not assessed within this bounded coverage check; their identity and quotation coverage remain unconfirmed.",requested.len()-MAX_COVERAGE_DETAILS));
    }
    gaps
}

#[cfg(test)]
mod tests {
    use super::*;
    fn proposed(queries: &[&str]) -> Vec<String> {
        queries.iter().map(|query| query.to_string()).collect()
    }
    fn source(title: &str, url: &str) -> ResearchSource {
        ResearchSource {
            index: 1,
            title: title.into(),
            url: url.into(),
            domain: "example.test".into(),
            favicon_url: String::new(),
        }
    }
    fn finding(source: &ResearchSource, quote: &str) -> WebResearchFinding {
        WebResearchFinding {
            statement: "A source-backed body observation.".into(),
            quote: quote.into(),
            source_context: None,
            source_url: source.url.clone(),
            domain: source.domain.clone(),
            title: source.title.clone(),
            favicon_url: String::new(),
            quote_start: Some(0),
            quote_end: Some(quote.len()),
            extraction_origin: None,
        }
    }
    const BODY: &str = "The prepared sample remains sealed until the measurement is complete.";

    #[test]
    fn publication_lookups_replace_model_section_variants_before_topical_queries() {
        let (queries, skipped) = prioritize_publication_queries(
            "Use RFC 731 section 4 and RFC 912 section 2.",
            proposed(&[
                "RFC731 section4 examples",
                "RFC 912 timing details",
                "bounded topic background",
            ]),
            3,
        );
        assert_eq!(
            queries,
            vec!["RFC 731", "RFC 912", "bounded topic background"]
        );
        assert_eq!(skipped, 0);
    }
    #[test]
    fn canonical_duplicates_preserve_topic_order_and_count_omitted_queries() {
        let (queries, skipped) = prioritize_publication_queries(
            "Compare RFC731 and RFC912.",
            proposed(&[
                " rFc731 ",
                "RFC 731 section4",
                "RFC912",
                " Topic background ",
                "topic BACKGROUND",
            ]),
            3,
        );
        assert_eq!(queries, vec!["RFC 731", "RFC 912", "Topic background"]);
        assert_eq!(skipped, 2);
    }
    #[test]
    fn requested_publications_respect_the_total_query_cap_and_report_skips() {
        let (queries, skipped) = prioritize_publication_queries(
            "Compare RFC731, RFC912 and RFC321.",
            proposed(&["general background"]),
            2,
        );
        assert_eq!(queries, vec!["RFC 731", "RFC 912"]);
        assert_eq!(skipped, 2);
        let (queries, skipped) =
            prioritize_publication_queries("RFC731 RFC912 RFC321 RFC654", vec![], 10);
        assert_eq!(queries.len(), 3);
        assert_eq!(skipped, 1);
        let (queries, skipped) = prioritize_publication_queries(
            "RFC731 RFC912",
            proposed(&["RFC731 detail", "RFC912 detail"]),
            0,
        );
        assert!(queries.is_empty());
        assert_eq!(skipped, 2);
    }
    #[test]
    fn open_ended_queries_keep_existing_normalization_order_and_deduplication() {
        let (queries, skipped) = prioritize_publication_queries(
            "Explore scientific measurement",
            proposed(&[
                " Useful  topic ",
                "USEFUL topic",
                " ",
                "Second topic",
                "Third topic",
            ]),
            3,
        );
        assert_eq!(queries, vec!["Useful topic", "Second topic", "Third topic"]);
        assert_eq!(skipped, 2);
        let (queries, _) = prioritize_publication_queries(
            "Explore scientific measurement",
            proposed(&["RFC731"]),
            3,
        );
        assert_eq!(queries, vec!["RFC731"]);
        assert!(requested_source_gaps("Explore scientific measurement", &[], &[]).is_empty());
    }
    #[test]
    fn model_cannot_add_unrequested_named_publications_to_an_explicit_lookup_plan() {
        let (queries, skipped) = prioritize_publication_queries(
            "Read RFC731",
            proposed(&["RFC912", "Some background"]),
            3,
        );
        assert_eq!(queries, vec!["RFC 731", "Some background"]);
        assert_eq!(skipped, 1);
    }
    #[test]
    fn clear_exclusions_do_not_become_required_publications_or_queries() {
        let inquiry = "Use RFC731, not RFC912. Exclude DOI:10.1234/avoid and arXiv:2410.01234; compare techniques.";
        let (queries, skipped) = prioritize_publication_queries(
            inquiry,
            proposed(&[
                "RFC912",
                "DOI10.1234/avoid details",
                "arXiv:2410.01234",
                "general techniques",
                "RFC731 details",
            ]),
            3,
        );
        assert_eq!(queries, vec!["RFC 731", "general techniques"]);
        assert_eq!(skipped, 3);
        let gaps = requested_source_gaps(inquiry, &[], &[]);
        assert_eq!(gaps.len(), 1);
        assert!(gaps[0].contains("RFC 731"));
        let (queries, _) = prioritize_publication_queries(
            "Do not exclude RFC731; use not only RFC912 but also RFC321.",
            vec![],
            3,
        );
        assert_eq!(queries, vec!["RFC 731", "RFC 912", "RFC 321"]);
    }
    #[test]
    fn arxiv_exclusions_cover_versions_only_in_the_requested_direction() {
        let (queries, skipped) = prioritize_publication_queries(
            "Research garden watering; exclude arXiv:2401.12345.",
            proposed(&["arXiv:2401.12345v2 watering", "garden watering"]),
            3,
        );
        assert_eq!(queries, vec!["garden watering"]);
        assert_eq!(skipped, 1);
        let (queries, skipped) = prioritize_publication_queries(
            "Research garden watering; exclude arXiv:2401.12345v2.",
            proposed(&[
                "arXiv:2401.12345v1 watering",
                "arXiv:2401.12345v2 watering",
                "garden watering",
            ]),
            3,
        );
        assert_eq!(
            queries,
            vec!["arXiv:2401.12345v1 watering", "garden watering"]
        );
        assert_eq!(skipped, 1);
        let inquiry = "Use arXiv:2401.12345v2 for watering; exclude arXiv:2401.12345.";
        assert!(requested_source_gaps(inquiry, &[], &[]).is_empty());
        assert_eq!(
            prioritize_publication_queries(inquiry, proposed(&["garden watering"]), 3).0,
            vec!["garden watering"]
        );
    }

    #[test]
    fn doi_and_arxiv_identifiers_canonicalize_case_spaces_and_versions() {
        let (queries, skipped) = prioritize_publication_queries(
            "Read DOI: 10.1234 / AbC.9 and arXiv:2410.01234v2.",
            proposed(&[
                "doi 10.1234/ABC.9 section2",
                "ARXIV 2410.01234V2 implementation",
            ]),
            3,
        );
        assert_eq!(queries, vec!["DOI 10.1234/abc.9", "arXiv:2410.01234v2"]);
        assert_eq!(skipped, 0);
        let (queries, _) =
            prioritize_publication_queries("Read arXiv:hep-th/9901001v3.", vec![], 3);
        assert_eq!(queries, vec!["arXiv:hep-th/9901001v3"]);
    }
    #[test]
    fn missing_publications_report_identity_and_quote_gaps_without_authority_claims() {
        let gaps = requested_source_gaps("Use RFC731 and DOI10.1234/sample.", &[], &[]);
        assert_eq!(gaps.len(), 2);
        assert!(gaps[0].contains("RFC 731"));
        assert!(gaps[1].contains("10.1234/sample"));
        assert!(gaps
            .iter()
            .all(|gap| gap.contains("not confirmed") && gap.contains("authority")));
    }
    #[test]
    fn title_only_or_missing_verified_quotes_do_not_close_an_identity_gap() {
        let publication = source(
            "RFC 731 — Sample publication",
            "https://publications.example.test/rfc731",
        );
        assert_eq!(
            requested_source_gaps("Use RFC731", std::slice::from_ref(&publication), &[]).len(),
            1
        );
        for quote in [
            "",
            "Contents",
            "RFC 731 — Sample publication",
            "# A publication heading",
        ] {
            assert_eq!(
                requested_source_gaps(
                    "Use RFC731",
                    std::slice::from_ref(&publication),
                    &[finding(&publication, quote)]
                )
                .len(),
                1,
                "{quote}"
            );
        }
        let mut unverified = finding(&publication, BODY);
        unverified.quote_start = None;
        unverified.quote_end = None;
        assert_eq!(
            requested_source_gaps(
                "Use RFC731",
                std::slice::from_ref(&publication),
                &[unverified]
            )
            .len(),
            1
        );
    }
    #[test]
    fn matching_identity_with_a_substantive_verified_body_quote_closes_only_that_gap() {
        let publication = source("A sample work", "https://publications.example.test/rfc731");
        let gaps = requested_source_gaps(
            "Use RFC731 and RFC912",
            std::slice::from_ref(&publication),
            &[finding(&publication, BODY)],
        );
        assert_eq!(gaps.len(), 1);
        assert!(gaps[0].contains("RFC 912"));
        let mut unrelated = finding(&publication, BODY);
        unrelated.source_url = "https://other.example.test/unrelated".into();
        assert_eq!(
            requested_source_gaps("Use RFC731", &[publication], &[unrelated]).len(),
            1
        );
    }
    #[test]
    fn identifier_matching_does_not_accept_prefix_collisions() {
        for (inquiry, title, url) in [
            (
                "RFC731",
                "Another work",
                "https://publications.example.test/rfc7310",
            ),
            (
                "DOI10.1234/alpha",
                "Another work",
                "https://publications.example.test/10.1234/alphabeta",
            ),
            (
                "arXiv:2410.01234v2",
                "Another work",
                "https://papers.example.test/abs/2410.01234v20",
            ),
        ] {
            let publication = source(title, url);
            assert_eq!(
                requested_source_gaps(
                    inquiry,
                    std::slice::from_ref(&publication),
                    &[finding(&publication, BODY)]
                )
                .len(),
                1,
                "{inquiry}"
            );
        }
    }
    #[test]
    fn doi_url_paths_and_arxiv_versions_match_without_domain_authority_assumptions() {
        for (inquiry, title, url) in [
            (
                "DOI:10.1234/abc.9",
                "An experimental publication",
                "https://publisher.example.test/doi/10.1234/ABC.9?view=full",
            ),
            (
                "arXiv:2410.01234",
                "An experimental preprint",
                "https://papers.example.test/pdf/2410.01234v3.pdf",
            ),
            (
                "arXiv:hep-th/9901001v3",
                "A legacy preprint",
                "https://papers.example.test/abs/hep-th/9901001v3",
            ),
        ] {
            let publication = source(title, url);
            assert!(
                requested_source_gaps(
                    inquiry,
                    std::slice::from_ref(&publication),
                    &[finding(&publication, BODY)]
                )
                .is_empty(),
                "{inquiry}"
            );
        }
    }
    #[test]
    fn url_query_mentions_alone_do_not_confirm_a_publication_identity() {
        let publication = source(
            "Unrelated discussion",
            "https://discussion.example.test/thread?q=RFC731",
        );
        assert_eq!(
            requested_source_gaps(
                "RFC731",
                std::slice::from_ref(&publication),
                &[finding(&publication, BODY)]
            )
            .len(),
            1
        );
    }
    #[test]
    fn coverage_messages_are_bounded_and_disclose_unassessed_identifiers() {
        let inquiry = (100..132)
            .map(|number| format!("RFC{number}"))
            .collect::<Vec<_>>()
            .join(" ");
        let gaps = requested_source_gaps(&inquiry, &[], &[]);
        assert_eq!(gaps.len(), 17);
        assert!(gaps[16].contains("not assessed"));
        let (queries, skipped) = prioritize_publication_queries(&inquiry, vec![], 3);
        assert_eq!(queries.len(), 3);
        assert_eq!(skipped, 29);
    }
    #[test]
    fn canonical_publication_candidate_uses_generic_same_origin_text_paths() {
        for number in [1, 731, 912, 12345, 999999] {
            for host in ["rfc-editor.org", "www.rfc-editor.org"] {
                for scheme in ["http", "https"] {
                    for path in [
                        format!("/info/rfc{number}"),
                        format!("/info/rfc{number}/"),
                        format!("/rfc/rfc{number}"),
                        format!("/rfc/rfc{number}/"),
                        format!("/rfc/rfc{number}.html"),
                        format!("/rfc/rfc{number}.txt"),
                    ] {
                        assert_eq!(
                            canonical_publication_url(&format!("{scheme}://{host}{path}")),
                            format!("{scheme}://{host}/rfc/rfc{number}.txt")
                        );
                    }
                }
            }
        }
        assert_eq!(
            canonical_publication_url("https://www.rfc-editor.org/info/rfc000731/"),
            "https://www.rfc-editor.org/rfc/rfc731.txt"
        );
    }

    #[test]
    fn canonical_publication_candidate_leaves_unmatched_urls_exact() {
        for candidate in [
            "https://rfc-editor.org.evil.test/info/rfc731/",
            "https://rfc-editor.org@evil.test/info/rfc731/",
            "https://user@www.rfc-editor.org/info/rfc731/",
            "https://www.rfc-editor.org:8443/info/rfc731/",
            "file:///info/rfc731/",
            "https://127.0.0.1/info/rfc731/",
            "https://www.rfc-editor.org/info/rfc731/?download=1",
            "https://www.rfc-editor.org/info/rfc731/#section-2",
            "https://www.rfc-editor.org/search?q=RFC731",
            "https://www.rfc-editor.org/info/rfc731draft/",
            "https://www.rfc-editor.org/rfc/rfc731.xml",
            "https://www.rfc-editor.org/rfc/rfc731.html/",
            "https://www.rfc-editor.org/other/rfc731",
            "https://www.rfc-editor.org/info/%72fc731/",
            "https://www.rfc-editor.org\\info\\rfc731",
            "not a URL",
        ] {
            assert_eq!(canonical_publication_url(candidate), candidate);
        }
    }

    #[test]
    fn publication_identity_filter_honors_explicit_title_path_and_version_exclusions() {
        let inquiry = "Use RFC731, not RFC912. Exclude DOI:10.1234/avoid and arXiv:2401.12345.";
        assert!(!publication_source_allowed(
            inquiry,
            "RFC912 — Other publication",
            "https://publisher.example.test/paper"
        ));
        assert!(!publication_source_allowed(
            inquiry,
            "A publication",
            "https://publisher.example.test/rfc912"
        ));
        assert!(!publication_source_allowed(
            inquiry,
            "A publication",
            "https://doi.org/10.1234/avoid"
        ));
        assert!(!publication_source_allowed(
            inquiry,
            "Versioned preprint",
            "https://arxiv.org/abs/2401.12345v2"
        ));
        let versioned = "Research measurement; exclude arXiv:2401.12345v2.";
        assert!(!publication_source_allowed(
            versioned,
            "Preprint",
            "https://arxiv.org/abs/2401.12345v2"
        ));
        assert!(publication_source_allowed(
            versioned,
            "Preprint",
            "https://arxiv.org/abs/2401.12345v1"
        ));
        assert!(publication_source_allowed(
            versioned,
            "Preprint",
            "https://arxiv.org/abs/2401.12345"
        ));
    }

    #[test]
    fn publication_identity_filter_ignores_query_body_substrings_and_non_exclusions() {
        let inquiry = "Use RFC731; avoid RFC912.";
        for (title, url) in [
            (
                "RFC731 discussion",
                "https://publisher.example.test/article?q=RFC912#RFC912",
            ),
            (
                "Unrelated publication",
                "https://publisher.example.test/rfc9120",
            ),
            (
                "Unrelated publication",
                "https://publisher.example.test/article",
            ),
        ] {
            assert!(publication_source_allowed(inquiry, title, url));
        }
        assert!(publication_source_allowed(
            "Do not exclude RFC912; use it.",
            "RFC912",
            "https://publisher.example.test/rfc912"
        ));
        assert!(publication_source_allowed(
            "Use not only RFC912 but also RFC731.",
            "RFC912",
            "https://publisher.example.test/rfc912"
        ));
        assert!(publication_source_allowed(
            "Explore scientific measurement.",
            "RFC912",
            "https://publisher.example.test/rfc912"
        ));
    }
}
