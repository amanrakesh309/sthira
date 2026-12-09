//! Real Engine/SQLite navigation checks; only the slow model HTTP boundary is scripted.
use serde_json::{json, Value};
use std::{collections::BTreeSet, path::Path, sync::Arc};
use sthira_core::{
    agent_skills::AgentSkillSelection,
    llm::lifecycle::CancellationToken,
    workspace_agent::{AgentAction, AgentGoal, AgentRun},
    workspace_structure::{EntityKind, EntityRef},
    Actor, ArtifactType, Authorship, Engine, SaveArtifactRequest,
};
use sthira_testkit::{DeterministicFakeModel, FakeClock};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

type Hook = Arc<dyn Fn(usize) + Send + Sync>;
fn open(path: &Path) -> Arc<Engine> {
    Arc::new(
        Engine::open_with_credential_store(
            path.join("sthira.db"),
            path,
            Arc::new(FakeClock::new(1000)),
            Arc::new(DeterministicFakeModel::new("No fallback inference").with_panic_on_call()),
            sthira_testkit::test_credential_store(),
        )
        .unwrap()
        .with_agent_skills(true),
    )
}
fn configure(engine: &Engine, url: &str) {
    let writer = engine.db().writer();
    writer.execute("INSERT INTO providers(id,display_name,provider_type,base_url,is_enabled,created_at) VALUES('fixture','Navigation fixture','openai_compatible',?1,1,0)", [url]).unwrap();
    writer.execute_batch("INSERT INTO provider_models(id,provider_id,model_identifier,display_name,is_enabled,is_default,created_at) VALUES('fixture-model','fixture','navigation-fixture','Navigation fixture',1,1,0); INSERT INTO workflow_settings(workflow,enabled) VALUES('agent',1);").unwrap();
}
async fn request(socket: &mut tokio::net::TcpStream) -> Value {
    let mut bytes = vec![];
    let mut buffer = [0; 4096];
    loop {
        let count = socket.read(&mut buffer).await.unwrap();
        assert!(count > 0);
        bytes.extend_from_slice(&buffer[..count]);
        if let Some(end) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
            let headers = String::from_utf8_lossy(&bytes[..end]);
            let length: usize = headers
                .lines()
                .find_map(|line| {
                    line.to_lowercase()
                        .strip_prefix("content-length:")
                        .map(|s| s.trim().parse().unwrap())
                })
                .unwrap();
            if bytes.len() >= end + 4 + length {
                return serde_json::from_slice(&bytes[end + 4..end + 4 + length]).unwrap();
            }
        }
    }
}
async fn fixture(
    actions: Vec<Value>,
    hook: Option<Hook>,
) -> (
    String,
    tokio::sync::oneshot::Sender<()>,
    tokio::task::JoinHandle<Vec<Value>>,
) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let (stop, mut stopped) = tokio::sync::oneshot::channel();
    let server = tokio::spawn(async move {
        let mut requests = vec![];
        for (index, action) in actions.into_iter().enumerate() {
            let (mut socket, _) = tokio::select! {biased; _=&mut stopped=>break, accepted=listener.accept()=>accepted.unwrap()};
            let value = request(&mut socket).await;
            assert_eq!(value["model"], "navigation-fixture");
            requests.push(value);
            if let Some(hook) = &hook {
                hook(index);
            }
            let body = json!({"choices":[{"message":{"content":action.to_string()}}]}).to_string();
            socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).await.unwrap();
        }
        requests
    });
    (url, stop, server)
}
fn goal(project: &str, text: &str) -> AgentGoal {
    AgentGoal {
        goal: text.into(),
        project_id: Some(project.into()),
        workspace_memory: false,
        model_id: "fixture-model".into(),
        allow_web: false,
        research_template_mode: None,
        research_template_id: None,
        plan_template_mode: None,
        plan_template_id: None,
    }
}
fn run(engine: &Engine, project: &str, text: &str, skills: bool) -> AgentRun {
    let selections = if skills {
        engine
            .list_agent_skills()
            .unwrap()
            .into_iter()
            .filter(|s| s.id == "next-step-check")
            .map(|s| AgentSkillSelection {
                id: s.id,
                expected_revision: s.revision,
                expected_content_digest: s.content_digest,
            })
            .collect()
    } else {
        vec![]
    };
    engine
        .create_agent_run_with_skills(goal(project, text), false, &[], None, &selections)
        .unwrap()
}
fn page(engine: &Engine, title: &str, body: &str) -> sthira_core::Artifact {
    engine
        .create_artifact(
            ArtifactType::Note,
            Authorship::User,
            Some(title),
            body,
            None,
        )
        .unwrap()
}
fn receipt(engine: &Engine, id: &str) -> Option<String> {
    use rusqlite::OptionalExtension;
    engine
        .db()
        .reader()
        .unwrap()
        .query_row(
            "SELECT payload FROM agent_run_skill_receipts WHERE run_id=?1",
            [id],
            |r| r.get(0),
        )
        .optional()
        .unwrap()
}
fn result_without_reuse(result: &Value) -> Value {
    let mut result = result.clone();
    result.as_object_mut().unwrap().remove("reused");
    result
        .as_object_mut()
        .unwrap()
        .remove("reused_from_sequence");
    result
}
fn project_member_ids(result: &Value) -> BTreeSet<String> {
    result["members"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["artifact_id"].as_str().unwrap().to_owned())
        .collect()
}
fn finish(pages: &[sthira_core::Artifact]) -> Value {
    let summary = pages
        .iter()
        .map(|p| {
            format!(
                "{} [{}](sthira://artifact/{})",
                p.content_md,
                p.title.as_deref().unwrap(),
                p.id
            )
        })
        .collect::<Vec<_>>()
        .join(" ");
    json!({"type":"finish","summary":format!("Facts: {summary} Coverage: the requested saved page bodies were read completely. No further action is needed."),"handoff":"Review the cited evidence. No further action is needed."})
}

