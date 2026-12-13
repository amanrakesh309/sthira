//! Durable direct-Research receipt and stale-recovery boundaries; no network/model calls.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::sync::Arc;
use sthira_core::conversation::{
    record_research_generation_tx, ResearchGenerationDisposition, ResearchGenerationReceipt,
};
use sthira_core::engines::research_engine::WebResearchResult;
use sthira_core::{Actor, Artifact, ArtifactType, Authorship, Engine, SaveArtifactRequest};
use sthira_testkit::{DeterministicFakeModel, FakeClock};

fn open(path: &std::path::Path) -> Engine {
    Engine::open(
        path.join("sthira.db"),
        path.join("vault"),
        Arc::new(FakeClock::new(1_700_000_000_000)),
        Arc::new(DeterministicFakeModel::new("unused-fixture-model")),
    )
    .unwrap()
}
fn page(engine: &Engine) -> Artifact {
    engine
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some("Owner inquiry"),
            "# Owner inquiry\n\nOriginal saved draft.",
            None,
        )
        .unwrap()
}
fn output() -> WebResearchResult {
    serde_json::from_value(json!({
        "query":"What is Rust?", "title":"Captured research", "search_queries_used":["Rust official documentation"],
        "documents":[{"url":"https://rust-lang.org/","title":"Rust","content_md":"Rust is a systems programming language. A complete article body that should not be copied into the receipt.","published_date":null,"fetched_at":1700000000000_i64,"from_cache":false}],
        "findings":[{"statement":"Rust is a systems language.","quote":"Rust is a systems programming language.","source_url":"https://rust-lang.org/","domain":"rust-lang.org","title":"Rust","favicon_url":"","quote_start":0,"quote_end":38}],
        "synthesized_markdown":"# Captured research\n\nRust is a systems language. [Source 1]",
        "mode_used":"always_search","search_status":"web_search_success","external_sources_count":1,"matching_vault_artifacts":[],
        "stages":[{"stage":"partial_search_failure","message":"One source retained after provider rate limiting."}],
        "sources":[{"index":1,"url":"https://rust-lang.org/","domain":"rust-lang.org","title":"Rust","favicon_url":""}],
        "template_snapshot":{"id":"research-source-brief","name":"Source brief","target_mode":"research","version":5,"skeleton_md":"## Summary\n\n## Evidence","guidance":"Separate evidence from suggestions.","is_builtin":false},
        "search_provider":"Keenable", "search_diagnostics":{"attempted_queries":["Rust official documentation"],"skipped_query_count":2,"terminal_error":"RateLimited","retry_after_seconds":120},
        "evidence_gaps":["The requested primary source was not retrieved.","No runtime measurement was supplied."],
        "open_questions":["Which platform should be evaluated next?","Does the documented limit apply per account?"]
    })).unwrap()
}
fn receipt<'a>(
    basis: &'a Artifact,
    result: &'a WebResearchResult,
    key: &'a str,
) -> ResearchGenerationReceipt<'a> {
    ResearchGenerationReceipt {
        generation_key: key,
        artifact_id: &basis.id,
        basis_content_md: &basis.content_md,
        basis_version: basis.version,
        basis_content_hash: &basis.content_hash,
        result,
        model_id: "qa-model",
        model_name: "QA model",
        provider_id: "qa-runtime",
        provider_name: "QA runtime",
        template_mode: "explicit",
    }
}
fn record(
    engine: &Engine,
    receipt: &ResearchGenerationReceipt<'_>,
    disposition: ResearchGenerationDisposition,
) -> bool {
    let mut writer = engine.db().writer();
    let tx = writer.transaction().unwrap();
    let inserted =
        record_research_generation_tx(&tx, receipt, disposition, 1_700_000_000_000).unwrap();
    tx.commit().unwrap();
    inserted
}
fn metadata(reply: &str) -> Value {
    serde_json::from_str(
        reply
            .rsplit("```json\n")
            .next()
            .unwrap()
            .split("\n```")
            .next()
            .unwrap(),
    )
    .unwrap()
}

