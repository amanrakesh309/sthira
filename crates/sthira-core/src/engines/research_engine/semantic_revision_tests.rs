//! Real synthesis path with only the external inference boundary controlled.
use super::*;
use std::collections::VecDeque;
use std::sync::Mutex;
struct Clock;
impl crate::Clock for Clock {
    fn now_ms(&self) -> i64 {
        1_700_000_000_000
    }
}
struct Responses {
    replies: Mutex<VecDeque<String>>,
    delay_revision: bool,
    requests: Arc<Mutex<Vec<serde_json::Value>>>,
}
#[async_trait::async_trait]
impl ModelProvider for Responses {
    fn id(&self) -> &str {
        "semantic-fixture"
    }
    fn locality(&self) -> crate::Locality {
        crate::Locality::Local
    }
    async fn generate_json(
        &self,
        schema: &serde_json::Value,
        _: &str,
        _: &str,
    ) -> Result<String, CoreError> {
        self.requests.lock().unwrap().push(schema.clone());
        let (response, revision) = {
            let mut replies = self.replies.lock().unwrap();
            let revision = replies.len() == 1;
            (
                replies
                    .pop_front()
                    .ok_or_else(|| CoreError::Model("Unexpected additional inference".into()))?,
                revision,
            )
        };
        if revision && self.delay_revision {
            tokio::time::sleep(Duration::from_secs(100)).await;
        }
        Ok(response)
    }
    async fn embed(&self, _: &[String]) -> Result<Vec<Vec<f32>>, CoreError> {
        panic!("Semantic revision cannot dispatch embeddings")
    }
}
fn response(body: &str, answer: &str, notes: Vec<&str>) -> String {
    serde_json::json!({"synthesis":body,"coverage":[{"requirement_id":"r1","status":"addressed","answer":answer,"evidence_ids":["q1"]}],"contradictions_and_evolution":notes,"open_questions":[]}).to_string()
}
async fn run(replies: Vec<String>, delay_revision: bool, budget: u64) -> ResearchSynthesisOutput {
    run_recorded(replies, delay_revision, budget).await.0
}
async fn run_recorded(
    replies: Vec<String>,
    delay_revision: bool,
    budget: u64,
) -> (ResearchSynthesisOutput, Vec<serde_json::Value>) {
    run_case(replies,delay_revision,budget,"A release delay is counted in seconds after the specimen is inserted. A ready-at value is an absolute timestamp; keep the specimen sealed until that time.",None).await
}
async fn run_case(
    replies: Vec<String>,
    delay_revision: bool,
    budget: u64,
    body: &str,
    template: Option<&str>,
) -> (ResearchSynthesisOutput, Vec<serde_json::Value>) {
    let requests = Arc::new(Mutex::new(vec![]));
    let temporary = tempfile::tempdir().unwrap();
    let engine = Engine::open(
        temporary.path().join("qa.db"),
        temporary.path().join("vault"),
        Arc::new(Clock),
        Arc::new(Responses {
            replies: Mutex::new(replies.into()),
            delay_revision,
            requests: requests.clone(),
        }),
    )
    .unwrap();
    let document = ScrapedWebDocument {
        url: "https://specimen.example.test/release".into(),
        title: "Specimen release rules".into(),
        content_md: body.into(),
        published_date: None,
        fetched_at: None,
        from_cache: false,
    };
    let finding = WebResearchFinding {
        statement: body.into(),
        quote: body.into(),
        source_context: None,
        source_url: document.url.clone(),
        domain: "specimen.example.test".into(),
        title: document.title.clone(),
        favicon_url: String::new(),
        quote_start: Some(0),
        quote_end: Some(body.len()),
        extraction_origin: Some(ResearchExtractionOrigin::ModelExtraction),
    };
    let result = synthesize_with_temporal_grounding(
        &engine,
        "Explain specimen release. Cover release timing.",
        None,
        "2026-12-13",
        &[document],
        &[finding],
        WebSearchCapability::EngineAugmentedOnly,
        template,
        None,
        &[],
        tokio::time::Instant::now() + Duration::from_secs(budget),
        None,
    )
    .await
    .unwrap();
    let recorded = requests.lock().unwrap().clone();
    (result, recorded)
}
#[tokio::test]
async fn interpretation_revision_replaces_grammar_only_answer_and_retains_both_drafts() {
    let original = "The release delay is a digit string. [Source 1]";
    let revised="Wait the given number of seconds after specimen insertion, or keep it sealed until the absolute ready-at timestamp. [Source 1]";
    let result=run(vec![response(original,"The release delay is a digit string.",vec![]),response(revised,"Count seconds from insertion; an absolute ready-at value specifies the moment to wait until.",vec![])],false,300).await;
    assert!(result.synthesis.contains(revised));
    let saved = serde_json::to_value(result).unwrap();
    assert_eq!(saved["synthesis_review"]["outcome"], "revision_applied");
    assert_eq!(saved["synthesis_review"]["original"]["synthesis"], original);
    assert_eq!(saved["synthesis_review"]["revision"]["synthesis"], revised);
}
#[tokio::test]
async fn complementary_rules_are_revised_without_discarding_original_comparison_note() {
    let note =
        "The two representations conflict because one is a duration and the other is a date.";
    let result=run(vec![response("The representations conflict. [Source 1]","Two representations exist.",vec![note]),response("The representations are complementary: wait from insertion for a relative duration, or until the absolute ready-at time. [Source 1]","Use the specified reference point for the chosen representation.",vec![])],false,300).await;
    assert!(result.contradictions_and_evolution.is_empty());
    assert_eq!(
        serde_json::to_value(result).unwrap()["synthesis_review"]["original"]
            ["contradictions_and_evolution"][0],
        note
    );
}
#[tokio::test]
async fn invalid_revision_keeps_original_and_retains_rejected_text_without_fake_review_success() {
    let original = "A retained original answer. [Source 1]";
    let mut invalid: serde_json::Value = serde_json::from_str(&response(
        "An invented source. [Source 99]",
        "Wait after insertion.",
        vec![],
    ))
    .unwrap();
    invalid["synthesis_review"] = serde_json::json!({"outcome":"verified"});
    let result = run(
        vec![
            response(original, "Count seconds after insertion.", vec![]),
            invalid.to_string(),
        ],
        false,
        300,
    )
    .await;
    assert!(result.synthesis.contains(original));
    assert!(!result.synthesis.contains("[Source 99]"));
    let saved = serde_json::to_value(result).unwrap();
    assert_eq!(saved["synthesis_review"]["outcome"], "original_retained");
    assert_eq!(
        saved["synthesis_review"]["revision"]["synthesis"],
        "An invented source. [Source 99]"
    );
    assert!(saved["review_warnings"]
        .as_array()
        .is_some_and(|warnings| !warnings.is_empty()));
}
#[tokio::test]
async fn malformed_revision_keeps_the_completed_original_instead_of_failing_generation() {
    let result = run(
        vec![
            response(
                "The original draft is retained. [Source 1]",
                "Count seconds from insertion.",
                vec![],
            ),
            "not a JSON revision".into(),
        ],
        false,
        300,
    )
    .await;
    assert!(result.synthesis.contains("The original draft is retained."));
    let saved = serde_json::to_value(result).unwrap();
    assert_eq!(saved["synthesis_review"]["outcome"], "original_retained");
    assert_eq!(saved["synthesis_review"]["revision"], "not a JSON revision");
}
#[tokio::test(start_paused = true)]
async fn revision_uses_remaining_parent_deadline_and_preserves_original_on_timeout() {
    let start = tokio::time::Instant::now();
    let result = run(
        vec![
            response(
                "The first draft survives timeout. [Source 1]",
                "Count seconds after insertion.",
                vec![],
            ),
            response(
                "A late revision. [Source 1]",
                "Wait until the stated moment.",
                vec![],
            ),
        ],
        true,
        30,
    )
    .await;
    assert!(start.elapsed() >= Duration::from_secs(28));
    assert!(start.elapsed() <= Duration::from_secs(30));
    assert!(result
        .synthesis
        .contains("The first draft survives timeout."));
    assert_eq!(
        serde_json::to_value(result).unwrap()["synthesis_review"]["outcome"],
        "original_retained"
    );
}

