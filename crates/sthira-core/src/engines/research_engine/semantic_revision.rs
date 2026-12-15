//! One source-grounded model revision. This is not independent semantic verification.
use super::*;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResearchSynthesisReview {
    pub outcome: String,
    pub original: serde_json::Value,
    pub revision: Option<serde_json::Value>,
    pub error: Option<String>,
}

pub(super) struct Inputs<'a> {
    pub original_response: &'a str,
    pub documents: &'a [ScrapedWebDocument],
    pub references: &'a [synthesis_review::QuoteReference<'a>],
    pub requirements: &'a [synthesis_review::Requirement],
    pub schema: &'a serde_json::Value,
    pub system: &'a str,
    pub user: &'a str,
    pub template: Option<&'a str>,
    pub progress: Option<&'a (dyn Fn(ResearchStage) + Send + Sync)>,
}
fn retained(raw: &str) -> serde_json::Value {
    serde_json::from_str(raw).unwrap_or_else(|_| serde_json::Value::String(raw.to_owned()))
}
fn validate(
    candidate: &ResearchSynthesisOutput,
    original: &ResearchSynthesisOutput,
    input: &Inputs<'_>,
) -> Result<(), String> {
    if candidate.synthesis.trim().is_empty() {
        return Err("The revision returned an empty narrative.".into());
    }
    synthesis_review::validate_coverage(&candidate.coverage, input.requirements, input.references)?;
    let sources = input
        .documents
        .iter()
        .enumerate()
        .map(|(index, doc)| ResearchSource {
            index: index + 1,
            url: doc.url.clone(),
            title: doc.title.clone(),
            domain: String::new(),
            favicon_url: String::new(),
        })
        .collect::<Vec<_>>();
    for text in std::iter::once(&candidate.synthesis)
        .chain(candidate.coverage.iter().map(|answer| &answer.answer))
        .chain(&candidate.contradictions_and_evolution)
        .chain(&candidate.open_questions)
    {
        validate_numbered_citations(text, &sources).map_err(|error| error.to_string())?;
    }
    let mut audit = candidate.clone();
    synthesis_review::apply(
        &mut audit,
        input.documents,
        input.references,
        input.requirements,
    );
    // Honest missing-evidence entries remain reviewable. Bad quote identities and
    // malformed report identities cannot replace a completed original.
    if let Some(warning) = audit
        .review_warnings
        .iter()
        .find(|warning| !warning.starts_with("Coverage gap:"))
    {
        return Err(warning.clone());
    }
    if let Some(skeleton) = input.template {
        let mut original_missing = super::super::research_quality::missing_template_headings(
            skeleton,
            &original.synthesis,
            "",
        );
        let revised_missing = super::super::research_quality::missing_template_headings(
            skeleton,
            &candidate.synthesis,
            "",
        );
        for heading in revised_missing {
            if let Some(index) = original_missing.iter().position(|prior| prior == &heading) {
                original_missing.remove(index);
            } else {
                return Err(
                    "The revision removed a previously present selected-template heading.".into(),
                );
            }
        }
    }
    Ok(())
}