fn assert_evidence_limits_and_questions(reply: &str, result: &WebResearchResult) {
    let data = metadata(reply);
    assert_eq!(
        data["research"]["evidence_gaps"],
        json!(result.evidence_gaps)
    );
    assert_eq!(
        data["research"]["open_questions"],
        json!(result.open_questions)
    );
    let prose = reply.rsplit_once("```json\n").unwrap().0;
    assert!(prose.contains("Host evidence limits"), "{prose}");
    assert!(prose.contains("Model open questions"), "{prose}");
    for gap in &result.evidence_gaps {
        assert!(prose.contains(gap), "{prose}");
    }
    for question in &result.open_questions {
        assert!(prose.contains(question), "{prose}");
    }
}

#[test]
fn saved_receipt_survives_reopen_without_replacing_owner_model_or_history() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let basis = page(&engine);
    engine
        .document_conversation(&basis.id, Some("research"), "Original inquiry")
        .unwrap();
    engine
        .remember_conversation_model(&basis.id, Some("owner-choice"), "Owner chosen model")
        .unwrap();
    engine.db().writer().execute("INSERT INTO document_conversation_turns(id,artifact_id,user_text,reply,basis_content_md,created_at) VALUES('historical-turn',?1,'Owner message','Historical answer',?2,1)",rusqlite::params![basis.id,basis.content_md]).unwrap();
    let result = output();
    let captured = receipt(&basis, &result, "research-run-1");
    assert!(record(
        &engine,
        &captured,
        ResearchGenerationDisposition::Saved
    ));
    let mut later = output();
    later.search_provider = Some("Should not relabel history".into());
    later.synthesized_markdown = "Unrelated later result".into();
    later.evidence_gaps = vec!["A later gap must not rewrite the receipt.".into()];
    later.open_questions = vec!["A later question must not rewrite the receipt?".into()];
    assert!(!record(
        &engine,
        &receipt(&basis, &later, "research-run-1"),
        ResearchGenerationDisposition::Recovered
    ));
    drop(engine);
    let reopened = open(temp.path());
    let conversation = reopened
        .document_conversation(&basis.id, None, "")
        .unwrap()
        .unwrap();
    assert_eq!(conversation.model_id.as_deref(), Some("owner-choice"));
    assert_eq!(
        conversation.model_name.as_deref(),
        Some("Owner chosen model")
    );
    assert_eq!(conversation.turns.len(), 2);
    assert_eq!(
        conversation.turns[0].reply.as_deref(),
        Some("Historical answer")
    );
    let saved = &conversation.turns[1];
    assert_eq!(saved.proposal_state, "applied");
    assert!(saved.proposed_content_md.is_none());
    assert!(saved.change_set_id.is_none());
    assert_eq!(saved.model_id.as_deref(), Some("qa-model"));
    assert_eq!(saved.provider_name.as_deref(), Some("QA runtime"));
    assert_evidence_limits_and_questions(saved.reply.as_deref().unwrap(), &result);
    let data = metadata(saved.reply.as_deref().unwrap());
    assert_eq!(data["kind"], "research_generation");
    assert_eq!(data["status"], "saved");
    assert_eq!(
        data["research"]["synthesized_markdown"],
        "# Captured research\n\nRust is a systems language. [Source 1]"
    );
    assert_eq!(data["research"]["search_provider"], "Keenable");
    assert_eq!(
        data["research"]["search_diagnostics"]["retry_after_seconds"],
        120
    );
    assert_eq!(data["research"]["template_snapshot"]["version"], 5);
    assert_eq!(
        data["research"]["template_snapshot"]["guidance"],
        "Separate evidence from suggestions."
    );
    assert_eq!(
        data["research"]["findings"][0]["quote"],
        "Rust is a systems programming language."
    );
    assert!(data["research"]["documents"][0].get("content_md").is_none());
    assert_eq!(data["research"]["documents"][0]["content_hash"],sthira_core::vault::compute_content_hash("Rust is a systems programming language. A complete article body that should not be copied into the receipt."));
    assert_eq!(reopened.db().reader().unwrap().query_row("SELECT COUNT(*) FROM synthesis_template_runs WHERE generation_key='research-run-1' AND template_version=5 AND model_name='QA model'",[],|r|r.get::<_,i64>(0)).unwrap(),1);
}