#[tokio::test]
async fn model_requests_require_only_current_coverage_and_quote_reference_identities() {
    let (_, requests) = run_recorded(
        vec![
            response(
                "An initial definition. [Source 1]",
                "A digit string.",
                vec![],
            ),
            response(
                "Wait after insertion. [Source 1]",
                "Count seconds from insertion.",
                vec![],
            ),
        ],
        false,
        300,
    )
    .await;
    for schema in &requests {
        assert!(schema["required"]
            .as_array()
            .unwrap()
            .iter()
            .any(|field| field == "coverage"));
        let coverage = &schema["properties"]["coverage"];
        assert_eq!(coverage["minItems"], 1);
        assert_eq!(coverage["maxItems"], 1);
        assert_eq!(
            coverage["items"]["properties"]["requirement_id"]["enum"],
            serde_json::json!(["r1"])
        );
        assert_eq!(
            coverage["items"]["properties"]["evidence_ids"]["items"]["enum"],
            serde_json::json!(["q1"])
        );
    }
    assert_eq!(requests.len(), 2, "Exactly one bounded revision");
}

#[tokio::test]
async fn documented_rule_change_remains_visible_after_revision() {
    let note = "The documented rule changed from ten to twenty seconds after insertion. [Source 1]";
    let (result,_)=run_case(vec![response("A documented change. [Source 1]","The current interval is twenty seconds after insertion.",vec![note]),response("The current rule waits twenty seconds after insertion; the prior interval was ten seconds. [Source 1]","Measure the current twenty-second interval from insertion.",vec![note])],false,300,"The legacy procedure required ten seconds after specimen insertion. The revised procedure requires twenty seconds after insertion.",None).await;
    assert_eq!(result.contradictions_and_evolution, vec![note]);
    assert_eq!(
        serde_json::to_value(result).unwrap()["synthesis_review"]["outcome"],
        "revision_applied"
    );
}
#[tokio::test]
async fn truthful_missing_evidence_can_replace_an_unsupported_initial_answer() {
    let mut revised: serde_json::Value = serde_json::from_str(&response(
        "The source does not specify release timing. [Source 1]",
        "The source only records the sample colour, so a release time cannot be inferred.",
        vec![],
    ))
    .unwrap();
    revised["coverage"][0]["status"] = serde_json::json!("missing");
    revised["coverage"][0]["evidence_ids"] = serde_json::json!([]);
    let (result,_)=run_case(vec![response("Wait twenty seconds. [Source 1]","Twenty seconds.",vec![]),revised.to_string()],false,300,"The preserved specimen has a blue identification label. Its inspection record describes the label and container only.",None).await;
    assert!(result
        .synthesis
        .contains("The source does not specify release timing."));
    assert_eq!(
        serde_json::to_value(result).unwrap()["synthesis_review"]["outcome"],
        "revision_applied"
    );
}
#[tokio::test]
async fn revision_cannot_replace_current_requirement_or_evidence_identity() {
    for (id, evidence) in [("r99", "q1"), ("r1", "q99")] {
        let mut revised: serde_json::Value = serde_json::from_str(&response(
            "A changed draft. [Source 1]",
            "Count after insertion.",
            vec![],
        ))
        .unwrap();
        revised["coverage"][0]["requirement_id"] = serde_json::json!(id);
        revised["coverage"][0]["evidence_ids"] = serde_json::json!([evidence]);
        let result = run(
            vec![
                response(
                    "The original stays visible. [Source 1]",
                    "Count seconds after insertion.",
                    vec![],
                ),
                revised.to_string(),
            ],
            false,
            300,
        )
        .await;
        assert!(result.synthesis.contains("The original stays visible."));
        assert_eq!(
            serde_json::to_value(result).unwrap()["synthesis_review"]["outcome"],
            "original_retained"
        );
    }
}
#[tokio::test]
async fn revision_does_not_dispatch_without_verified_source_evidence() {
    let (result, requests) = run_case(
        vec![response(
            "No source evidence was retrieved.",
            "The requested rule cannot be established.",
            vec![],
        )],
        false,
        300,
        "",
        None,
    )
    .await;
    assert_eq!(requests.len(), 1);
    assert_eq!(
        serde_json::to_value(result).unwrap()["synthesis_review"]["outcome"],
        "not_run"
    );
}
#[tokio::test]
async fn revision_cannot_remove_an_existing_selected_template_section() {
    let original="## Scope\n\nThe release timing is documented. [Source 1]\n\n## Evidence\n\nCount from insertion. [Source 1]";
    let (result,_)=run_case(vec![response(original,"Count seconds after insertion.",vec![]),response("## Scope\n\nWait from insertion. [Source 1]","Count seconds after insertion.",vec![])],false,300,"A release delay is counted in seconds after the specimen is inserted. A ready-at value is an absolute timestamp; keep the specimen sealed until that time.",Some("## Scope\n\n## Evidence")).await;
    assert!(result.synthesis.contains("## Evidence"));
    assert_eq!(
        serde_json::to_value(result).unwrap()["synthesis_review"]["outcome"],
        "original_retained"
    );
}