// A model that ignores schema narrowing must not turn an already answered project
// lookup back into new work merely because a useful page read happened between attempts.
#[tokio::test]
async fn skill_navigation_reuses_project_lookups_across_intervening_body_reads() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let project = engine.create_project("Cedar trial", None).unwrap();
    let pages = (1..=3)
        .map(|n| {
            page(
                &engine,
                &format!("Cedar source {n}"),
                &format!("Saved fact {n}. No launch date is recorded."),
            )
        })
        .collect::<Vec<_>>();
    for p in &pages {
        engine
            .attach_artifact(&project.id, &p.id, "user_explicit", None)
            .unwrap();
    }
    let originals = pages
        .iter()
        .map(|p| serde_json::to_value(p).unwrap())
        .collect::<Vec<_>>();
    let lookup = json!({"type":"search_projects","query":"Cedar trial"});
    let actions = vec![
        lookup.clone(),
        lookup.clone(),
        json!({"type":"read_page","artifact_id":pages[0].id}),
        lookup.clone(),
        json!({"type":"read_page","artifact_id":pages[1].id}),
        lookup,
        json!({"type":"read_page","artifact_id":pages[2].id}),
        finish(&pages),
    ];
    let (url, stop, server) = fixture(actions, None).await;
    configure(&engine, &url);
    let queued = run(&engine,&project.id,"Review the three saved Cedar source pages. Cite their recorded facts, preserve unknown dates and keep suggestions advisory.",true);
    let frozen = receipt(&engine, &queued.id);
    let finished = engine
        .execute_agent_run(&queued.id, &CancellationToken::new())
        .await
        .unwrap();
    let _ = stop.send(());
    let requests = server.await.unwrap();
    assert_eq!(finished.status, "completed", "{:?}", finished.error);
    assert_eq!(
        finished.steps.len(),
        8,
        "Reuse must preserve raw model attempts and the existing eight-attempt ceiling"
    );
    let expected = json!({"projects":[{"project_id":project.id,"name":"Cedar trial","status":"active"}],"limit":20});
    assert_eq!(finished.steps[0].result, expected);
    for index in [1, 3, 5] {
        assert_eq!(
            finished.steps[index].result["reused"],
            true,
            "unchanged lookup at sequence{} must be reused even after intervening reads",
            index + 1
        );
        assert_eq!(finished.steps[index].result["reused_from_sequence"], 1);
        assert_eq!(
            result_without_reuse(&finished.steps[index].result),
            expected
        );
    }
    let remaining = requests
        .iter()
        .map(|r| {
            serde_json::from_str::<Value>(r["messages"][1]["content"].as_str().unwrap()).unwrap()
                ["actions_remaining"]
                .as_u64()
                .unwrap()
        })
        .collect::<Vec<_>>();
    assert_eq!(
        remaining,
        vec![8, 7, 6, 5, 4, 3, 2, 1],
        "Reused attempts must not quietly expand the original model-action budget"
    );
    assert_eq!(receipt(&engine, &queued.id), frozen);
    for (p, original) in pages.iter().zip(&originals) {
        assert_eq!(
            serde_json::to_value(engine.get_artifact(&p.id).unwrap()).unwrap(),
            *original
        );
    }
    drop(engine);
    let reopened = open(temp.path());
    let history = reopened.agent_run(&queued.id).unwrap();
    assert_eq!(history.goal, queued.goal);
    assert_eq!(
        serde_json::to_value(history.steps).unwrap(),
        serde_json::to_value(finished.steps).unwrap()
    );
    assert_eq!(receipt(&reopened, &queued.id), frozen);
}