#[test]
fn raw_source_fingerprints_and_exact_findings_survive_receipt_reopen() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let basis = page(&engine);
    let quote = "Rust is a systems programming language.";
    let raw = format!("# Provenance café\r\n\r\n{quote}\r\n\r\nAn unquoted source tail.\r\n");
    let lf = raw.replace("\r\n", "\n");
    assert_ne!(raw, lf);
    assert_eq!(
        sthira_core::vault::compute_content_hash(&raw),
        sthira_core::vault::compute_content_hash(&lf)
    );
    let mut raw_result = output();
    let mut lf_result = output();
    for (result, body) in [
        (&mut raw_result, raw.as_str()),
        (&mut lf_result, lf.as_str()),
    ] {
        result.documents[0].content_md = body.into();
        let start = body.find(quote).unwrap();
        result.findings[0].quote_start = Some(start);
        result.findings[0].quote_end = Some(start + quote.len());
    }
    assert_ne!(
        raw_result.findings[0].quote_start,
        lf_result.findings[0].quote_start
    );
    for (key, result) in [
        ("raw-source-run", &raw_result),
        ("lf-source-run", &lf_result),
    ] {
        assert!(record(
            &engine,
            &receipt(&basis, result, key),
            ResearchGenerationDisposition::Saved
        ));
    }
    drop(engine);
    let reopened = open(temp.path());
    let conversation = reopened
        .document_conversation(&basis.id, None, "")
        .unwrap()
        .unwrap();
    let mut raw_hashes = Vec::new();
    for (key, result) in [
        ("raw-source-run", &raw_result),
        ("lf-source-run", &lf_result),
    ] {
        let turn = conversation
            .turns
            .iter()
            .find(|turn| turn.id == key)
            .unwrap();
        let saved = metadata(turn.reply.as_deref().unwrap());
        assert_eq!(saved["research"]["findings"], json!(result.findings));
        let source = &result.documents[0].content_md;
        let document = &saved["research"]["documents"][0];
        assert_eq!(
            document["content_hash"],
            sthira_core::vault::compute_content_hash(source)
        );
        assert_eq!(
            document["raw_content_sha256"],
            format!("{:x}", Sha256::digest(source.as_bytes()))
        );
        assert!(document.get("content_md").is_none());
        let finding = &saved["research"]["findings"][0];
        let start = finding["quote_start"].as_u64().unwrap() as usize;
        let end = finding["quote_end"].as_u64().unwrap() as usize;
        assert_eq!(source.get(start..end), finding["quote"].as_str());
        raw_hashes.push(document["raw_content_sha256"].clone());
    }
    assert_ne!(raw_hashes[0], raw_hashes[1]);
}