#[test]
fn focused_agent_query_keeps_the_attached_owner_coverage_clause() {
    let original="Explain HTTP 429 and Retry-After using authoritative sources. Cover delay-seconds and HTTP-date, and distinguish optional header behavior from requirements. Use the requested primary RFCs.";
    for focus in ["HTTP 429 using RFC sources", "HTTP 429. Cover meaning."] {
        let requirements =
            serde_json::to_value(synthesis_review::requirements(focus, Some(original))).unwrap();
        let topics = requirements
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["topic"].as_str().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(
            topics,
            vec![
                "delay-seconds",
                "HTTP-date",
                "distinguish optional header behavior from requirements"
            ]
        );
    }
}
#[test]
fn unrelated_owner_coverage_cannot_follow_shared_instruction_words_into_research() {
    for (focus, owner) in [
        (
            "Explain soil biology",
            "Explain budget controls. Cover payment reviews and refunds.",
        ),
        (
            "Research ocean currents",
            "Research ocean currents. Separately budget travel. Cover airfare and hotels.",
        ),
    ] {
        assert!(
            serde_json::to_value(synthesis_review::requirements(focus, Some(owner)))
                .unwrap()
                .as_array()
                .unwrap()
                .is_empty()
        );
    }
}

#[tokio::test]
async fn revision_preserves_the_count_of_repeated_selected_template_sections() {
    let original = "## Evidence\n\nCount from insertion. [Source 1]";
    let (result,_)=run_case(vec![response(original,"Count seconds from insertion.",vec![]),response("The heading was removed. [Source 1]","Count seconds from insertion.",vec![])],false,300,"A release delay is counted in seconds after the specimen is inserted. Its reference event is specimen insertion.",Some("## Evidence\n\n## Evidence")).await;
    assert!(result.synthesis.contains("## Evidence"));
    assert_eq!(
        serde_json::to_value(result).unwrap()["synthesis_review"]["outcome"],
        "original_retained"
    );
}