#[tokio::test]
async fn no_skill_navigation_keeps_the_original_results_and_eight_attempt_budget() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let project = engine.create_project("Cedar trial", None).unwrap();
    let pages = (1..=3)
        .map(|n| {
            page(
                &engine,
                &format!("Cedar source {n}"),
                &format!("Saved fact {n}."),
            )
        })
        .collect::<Vec<_>>();
    for p in &pages {
        engine
            .attach_artifact(&project.id, &p.id, "user_explicit", None)
            .unwrap();
    }
    let lookup = json!({"type":"search_projects","query":"Cedar trial"});
    let (url, stop, server) = fixture(
        vec![
            lookup.clone(),
            lookup.clone(),
            json!({"type":"read_page","artifact_id":pages[0].id}),
            lookup.clone(),
            json!({"type":"read_page","artifact_id":pages[1].id}),
            lookup,
            json!({"type":"read_page","artifact_id":pages[2].id}),
            finish(&pages),
        ],
        None,
    )
    .await;
    configure(&engine, &url);
    let queued = run(
        &engine,
        &project.id,
        "Review the three saved Cedar source pages using saved evidence.",
        false,
    );
    let finished = engine
        .execute_agent_run(&queued.id, &CancellationToken::new())
        .await
        .unwrap();
    let _ = stop.send(());
    let requests = server.await.unwrap();
    assert_eq!(finished.status, "completed", "{:?}", finished.error);
    assert_eq!(finished.steps.len(), 8);
    for step in &finished.steps {
        assert!(step.result.get("reused").is_none());
    }
    assert!(receipt(&engine, &queued.id).is_none());
    let remaining = requests
        .iter()
        .map(|r| {
            serde_json::from_str::<Value>(r["messages"][1]["content"].as_str().unwrap()).unwrap()
                ["actions_remaining"]
                .as_u64()
                .unwrap()
        })
        .collect::<Vec<_>>();
    assert_eq!(remaining, vec![8, 7, 6, 5, 4, 3, 2, 1]);
}

#[tokio::test]
async fn changed_project_basis_refreshes_navigation_then_reuses_the_new_snapshot() {
    for membership_change in [false, true] {
        let temp = tempfile::tempdir().unwrap();
        let engine = open(temp.path());
        let project = engine.create_project("Cedar changes", None).unwrap();
        engine
            .set_project_purpose(&project.id, "Original recorded purpose")
            .unwrap();
        let a = page(
            &engine,
            "Cedar first",
            "The first saved fact remains recorded.",
        );
        let b = page(
            &engine,
            "Cedar second",
            "The second saved fact is now in this project.",
        );
        engine
            .attach_artifact(&project.id, &a.id, "user_explicit", None)
            .unwrap();
        let read = json!({"type":"read_project","project_id":project.id,"offset":0});
        let worker = engine.clone();
        let project_id = project.id.clone();
        let b_id = b.id.clone();
        let hook: Hook = Arc::new(move |index| {
            if index == 2 {
                if membership_change {
                    worker
                        .attach_artifact(&project_id, &b_id, "user_explicit", None)
                        .unwrap();
                } else {
                    worker
                        .set_project_purpose(&project_id, "Changed recorded purpose")
                        .unwrap();
                }
            }
        });
        let final_pages = if membership_change {
            vec![a.clone(), b.clone()]
        } else {
            vec![a.clone()]
        };
        let second_page = if membership_change { &b.id } else { &a.id };
        let (url, stop, server) = fixture(
            vec![
                read.clone(),
                json!({"type":"read_page","artifact_id":a.id}),
                read.clone(),
                json!({"type":"read_page","artifact_id":second_page}),
                read,
                finish(&final_pages),
            ],
            Some(hook),
        )
        .await;
        configure(&engine, &url);
        let queued=run(&engine,&project.id,"Review the currently attached Cedar pages, including owner changes made during the review. Cite saved bodies.",true);
        let finished = engine
            .execute_agent_run(&queued.id, &CancellationToken::new())
            .await
            .unwrap();
        let _ = stop.send(());
        server.await.unwrap();
        assert_eq!(finished.status, "completed", "{:?}", finished.error);
        assert_eq!(
            finished.steps[0].result["purpose"],
            "Original recorded purpose"
        );
        assert_eq!(
            project_member_ids(&finished.steps[0].result),
            BTreeSet::from([a.id.clone()])
        );
        assert_eq!(
            finished.steps[2].result["purpose"],
            if membership_change {
                "Original recorded purpose"
            } else {
                "Changed recorded purpose"
            }
        );
        let expected_members = if membership_change {
            BTreeSet::from([a.id.clone(), b.id.clone()])
        } else {
            BTreeSet::from([a.id.clone()])
        };
        assert_eq!(
            project_member_ids(&finished.steps[2].result),
            expected_members
        );
        assert!(
            finished.steps[2].result.get("reused").is_none(),
            "A purpose-only or membership-only change must invalidate the previous lookup"
        );
        assert_eq!(finished.steps[4].result["reused"], true);
        assert_eq!(finished.steps[4].result["reused_from_sequence"], 3);
        assert_eq!(
            result_without_reuse(&finished.steps[4].result),
            finished.steps[2].result
        );
        assert_eq!(engine.get_artifact(&a.id).unwrap().content_md, a.content_md);
        assert_eq!(engine.get_artifact(&b.id).unwrap().content_md, b.content_md);
    }
}