#[test]
fn recovered_result_keeps_full_draft_and_refuses_a_newer_title_only_edit() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let basis = page(&engine);
    let result = output();
    let current = engine
        .save_artifact(
            &basis.id,
            SaveArtifactRequest {
                content_md: &basis.content_md,
                title: Some("Newer owner title"),
                actor: Actor::User,
                context_project_id: None,
                authorship: None,
                is_unfinished_draft: None,
            },
        )
        .unwrap()
        .artifact;
    assert!(record(
        &engine,
        &receipt(&basis, &result, "research-recovery-1"),
        ResearchGenerationDisposition::Recovered
    ));
    drop(engine);
    let engine = open(temp.path());
    let conversation = engine
        .document_conversation(&basis.id, None, "")
        .unwrap()
        .unwrap();
    let turn = &conversation.turns[0];
    assert_eq!(turn.proposal_state, "pending");
    assert_eq!(turn.basis_content_md, basis.content_md);
    assert_eq!(
        turn.proposed_content_md.as_deref(),
        Some(result.synthesized_markdown.as_str())
    );
    let reply = turn.reply.as_deref().unwrap();
    assert!(reply.contains("not applied"));
    assert!(reply.contains("# Captured research"));
    assert_evidence_limits_and_questions(reply, &result);
    let data = metadata(reply);
    assert_eq!(data["status"], "recovered");
    assert_eq!(data["basis"]["version"], basis.version);
    assert!(engine
        .decide_document_edit(&basis.id, &turn.id, true)
        .unwrap_err()
        .contains("changed"));
    assert_eq!(
        engine.get_artifact(&basis.id).unwrap().version,
        current.version
    );
    assert_eq!(
        engine.get_artifact(&basis.id).unwrap().title.as_deref(),
        Some("Newer owner title")
    );
    assert_eq!(
        engine
            .db()
            .reader()
            .unwrap()
            .query_row("SELECT COUNT(*) FROM synthesis_template_runs", [], |r| r
                .get::<_, i64>(0))
            .unwrap(),
        0
    );
    engine
        .decide_document_edit(&basis.id, &turn.id, false)
        .unwrap();
    let dismissed = engine
        .document_conversation(&basis.id, None, "")
        .unwrap()
        .unwrap();
    assert_eq!(dismissed.turns[0].proposal_state, "dismissed");
    assert_eq!(dismissed.turns[0].reply.as_deref(), Some(reply));
    assert_evidence_limits_and_questions(dismissed.turns[0].reply.as_deref().unwrap(), &result);
}

#[test]
fn historical_json_without_evidence_limits_or_questions_remains_readable_and_unchanged() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let basis = page(&engine);
    let mut legacy_research = serde_json::to_value(output()).unwrap();
    legacy_research
        .as_object_mut()
        .unwrap()
        .remove("evidence_gaps");
    legacy_research
        .as_object_mut()
        .unwrap()
        .remove("open_questions");
    let legacy_result: WebResearchResult = serde_json::from_value(legacy_research.clone()).unwrap();
    assert!(legacy_result.evidence_gaps.is_empty());
    assert!(legacy_result.open_questions.is_empty());
    for document in legacy_research["documents"].as_array_mut().unwrap() {
        let body = document
            .as_object_mut()
            .unwrap()
            .remove("content_md")
            .unwrap();
        document["content_hash"] = json!(sthira_core::vault::compute_content_hash(
            body.as_str().unwrap()
        ));
    }
    let historical = json!({
        "kind":"research_generation", "version":1, "generation_key":"historical-research", "artifact_id":basis.id,
        "status":"saved", "basis":{"version":basis.version,"content_hash":basis.content_hash},
        "model":{"id":"old-model","name":"Historical model","provider_id":"old-provider","provider_name":"Historical provider"},
        "template_mode":"explicit", "research":legacy_research,
    });
    let reply = format!(
        "Research saved.\n\n```json\n{}\n```",
        serde_json::to_string_pretty(&historical).unwrap()
    );
    engine
        .document_conversation(&basis.id, Some("research"), "Historical inquiry")
        .unwrap();
    engine.db().writer().execute("INSERT INTO document_conversation_turns(id,artifact_id,user_text,reply,basis_content_md,proposal_state,created_at) VALUES('historical-research',?1,'Historical inquiry',?2,?3,'applied',1)",rusqlite::params![basis.id,reply,basis.content_md]).unwrap();
    let result = output();
    assert!(record(
        &engine,
        &receipt(&basis, &result, "new-research"),
        ResearchGenerationDisposition::Saved
    ));
    drop(engine);
    let reopened = open(temp.path());
    let conversation = reopened
        .document_conversation(&basis.id, None, "")
        .unwrap()
        .unwrap();
    let old = conversation
        .turns
        .iter()
        .find(|turn| turn.id == "historical-research")
        .unwrap();
    assert_eq!(old.reply.as_deref(), Some(reply.as_str()));
    assert_eq!(metadata(old.reply.as_deref().unwrap()), historical);
    assert!(metadata(old.reply.as_deref().unwrap())["research"]
        .get("evidence_gaps")
        .is_none());
    assert!(metadata(old.reply.as_deref().unwrap())["research"]
        .get("open_questions")
        .is_none());
    assert!(
        metadata(old.reply.as_deref().unwrap())["research"]["documents"][0]
            .get("raw_content_sha256")
            .is_none()
    );
    let new = conversation
        .turns
        .iter()
        .find(|turn| turn.id == "new-research")
        .unwrap();
    assert_evidence_limits_and_questions(new.reply.as_deref().unwrap(), &result);
}