#[tokio::test]
async fn revision_cannot_move_a_source_recommendation_to_another_actor() {
    let original = "The timer is configured locally. [Source 1]";
    let bad = "The timer SHOULD wait before release. [Source 1]";
    let (result, _) = run_case(
        vec![
            response(
                original,
                "The release timing is configured locally.",
                vec![],
            ),
            response(bad, "The timer SHOULD wait before release.", vec![]),
        ],
        false,
        300,
        "The timer MAY wait before release. The review record SHOULD explain the condition.",
        None,
    )
    .await;
    assert!(result.synthesis.contains(original));
    assert!(!result.synthesis.contains(bad));
    let record = serde_json::to_value(&result).unwrap()["synthesis_review"].clone();
    assert_eq!(record["outcome"], "original_retained");
    assert!(record["error"]
        .as_str()
        .unwrap()
        .contains("Source wording review"));
    assert_eq!(record["revision"]["synthesis"], bad);
}

#[tokio::test]
async fn unchanged_unanchored_requirement_keeps_a_visible_wording_review() {
    let bad = "Operators must prepare a backup timer. [Source 1]";
    let (result, _) = run_case(
        vec![
            response(bad, "Timing is configurable.", vec![]),
            response(bad, "Timing is configurable.", vec![]),
        ],
        false,
        300,
        "Operators MAY postpone release. The review record SHOULD explain the condition.",
        None,
    )
    .await;
    assert!(result
        .review_warnings
        .iter()
        .any(|warning| warning.starts_with("Source wording review:")));
    let saved = serde_json::to_value(&result).unwrap();
    assert_eq!(saved["synthesis_review"]["outcome"], "original_retained");
    assert_eq!(saved["synthesis_review"]["original"]["synthesis"], bad);
    assert_eq!(saved["synthesis_review"]["revision"]["synthesis"], bad);
}