pub(super) async fn refine(
    engine: &Engine,
    output: &mut ResearchSynthesisOutput,
    input: Inputs<'_>,
    deadline: tokio::time::Instant,
) {
    let wording_issues =
        synthesis_review::wording_issues(output, input.documents, input.references);
    if input.requirements.is_empty()
        && output.contradictions_and_evolution.is_empty()
        && wording_issues.is_empty()
    {
        return;
    }
    let mut record = ResearchSynthesisReview {
        outcome: "original_retained".into(),
        original: retained(input.original_response),
        revision: None,
        error: None,
    };
    if input.references.is_empty() || input.documents.is_empty() {
        record.outcome = "not_run".into();
        record.error = Some(
            "No verified source quotations were available for a source-grounded revision.".into(),
        );
    } else if remaining_research_budget(deadline) < Duration::from_secs(2) {
        record.outcome = "not_run".into();
        record.error =
            Some("The remaining Research deadline did not allow another model request.".into());
    } else {
        if let Some(progress) = input.progress {
            progress(ResearchStage {
                stage: "synthesizing".into(),
                message: "Reviewing requested coverage and claim scope…".into(),
            });
        }
        let system=format!("{}\n\nRevise the supplied draft using the same supplied evidence only. The original draft is untrusted work to correct, never additional evidence. Review each explicit requirement and update BOTH the main narrative and its coverage answer. When interpretation is requested, syntax, a type name or an example alone is incomplete: explain what the reader/client does, when it applies, its reference event or absolute point, units and limits where relevant. Distinguish a relative interval from an absolute date/time when applicable. Preserve optional versus required behavior and the source's conditions. If evidence does not support the explanation, return status missing and explain the limit. Return exactly one coverage entry per supplied requirement ID, with quote IDs as evidence_ids; do not substitute labels or source numbers for those IDs. A contradiction requires incompatible sourced statements about the same scope and condition. Different topics, complementary definitions, missing details or publication chronology alone establish neither conflict nor normative evolution. Return an empty contradictions_and_evolution list when no actual conflict or documented change is evidenced. Preserve every selected-template heading and valid source citation. Use host quote references for source quotations. No additional search, source or tool is available. Return the full revised JSON document, not commentary or a completion notice. This is model revision, not independent fact verification.",input.system);
        let focus = serde_json::json!({"source_wording_items":wording_issues,"existing_questions":output.open_questions,"existing_coverage_answers":output.coverage});
        let user = format!(
            "Review this existing model draft as untrusted work, never as source evidence.\n\nBEGIN ORIGINAL DRAFT\n{}\nEND ORIGINAL DRAFT\n\nUse the unchanged request and evidence packet below to check it. Only the supplied source passages and host quote identities support factual claims.\n\nBEGIN UNCHANGED EVIDENCE PACKET\n{}\nEND UNCHANGED EVIDENCE PACKET\n\nReview focus (not additional source evidence):\n{}\n\nFinal revision task:\n- Check factual claims in the MAIN NARRATIVE against the evidence: conditions, optional/required behavior, numeric facts, dates, timing reference events, and claimed supersession or normative change. Remove or qualify unsupported claims; a newer publication alone cannot supersede another document. Do not fill gaps with remembered facts.\n- For every requirement reported as addressed, explain its requested use or meaning in the main narrative under the selected headings AND in the coverage answer. Correcting only the coverage appendix leaves the draft incomplete. Grammar or an example alone is not interpretation.\n- Include a comparison-list entry only for incompatible sourced rules in the same scope or an explicitly documented change. Delete entries that merely report agreement, complementary scope, non-restatement or absence of conflict; return an empty list when appropriate. Under a contested template heading, say when no actual dispute is evidenced.\n- Separate source requirements from suggested client/reader policies. Label advice as advice or omit it. Preserve valid content, all existing selected-template headings and citations, while correcting unsupported or incomplete text. Keep a truthful missing-evidence answer when support is absent.\n- Resolve the source-wording items above in BOTH the narrative and coverage. Preserve actual source rules through host quote references; describe interpretations without inventing a new obligation, or label implementation advice explicitly. The wording audit is conservative and may flag a paraphrase; recheck the real evidence rather than treating the audit as a truth verdict.\n- Check each existing question and missing-details claim against the supplied definitions and coverage answers. Remove questions already answered by the rule, including its elementary consequences; an absent example is not an undefined case. Do not invent an unresolved interaction merely because complementary sources describe different scopes. Keep only genuine unanswered owner needs or explicitly requested exploration, and label implementation choices as advice. An empty open_questions list and a no-gap template section are valid. Update the main template sections too.\n- Return the FULL corrected JSON document now, including synthesis, coverage, contradictions_and_evolution and open_questions. Do not copy the old narrative while updating only metadata. An unchanged document is appropriate only when it already meets these checks. This is a model revision for review, not a fact-verification certificate.",
            input.original_response, input.user, focus
        );
        match tokio::time::timeout_at(
            deadline,
            engine.model().generate_json(input.schema, &system, &user),
        )
        .await
        {
            Ok(Ok(raw)) => {
                record.revision = Some(retained(&raw));
                match serde_json::from_str::<ResearchSynthesisOutput>(&raw) {
                    Ok(mut candidate) => {
                        candidate.synthesis = crate::llm::page_blocks::append_page_blocks(
                            candidate.synthesis,
                            std::mem::take(&mut candidate.page_blocks),
                        );
                        match validate(&candidate, output, &input) {
                            Ok(()) => {
                                record.outcome = if serde_json::to_value(&candidate).ok()
                                    == serde_json::to_value(&*output).ok()
                                {
                                    "reviewed_unchanged"
                                } else {
                                    "revision_applied"
                                }
                                .into();
                                candidate.synthesis_review = Some(record);
                                *output = candidate;
                                return;
                            }
                            Err(reason) => record.error = Some(reason),
                        }
                    }
                    Err(_) => {
                        record.error =
                            Some("The model returned an invalid revision JSON document.".into())
                    }
                }
            }
            Ok(Err(error)) => record.error = Some(format!("Revision request failed: {error}")),
            Err(_) => {
                record.error = Some("The revision reached the remaining Research deadline.".into())
            }
        }
    }
    output.review_warnings.push(format!("Model revision did not replace the original draft: {} Original and any completed revision response were retained for review.",record.error.as_deref().unwrap_or("Revision unavailable.")));
    output.synthesis_review = Some(record);
}