#[test]
fn a_generation_key_cannot_consume_another_documents_history() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let first = page(&engine);
    let second = page(&engine);
    let result = output();
    assert!(record(
        &engine,
        &receipt(&first, &result, "same-run-key"),
        ResearchGenerationDisposition::Saved
    ));
    let mut writer = engine.db().writer();
    let tx = writer.transaction().unwrap();
    let error = record_research_generation_tx(
        &tx,
        &receipt(&second, &result, "same-run-key"),
        ResearchGenerationDisposition::Saved,
        1,
    )
    .unwrap_err();
    assert!(error.to_string().contains("another document"));
    assert_eq!(
        engine.get_artifact(&first.id).unwrap().content_md,
        first.content_md
    );
}

#[test]
fn a_failed_revision_rolls_back_saved_body_and_receipt_together() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let basis = page(&engine);
    let result = output();
    let revisions_before: i64 = engine
        .db()
        .reader()
        .unwrap()
        .query_row(
            "SELECT COUNT(*) FROM artifact_revisions WHERE artifact_id=?1",
            [&basis.id],
            |r| r.get(0),
        )
        .unwrap();
    engine.db().writer().execute_batch("CREATE TRIGGER receipt_abort_revision BEFORE INSERT ON artifact_revisions BEGIN SELECT RAISE(ABORT, 'injected revision save failure'); END;").unwrap();
    let error = engine
        .save_research_generation_if_current(
            &basis.id,
            SaveArtifactRequest {
                content_md: &result.synthesized_markdown,
                title: Some(&result.title),
                actor: Actor::Ai,
                context_project_id: None,
                authorship: None,
                is_unfinished_draft: None,
            },
            basis.version,
            &basis.content_hash,
            &receipt(&basis, &result, "aborted-research-run"),
        )
        .unwrap_err();
    assert!(error.to_string().contains("injected revision save failure"));
    let current = engine.get_artifact(&basis.id).unwrap();
    assert_eq!(current.content_md, basis.content_md);
    assert_eq!(current.title, basis.title);
    assert_eq!(current.version, basis.version);
    let reader = engine.db().reader().unwrap();
    assert_eq!(
        reader
            .query_row(
                "SELECT COUNT(*) FROM artifact_revisions WHERE artifact_id=?1",
                [&basis.id],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
        revisions_before
    );
    assert_eq!(
        reader
            .query_row(
                "SELECT COUNT(*) FROM document_conversation_turns",
                [],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
        0
    );
    assert_eq!(
        reader
            .query_row("SELECT COUNT(*) FROM synthesis_template_runs", [], |r| r
                .get::<_, i64>(0))
            .unwrap(),
        0
    );
}

#[test]
fn inconsistent_research_receipt_is_rejected_without_any_write() {
    for mismatch in ["document", "body", "title", "version", "hash", "basis_body"] {
        let temp = tempfile::tempdir().unwrap();
        let engine = open(temp.path());
        let basis = page(&engine);
        let other = page(&engine);
        let result = output();
        let mut captured = receipt(&basis, &result, "mismatched-run");
        let body = if mismatch == "body" {
            "Unrelated body"
        } else {
            &result.synthesized_markdown
        };
        let title = if mismatch == "title" {
            "Unrelated title"
        } else {
            &result.title
        };
        match mismatch {
            "document" => captured.artifact_id = &other.id,
            "version" => captured.basis_version += 1,
            "hash" => captured.basis_content_hash = "unrelated-basis-hash",
            "basis_body" => captured.basis_content_md = "Unrelated old basis",
            _ => {}
        }
        let revisions_before: i64 = engine
            .db()
            .reader()
            .unwrap()
            .query_row("SELECT COUNT(*) FROM artifact_revisions", [], |r| r.get(0))
            .unwrap();
        let outcome = engine.save_research_generation_if_current(
            &basis.id,
            SaveArtifactRequest {
                content_md: body,
                title: Some(title),
                actor: Actor::Ai,
                context_project_id: None,
                authorship: None,
                is_unfinished_draft: None,
            },
            basis.version,
            &basis.content_hash,
            &captured,
        );
        assert!(outcome.is_err(), "{mismatch} mismatch must be rejected");
        for original in [&basis, &other] {
            let current = engine.get_artifact(&original.id).unwrap();
            assert_eq!(
                (current.content_md, current.title, current.version),
                (
                    original.content_md.clone(),
                    original.title.clone(),
                    original.version
                ),
                "{mismatch}"
            );
        }
        let reader = engine.db().reader().unwrap();
        assert_eq!(
            reader
                .query_row("SELECT COUNT(*) FROM artifact_revisions", [], |r| r
                    .get::<_, i64>(0))
                .unwrap(),
            revisions_before,
            "{mismatch}"
        );
        for table in [
            "document_conversations",
            "document_conversation_turns",
            "synthesis_template_runs",
        ] {
            assert_eq!(
                reader
                    .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r
                        .get::<_, i64>(0))
                    .unwrap(),
                0,
                "{mismatch}: {table}"
            );
        }
    }
}