#[tokio::test]
async fn project_pagination_offsets_are_distinct_navigation_results() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let project = engine.create_project("Cedar catalogue", None).unwrap();
    let mut ids = BTreeSet::new();
    for n in 1..=21 {
        let p = page(
            &engine,
            &format!("Cedar entry {n}"),
            "This body was not requested for review.",
        );
        engine
            .attach_artifact(&project.id, &p.id, "user_explicit", None)
            .unwrap();
        ids.insert(p.id);
    }
    let (url,stop,server)=fixture(vec![json!({"type":"read_project","project_id":project.id,"offset":0}),json!({"type":"read_project","project_id":project.id,"offset":20}),json!({"type":"finish","summary":"Facts: The selected project has 21 saved member pages. Coverage: only paginated membership metadata was read; no page-body facts are claimed.","handoff":"Review the member list. No further action is needed."})],None).await;
    configure(&engine, &url);
    let queued=run(&engine,&project.id,"Count saved project member pages using paginated membership metadata only. Do not interpret page bodies or create anything.",true);
    let finished = engine
        .execute_agent_run(&queued.id, &CancellationToken::new())
        .await
        .unwrap();
    let _ = stop.send(());
    server.await.unwrap();
    assert_eq!(finished.status, "completed", "{:?}", finished.error);
    assert_eq!(
        finished.steps[0].result["members"]
            .as_array()
            .unwrap()
            .len(),
        20
    );
    assert_eq!(finished.steps[0].result["next_offset"], 20);
    assert_eq!(
        finished.steps[1].result["members"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert!(finished.steps[1].result["next_offset"].is_null());
    assert!(finished.steps[1].result.get("reused").is_none());
    let seen = project_member_ids(&finished.steps[0].result)
        .union(&project_member_ids(&finished.steps[1].result))
        .cloned()
        .collect::<BTreeSet<_>>();
    assert_eq!(seen, ids);
}

#[tokio::test]
async fn changed_source_body_is_reread_as_current_evidence() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let project = engine.create_project("Cedar version", None).unwrap();
    let source = page(
        &engine,
        "Cedar source",
        "The draft is an earlier proposal, not a decision.",
    );
    engine
        .attach_artifact(&project.id, &source.id, "user_explicit", None)
        .unwrap();
    let worker = engine.clone();
    let id = source.id.clone();
    let hook: Hook = Arc::new(move |index| {
        if index == 1 {
            worker
                .update_artifact(
                    &id,
                    "The current recorded decision is a one-week trial.",
                    Actor::User,
                    None,
                )
                .unwrap();
        }
    });
    let read = json!({"type":"read_page","artifact_id":source.id});
    let (url,stop,server)=fixture(vec![read.clone(),read,json!({"type":"finish","summary":format!("Facts: The current recorded decision is a one-week trial. [Cedar source](sthira://artifact/{}) Coverage: the current complete page was read after its update.",source.id),"handoff":"Review the current saved decision."})],Some(hook)).await;
    configure(&engine, &url);
    let queued = run(
        &engine,
        &project.id,
        "Review the current saved Cedar decision, rereading if the owner changes it.",
        true,
    );
    let finished = engine
        .execute_agent_run(&queued.id, &CancellationToken::new())
        .await
        .unwrap();
    let _ = stop.send(());
    server.await.unwrap();
    assert_eq!(finished.status, "completed", "{:?}", finished.error);
    assert_eq!(
        finished.steps[0].result["content_md"],
        "The draft is an earlier proposal, not a decision."
    );
    assert_eq!(
        finished.steps[1].result["content_md"],
        "The current recorded decision is a one-week trial."
    );
    assert_ne!(
        finished.steps[0].result["content_hash"],
        finished.steps[1].result["content_hash"]
    );
    assert!(finished.steps[1].result.get("reused").is_none());
    assert_eq!(engine.get_artifact(&source.id).unwrap().version, 2);
    assert!(matches!(
        finished.steps[1].action,
        AgentAction::ReadPage { .. }
    ));
}

#[tokio::test]
async fn search_projects_refreshes_after_name_and_status_change_then_reuses_current_result() {
    for (change, name, status) in [
        ("name", "Cedar renamed", "active"),
        ("status", "Cedar original", "paused"),
    ] {
        let temp = tempfile::tempdir().unwrap();
        let engine = open(temp.path());
        let project = engine.create_project("Cedar original", None).unwrap();
        let lookup = json!({"type":"search_projects","query":"Cedar"});
        let worker = engine.clone();
        let project_id = project.id.clone();
        // Simulate an external committed edit during the model response. Time and
        // unrelated revision markers stay fixed; neither may stand in for domain state.
        let hook: Hook = Arc::new(move |index| {
            if index == 2 {
                worker
                    .db()
                    .writer()
                    .execute(
                        "UPDATE projects SET name=?2,status=?3 WHERE id=?1",
                        rusqlite::params![project_id, name, status],
                    )
                    .unwrap();
            }
        });
        let (url,stop,server)=fixture(vec![lookup.clone(),json!({"type":"read_project","project_id":project.id,"offset":0}),lookup.clone(),lookup,json!({"type":"finish","summary":format!("Facts: The selected project is named {name} and its saved status is {status}. Coverage: project metadata only; no page-body facts are claimed."),"handoff":"Review the project metadata. No further action is needed."})],Some(hook)).await;
        configure(&engine, &url);
        let queued=run(&engine,&project.id,"Report this project's current name and saved status using project metadata only. Do not interpret page bodies.",true);
        let frozen = receipt(&engine, &queued.id);
        let finished = engine
            .execute_agent_run(&queued.id, &CancellationToken::new())
            .await
            .unwrap();
        let _ = stop.send(());
        server.await.unwrap();
        assert_eq!(finished.status, "completed", "{:?}", finished.error);
        assert_eq!(
            finished.steps[0].result,
            json!({"projects":[{"project_id":project.id,"name":"Cedar original","status":"active"}],"limit":20})
        );
        let current =
            json!({"projects":[{"project_id":project.id,"name":name,"status":status}],"limit":20});
        assert_eq!(
            finished.steps[2].result, current,
            "A {change}-only change must refresh the lookup while timestamps stay fixed"
        );
        assert_eq!(finished.steps[3].result["reused"], true);
        assert_eq!(finished.steps[3].result["reused_from_sequence"], 3);
        assert_eq!(result_without_reuse(&finished.steps[3].result), current);
        assert_eq!(receipt(&engine, &queued.id), frozen);
    }
}