#[tokio::test]
async fn source_wording_review_checks_coverage_answers_too() {
    let good = "The review record explains the condition. [Source 1]";
    let (result, _) = run_case(
        vec![
            response(good, "Timing is configurable.", vec![]),
            response(good, "Operators MUST postpone release.", vec![]),
        ],
        false,
        300,
        "Operators MAY postpone release. The review record SHOULD explain the condition.",
        None,
    )
    .await;
    let saved = serde_json::to_value(&result).unwrap();
    assert_eq!(saved["synthesis_review"]["outcome"], "original_retained");
    assert!(saved["synthesis_review"]["error"]
        .as_str()
        .unwrap()
        .contains("Source wording review"));
    assert_eq!(
        saved["synthesis_review"]["revision"]["coverage"][0]["answer"],
        "Operators MUST postpone release."
    );
}

#[tokio::test]
async fn an_actual_source_clause_keeps_its_formal_recommendation() {
    let good = "The review record SHOULD explain the condition. [Source 1]";
    let (result, _) = run_case(
        vec![
            response(
                "The review record describes the condition. [Source 1]",
                "Timing is configurable.",
                vec![],
            ),
            response(
                good,
                "The review record SHOULD explain the condition.",
                vec![],
            ),
        ],
        false,
        300,
        "Operators MAY postpone release. The review record SHOULD explain the condition.",
        None,
    )
    .await;
    assert!(result.synthesis.contains(good));
    assert!(
        result.review_warnings.is_empty(),
        "{:?}",
        result.review_warnings
    );
    assert_eq!(
        serde_json::to_value(&result).unwrap()["synthesis_review"]["outcome"],
        "revision_applied"
    );
}

#[tokio::test]
async fn explicitly_advisory_prose_does_not_become_a_source_requirement() {
    for prose in [
        "Advice: operators must prepare a backup timer. [Source 1]",
        "## Suggestions\n\nOperators must prepare a backup timer. [Source 1]",
    ] {
        let (result, _) = run_case(
            vec![
                response(
                    "The timer is configurable. [Source 1]",
                    "Timing is configurable.",
                    vec![],
                ),
                response(prose, "Timing is configurable.", vec![]),
            ],
            false,
            300,
            "Operators MAY postpone release. The review record SHOULD explain the condition.",
            None,
        )
        .await;
        assert!(result.synthesis.contains(prose));
        assert!(
            result.review_warnings.is_empty(),
            "{:?}",
            result.review_warnings
        );
        assert_eq!(
            serde_json::to_value(&result).unwrap()["synthesis_review"]["outcome"],
            "revision_applied"
        );
    }
}

#[tokio::test]
async fn fenced_keyword_examples_are_not_normative_claims() {
    let prose="The timer is configurable. [Source 1]\n\n```json\n{\"example\": \"The client MUST wait\"}\n```";
    let (result, _) = run_case(
        vec![
            response(
                "The timer is configurable. [Source 1]",
                "Timing is configurable.",
                vec![],
            ),
            response(prose, "Timing is configurable.", vec![]),
        ],
        false,
        300,
        "Operators MAY postpone release. The review record SHOULD explain the condition.",
        None,
    )
    .await;
    assert!(result.synthesis.contains(prose));
    assert!(
        result.review_warnings.is_empty(),
        "{:?}",
        result.review_warnings
    );
    assert_eq!(
        serde_json::to_value(&result).unwrap()["synthesis_review"]["outcome"],
        "revision_applied"
    );
}

#[tokio::test]
async fn source_actor_plural_does_not_reject_a_supported_revision() {
    let original = "The review record explains the condition. [Source 1]";
    let revised = "The review record SHOULD explain the condition. [Source 1]";
    let (result, _) = run_case(
        vec![
            response(original, "Timing is configurable.", vec![]),
            response(
                revised,
                "The review record SHOULD explain the condition.",
                vec![],
            ),
        ],
        false,
        300,
        "Operators MAY postpone release. The review records SHOULD explain the condition.",
        None,
    )
    .await;
    assert!(
        result.synthesis.contains(revised),
        "{:?}",
        result.review_warnings
    );
    let saved = serde_json::to_value(&result).unwrap();
    assert_eq!(saved["synthesis_review"]["outcome"], "revision_applied");
    assert_eq!(saved["synthesis_review"]["original"]["synthesis"], original);
    assert!(result.review_warnings.is_empty());
}