#[test]
fn a_reused_generation_key_cannot_save_a_new_body_over_its_original_receipt() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let basis = page(&engine);
    let result = output();
    engine
        .save_research_generation_if_current(
            &basis.id,
            SaveArtifactRequest {
                content_md: &result.synthesized_markdown,
                title: Some(&result.title),
                actor: Actor::Ai,
                context_project_id: None,
                authorship: None,
                is_unfinished_draft: None,
            },
            basis.version,
            &basis.content_hash,
            &receipt(&basis, &result, "stable-research-key"),
        )
        .unwrap()
        .unwrap();
    let current = engine.get_artifact(&basis.id).unwrap();
    let prior_receipt =
        serde_json::to_value(engine.document_conversation(&basis.id, None, "").unwrap()).unwrap();
    let mut changed_result = output();
    changed_result.synthesized_markdown = "# Captured research\n\nA different later answer.".into();
    let outcome = engine.save_research_generation_if_current(
        &basis.id,
        SaveArtifactRequest {
            content_md: &changed_result.synthesized_markdown,
            title: Some(&changed_result.title),
            actor: Actor::Ai,
            context_project_id: None,
            authorship: None,
            is_unfinished_draft: None,
        },
        current.version,
        &current.content_hash,
        &receipt(&current, &changed_result, "stable-research-key"),
    );
    assert!(
        outcome.is_err(),
        "A recorded key cannot publish a different result"
    );
    let after = engine.get_artifact(&basis.id).unwrap();
    assert_eq!(
        (after.content_md, after.title, after.version),
        (current.content_md, current.title, current.version)
    );
    assert_eq!(
        serde_json::to_value(engine.document_conversation(&basis.id, None, "").unwrap()).unwrap(),
        prior_receipt
    );
    assert_eq!(
        engine
            .db()
            .reader()
            .unwrap()
            .query_row("SELECT COUNT(*) FROM synthesis_template_runs", [], |row| {
                row.get::<_, i64>(0)
            })
            .unwrap(),
        1
    );
}