#[tokio::test]
async fn complete_page_reads_are_reused_only_until_the_saved_version_changes() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let project = engine.create_project("Cedar version reuse", None).unwrap();
    let source = page(
        &engine,
        "Cedar source",
        "The earlier proposal is not a recorded decision.",
    );
    engine
        .attach_artifact(&project.id, &source.id, "user_explicit", None)
        .unwrap();
    let worker = engine.clone();
    let id = source.id.clone();
    let hook: Hook = Arc::new(move |index| {
        if index == 2 {
            worker
                .update_artifact(
                    &id,
                    "The current recorded decision is a one-week trial.",
                    Actor::User,
                    None,
                )
                .unwrap();
        }
    });
    let read = json!({"type":"read_page","artifact_id":source.id});
    let (url,stop,server)=fixture(vec![read.clone(),read.clone(),read.clone(),read,json!({"type":"finish","summary":format!("Facts: The current recorded decision is a one-week trial. [Cedar source](sthira://artifact/{}) Coverage: the complete current source was reread after its saved version changed.",source.id),"handoff":"Review the current saved decision."})],Some(hook)).await;
    configure(&engine, &url);
    let queued=run(&engine,&project.id,"Review the current Cedar decision; reuse unchanged complete evidence and reread it if the owner changes the saved page.",true);
    let frozen = receipt(&engine, &queued.id);
    let finished = engine
        .execute_agent_run(&queued.id, &CancellationToken::new())
        .await
        .unwrap();
    let _ = stop.send(());
    server.await.unwrap();
    assert_eq!(finished.status, "completed", "{:?}", finished.error);
    assert_eq!(
        finished.steps[0].result["content_md"],
        "The earlier proposal is not a recorded decision."
    );
    assert_eq!(finished.steps[1].result["reused"], true);
    assert_eq!(finished.steps[1].result["reused_from_sequence"], 1);
    assert_eq!(
        result_without_reuse(&finished.steps[1].result),
        finished.steps[0].result
    );
    assert_eq!(
        finished.steps[2].result["content_md"],
        "The current recorded decision is a one-week trial."
    );
    assert!(
        finished.steps[2].result.get("reused").is_none(),
        "A changed saved version must not replay the old body"
    );
    assert_ne!(
        finished.steps[2].result["content_hash"],
        finished.steps[0].result["content_hash"]
    );
    assert_eq!(finished.steps[3].result["reused"], true);
    assert_eq!(finished.steps[3].result["reused_from_sequence"], 3);
    assert_eq!(
        result_without_reuse(&finished.steps[3].result),
        finished.steps[2].result
    );
    assert_eq!(engine.get_artifact(&source.id).unwrap().version, 2);
    assert_eq!(receipt(&engine, &queued.id), frozen);
}

#[tokio::test]
async fn search_reuses_matches_but_refreshes_after_saved_title_or_body_changes() {
    for title_change in [true, false] {
        let temp = tempfile::tempdir().unwrap();
        let engine = open(temp.path());
        let project = engine.create_project("Cedar search", None).unwrap();
        let source = page(&engine, "Cedar old title", "Needle from the earlier draft.");
        engine
            .attach_artifact(&project.id, &source.id, "user_explicit", None)
            .unwrap();
        let worker = engine.clone();
        let source_id = source.id.clone();
        let project_id = project.id.clone();
        let hook: Hook = Arc::new(move |index| {
            if index == 2 {
                worker
                    .save_artifact(
                        &source_id,
                        SaveArtifactRequest {
                            content_md: if title_change {
                                "Needle from the earlier draft."
                            } else {
                                "The sender remains unconfigured."
                            },
                            title: if title_change {
                                Some("Cedar current title")
                            } else {
                                None
                            },
                            actor: Actor::User,
                            context_project_id: Some(&project_id),
                            authorship: None,
                            is_unfinished_draft: None,
                        },
                    )
                    .unwrap();
            }
        });
        let search = json!({"type":"search","query":"needle"});
        let final_summary = if title_change {
            "Facts: The text search now returns Cedar current title. Coverage: saved-page identity and title metadata only; no full page-body review was requested."
        } else {
            "Facts: The text search now returns no saved page matches. Coverage: saved-page search metadata only; no full page-body review was requested."
        };
        let (url,stop,server)=fixture(vec![search.clone(),search.clone(),search.clone(),search,json!({"type":"finish","summary":final_summary,"handoff":"Review the current search results. No further action is needed."})],Some(hook)).await;
        configure(&engine, &url);
        let queued=run(&engine,&project.id,"List current matching saved-page identities and titles for the text query needle. Use search metadata only; do not interpret page-body facts.",true);
        let frozen = receipt(&engine, &queued.id);
        let finished = engine
            .execute_agent_run(&queued.id, &CancellationToken::new())
            .await
            .unwrap();
        let _ = stop.send(());
        server.await.unwrap();
        assert_eq!(finished.status, "completed", "{:?}", finished.error);
        let original =
            json!({"saved_pages":[{"artifact_id":source.id,"title":"Cedar old title"}],"limit":20});
        assert_eq!(finished.steps[0].result, original);
        assert_eq!(finished.steps[1].result["reused"], true);
        assert_eq!(finished.steps[1].result["reused_from_sequence"], 1);
        assert_eq!(result_without_reuse(&finished.steps[1].result), original);
        let current = if title_change {
            json!({"saved_pages":[{"artifact_id":source.id,"title":"Cedar current title"}],"limit":20})
        } else {
            json!({"saved_pages":[],"limit":20})
        };
        assert_eq!(finished.steps[2].result,current,"A title-only or body-only save during the model response must invalidate the prior search basis");
        assert_eq!(finished.steps[3].result["reused"], true);
        assert_eq!(finished.steps[3].result["reused_from_sequence"], 3);
        assert_eq!(result_without_reuse(&finished.steps[3].result), current);
        assert_eq!(receipt(&engine, &queued.id), frozen);
        assert_eq!(engine.get_artifact(&source.id).unwrap().version, 2);
    }
}

#[tokio::test]
async fn reference_navigation_refreshes_after_addition_and_scope_detachment_without_cached_leaks() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let project = engine.create_project("Cedar references", None).unwrap();
    let a = page(&engine, "Cedar anchor", "The anchor body stays unchanged.");
    let b = page(
        &engine,
        "Cedar prior endpoint",
        "The prior endpoint body stays unchanged.",
    );
    let c = page(
        &engine,
        "Cedar current endpoint",
        "The current endpoint body stays unchanged.",
    );
    let hidden = page(
        &engine,
        "Hidden endpoint CANARY-846",
        "Private endpoint body CANARY-847.",
    );
    for source in [&a, &b, &c] {
        engine
            .attach_artifact(&project.id, &source.id, "user_explicit", None)
            .unwrap();
    }
    let endpoint = |id: &str| EntityRef {
        kind: EntityKind::Artifact,
        id: id.into(),
    };
    let old_reference = engine
        .create_workspace_reference(&endpoint(&a.id), &endpoint(&b.id))
        .unwrap();
    let hidden_reference = engine
        .create_workspace_reference(&endpoint(&a.id), &endpoint(&hidden.id))
        .unwrap();
    let worker = engine.clone();
    let project_id = project.id.clone();
    let a_id = a.id.clone();
    let b_id = b.id.clone();
    let c_id = c.id.clone();
    let hook: Hook = Arc::new(move |index| {
        if index == 2 {
            worker
                .create_workspace_reference(
                    &EntityRef {
                        kind: EntityKind::Artifact,
                        id: a_id.clone(),
                    },
                    &EntityRef {
                        kind: EntityKind::Artifact,
                        id: c_id.clone(),
                    },
                )
                .unwrap();
        }
        if index == 4 {
            worker.detach_artifact(&project_id, &b_id).unwrap();
        }
    });
    let read = json!({"type":"read_connections","artifact_id":a.id,"offset":0});
    let (url,stop,server)=fixture(vec![read.clone(),read.clone(),read.clone(),read.clone(),read.clone(),read,json!({"type":"finish","summary":"Facts: One explicit page-to-page reference is currently visible within the selected project. Coverage: reference identity metadata only; no page bodies were reviewed.","handoff":"Review the currently visible reference. No further action is needed."})],Some(hook)).await;
    configure(&engine, &url);
    let queued=run(&engine,&project.id,"List currently visible explicit reference identities for the selected Cedar anchor page. Use connection metadata only and preserve project-scope visibility.",true);
    let frozen = receipt(&engine, &queued.id);
    let finished = engine
        .execute_agent_run(&queued.id, &CancellationToken::new())
        .await
        .unwrap();
    let _ = stop.send(());
    let requests = server.await.unwrap();
    assert_eq!(finished.status, "completed", "{:?}", finished.error);
    let targets = |value: &Value| {
        value["references"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["target_id"].as_str().unwrap().to_owned())
            .collect::<BTreeSet<_>>()
    };
    assert_eq!(
        targets(&finished.steps[0].result),
        BTreeSet::from([b.id.clone()])
    );
    assert_eq!(
        finished.steps[0].result["references"][0]["reference_id"],
        old_reference
    );
    assert_eq!(finished.steps[1].result["reused"], true);
    assert_eq!(finished.steps[1].result["reused_from_sequence"], 1);
    assert_eq!(
        result_without_reuse(&finished.steps[1].result),
        finished.steps[0].result
    );
    assert!(finished.steps[2].result.get("reused").is_none());
    assert_eq!(
        targets(&finished.steps[2].result),
        BTreeSet::from([b.id.clone(), c.id.clone()])
    );
    assert_eq!(finished.steps[3].result["reused"], true);
    assert_eq!(finished.steps[3].result["reused_from_sequence"], 3);
    assert_eq!(
        result_without_reuse(&finished.steps[3].result),
        finished.steps[2].result
    );
    assert!(
        finished.steps[4].result.get("reused").is_none(),
        "Removing an endpoint from scope must refresh the connections result before reuse"
    );
    assert_eq!(
        targets(&finished.steps[4].result),
        BTreeSet::from([c.id.clone()])
    );
    assert_eq!(finished.steps[5].result["reused"], true);
    assert_eq!(finished.steps[5].result["reused_from_sequence"], 5);
    assert_eq!(
        result_without_reuse(&finished.steps[5].result),
        finished.steps[4].result
    );
    for step in &finished.steps[..6] {
        let text = step.result.to_string();
        assert!(!text.contains(&hidden.id));
        assert!(!text.contains(&hidden_reference));
        assert!(!text.contains("CANARY-846"));
        assert!(!text.contains("CANARY-847"));
    }
    for step in &finished.steps[4..6] {
        assert!(
            !step.result.to_string().contains(&b.id),
            "A newly out-of-scope endpoint must not leak through a cached response"
        );
    }
    // The hidden endpoint must not leave the trusted tool boundary at all,
    // including through subsequent history, scope context or schema guidance.
    // Previously visible B may remain in raw history after its later detachment.
    for outbound in &requests {
        let prompt = outbound.to_string();
        assert!(!prompt.contains(&hidden.id));
        assert!(!prompt.contains(hidden.title.as_deref().unwrap()));
        assert!(!prompt.contains(&hidden.content_md));
        assert!(!prompt.contains("CANARY-846"));
        assert!(!prompt.contains("CANARY-847"));
    }
    assert_eq!(receipt(&engine, &queued.id), frozen);
    for source in [&a, &b, &c, &hidden] {
        assert_eq!(
            engine.get_artifact(&source.id).unwrap().content_md,
            source.content_md
        );
        assert_eq!(engine.get_artifact(&source.id).unwrap().version, 1);
    }
    assert_eq!(
        engine
            .db()
            .reader()
            .unwrap()
            .query_row("SELECT count(*) FROM workspace_links", [], |r| r
                .get::<_, i64>(0))
            .unwrap(),
        3,
        "Scope detachment must not delete the stored references"
    );
}