#[test]
fn changed_local_source_recovers_direct_research_without_overwriting_target() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let target = page(&engine);
    let source = page(&engine);
    let mut result = output();
    result.local_source_basis = vec![
        sthira_core::engines::research_engine::LocalResearchSourceBasis {
            artifact_id: source.id.clone(),
            version: source.version,
            content_hash: source.content_hash.clone(),
            title: source.title.clone(),
            scope_project_id: None,
        },
    ];
    engine
        .save_artifact(
            &source.id,
            SaveArtifactRequest {
                content_md: "Owner corrected the source.",
                title: None,
                actor: Actor::User,
                context_project_id: None,
                authorship: None,
                is_unfinished_draft: None,
            },
        )
        .unwrap();
    let generated = receipt(&target, &result, "source-change-recovery");
    let saved = engine
        .save_research_generation_if_current(
            &target.id,
            SaveArtifactRequest {
                content_md: &result.synthesized_markdown,
                title: Some(&result.title),
                actor: Actor::Ai,
                context_project_id: None,
                authorship: Some(Authorship::AiGenerated),
                is_unfinished_draft: Some(false),
            },
            target.version,
            &target.content_hash,
            &generated,
        )
        .unwrap();
    assert!(
        saved.is_none(),
        "A changed source must retain the generated draft instead of saving stale research"
    );
    assert_eq!(
        engine.get_artifact(&target.id).unwrap().content_md,
        target.content_md
    );
    drop(engine);
    let engine = open(temp.path());
    let conversation = engine
        .document_conversation(&target.id, None, "")
        .unwrap()
        .unwrap();
    let turn = conversation
        .turns
        .iter()
        .find(|turn| turn.id == "source-change-recovery")
        .unwrap();
    assert_eq!(
        turn.proposed_content_md.as_deref(),
        Some(result.synthesized_markdown.as_str())
    );
    assert!(engine
        .decide_document_edit(&target.id, &turn.id, true)
        .is_err());
    assert_eq!(
        engine.get_artifact(&target.id).unwrap().content_md,
        target.content_md
    );
    engine
        .decide_document_edit(&target.id, &turn.id, false)
        .unwrap();
}

#[test]
fn semantic_revision_and_original_survive_direct_save_and_receipt_reopen() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let basis = page(&engine);
    let review = json!({"outcome":"revision_applied","original":{"synthesis":"Initial definition-only draft."},"revision":{"synthesis":"Wait until the specified absolute time."},"error":null});
    let mut raw = serde_json::to_value(output()).unwrap();
    raw["synthesis_review"] = review.clone();
    let result: WebResearchResult = serde_json::from_value(raw).unwrap();
    engine
        .save_research_generation_if_current(
            &basis.id,
            SaveArtifactRequest {
                content_md: &result.synthesized_markdown,
                title: Some(&result.title),
                actor: Actor::Ai,
                context_project_id: None,
                authorship: Some(Authorship::AiGenerated),
                is_unfinished_draft: Some(false),
            },
            basis.version,
            &basis.content_hash,
            &receipt(&basis, &result, "semantic-revision-receipt"),
        )
        .unwrap()
        .unwrap();
    drop(engine);
    let reopened = open(temp.path());
    let conversation = reopened
        .document_conversation(&basis.id, None, "")
        .unwrap()
        .unwrap();
    let turn = conversation
        .turns
        .iter()
        .find(|turn| turn.id == "semantic-revision-receipt")
        .unwrap();
    assert_eq!(
        metadata(turn.reply.as_deref().unwrap())["research"]["synthesis_review"],
        review
    );
    assert_eq!(
        reopened.get_artifact(&basis.id).unwrap().content_md,
        result.synthesized_markdown
    );
}