// Some local providers accept only the ordinary action union. Redundant-read
// guidance belongs in the prompt and the host, not negative schema operators.
#[tokio::test]
async fn skill_navigation_guidance_keeps_wire_schema_simple_and_runtime_reuse() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let project = engine.create_project("Cedar schema", None).unwrap();
    let source = page(
        &engine,
        "Cedar schema source",
        "The saved trial decision is one week. No launch date is recorded.",
    );
    engine
        .attach_artifact(&project.id, &source.id, "user_explicit", None)
        .unwrap();
    let original = serde_json::to_value(&source).unwrap();
    let lookup = json!({"type":"search_projects","query":"Cedar schema"});
    let (url, stop, server) = fixture(
        vec![
            lookup.clone(),
            lookup.clone(),
            json!({"type":"read_page","artifact_id":source.id}),
            finish(std::slice::from_ref(&source)),
        ],
        None,
    )
    .await;
    configure(&engine, &url);
    let queued = run(
        &engine,
        &project.id,
        &format!(
            "Review the saved Cedar decision, cite the source, and preserve unknown dates. Source: sthira://artifact/{}",
            source.id
        ),
        true,
    );
    let frozen = receipt(&engine, &queued.id);
    let finished = engine
        .execute_agent_run(&queued.id, &CancellationToken::new())
        .await
        .unwrap();
    let _ = stop.send(());
    let requests = server.await.unwrap();
    assert_eq!(finished.status, "completed", "{:?}", finished.error);
    assert_eq!(finished.steps.len(), 4);
    assert_eq!(finished.steps[1].result["reused"], true);
    assert_eq!(finished.steps[1].result["reused_from_sequence"], 1);
    assert_eq!(
        result_without_reuse(&finished.steps[1].result),
        finished.steps[0].result
    );
    let second_prompt: Value =
        serde_json::from_str(requests[1]["messages"][1]["content"].as_str().unwrap()).unwrap();
    assert_eq!(
        second_prompt["completed_navigation"]["reads"],
        json!([{"action":lookup,"sequence":1}])
    );
    assert!(second_prompt["completed_navigation"]["instruction"]
        .as_str()
        .is_some_and(|instruction| !instruction.trim().is_empty()));
    assert_eq!(receipt(&engine, &queued.id), frozen);
    assert_eq!(
        serde_json::to_value(engine.get_artifact(&source.id).unwrap()).unwrap(),
        original
    );
    for (index, outbound) in requests.iter().enumerate() {
        assert_eq!(outbound["response_format"]["type"], "json_schema");
        let schema = &outbound["response_format"]["json_schema"]["schema"];
        assert!(schema["oneOf"]
            .as_array()
            .is_some_and(|choices| !choices.is_empty()));
        let encoded_schema = schema.to_string();
        let system = outbound["messages"][0]["content"].as_str().unwrap();
        for keyword in ["allOf", "not", "anyOf"] {
            let key = format!("\"{keyword}\":");
            assert!(
                !encoded_schema.contains(&key),
                "request {} reintroduced provider-incompatible negative schema operator {keyword}",
                index + 1
            );
            assert!(
                !system.contains(&key),
                "request {} embedded negative schema operator {keyword} in the system schema",
                index + 1
            );
        }
    }
}

// Repeating a name search before identities are discovered must not strand a
// selected-project review with only finish while its first member read is pending.
#[tokio::test]
async fn skill_navigation_recovery_keeps_unperformed_selected_project_read_available() {
    let temp = tempfile::tempdir().unwrap();
    let engine = open(temp.path());
    let project = engine.create_project("Cedar discovery", None).unwrap();
    let source = page(
        &engine,
        "Cedar discovered source",
        "The current recorded decision is a one-week trial. No launch is recorded.",
    );
    engine
        .attach_artifact(&project.id, &source.id, "user_explicit", None)
        .unwrap();
    let original = serde_json::to_value(&source).unwrap();
    let lookup = json!({"type":"search_projects","query":"Cedar discovery"});
    let read_project = json!({"type":"read_project","project_id":project.id,"offset":0});
    let choices = vec![
        lookup.clone(),
        lookup,
        read_project.clone(),
        json!({"type":"read_page","artifact_id":source.id}),
        finish(std::slice::from_ref(&source)),
    ];
    let (url, stop, server) = fixture(choices.clone(), None).await;
    configure(&engine, &url);
    let queued = run(
        &engine,
        &project.id,
        "Review the saved Cedar project decision. Read the relevant member page completely, cite its facts and preserve unknown launch status. Do not change saved pages.",
        true,
    );
    assert!(!queued.goal.contains("sthira://artifact/"));
    let frozen = receipt(&engine, &queued.id);
    let finished = engine
        .execute_agent_run(&queued.id, &CancellationToken::new())
        .await
        .unwrap();
    let _ = stop.send(());
    let requests = server.await.unwrap();
    assert_eq!(finished.status, "completed", "{:?}", finished.error);
    assert_eq!(finished.steps.len(), 5);
    assert_eq!(
        finished
            .steps
            .iter()
            .map(|step| serde_json::to_value(&step.action).unwrap())
            .collect::<Vec<_>>(),
        choices,
        "Runtime reuse must retain the provider's original choices as ordinary attempts"
    );
    assert_eq!(finished.steps[1].result["reused"], true);
    assert_eq!(finished.steps[1].result["reused_from_sequence"], 1);
    assert_eq!(
        project_member_ids(&finished.steps[2].result),
        BTreeSet::from([source.id.clone()])
    );
    assert_eq!(finished.steps[3].result["content_md"], source.content_md);
    assert_eq!(finished.steps[3].result["truncated"], false);
    let remaining = requests
        .iter()
        .map(|request| {
            serde_json::from_str::<Value>(request["messages"][1]["content"].as_str().unwrap())
                .unwrap()["actions_remaining"]
                .as_u64()
                .unwrap()
        })
        .collect::<Vec<_>>();
    assert_eq!(remaining, vec![8, 7, 6, 5, 4]);
    assert_eq!(receipt(&engine, &queued.id), frozen);
    assert_eq!(
        serde_json::to_value(engine.get_artifact(&source.id).unwrap()).unwrap(),
        original
    );
    let third_prompt: Value =
        serde_json::from_str(requests[2]["messages"][1]["content"].as_str().unwrap()).unwrap();
    assert!(!third_prompt["read_recovery"].is_null());
    assert_eq!(
        third_prompt["skill_progress"]["next_read_page_ids"],
        json!([])
    );
    assert_eq!(third_prompt["skill_progress"]["next_action"], read_project);
    assert!(third_prompt["available_actions"].as_array().unwrap().iter()
        .any(|action| action == "read_project"),
        "Recovery hid the selected project's unperformed member lookup before any source bodies were known");
    let schema_choices = requests[2]["response_format"]["json_schema"]["schema"]["oneOf"]
        .as_array()
        .unwrap();
    assert!(schema_choices.iter().any(|choice| {
        let tag = &choice["properties"]["type"];
        tag["const"] == "read_project" || tag["enum"][0] == "read_project"
    }), "Recovery guidance and the wire schema must both allow the first selected-project member read");
    drop(engine);
    let reopened = open(temp.path());
    let history = reopened.agent_run(&queued.id).unwrap();
    assert_eq!(history.goal, queued.goal);
    assert_eq!(
        serde_json::to_value(history.steps).unwrap(),
        serde_json::to_value(finished.steps).unwrap()
    );
    assert_eq!(receipt(&reopened, &queued.id), frozen);
}
