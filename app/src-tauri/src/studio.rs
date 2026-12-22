use super::{blocking, ctx, e, AppState, R};
use tauri::Manager;
use std::collections::{HashMap, HashSet};
use swytchdrive_core::{
    agent,
    drive::Item,
    job::Job,
    lease::Lease,
    plan::{Action, Mode, Plan},
    studio::{restrict, Library, Rule},
    vault,
};

#[tauri::command]
pub async fn studio_library() -> R<Library> {
    blocking(move || {
        Library::load(&ctx()?.data_dir).map_err(|_| "Cannot unlock the local rule library.".into())
    })
    .await
}

#[tauri::command]
pub async fn studio_validate() -> R<()> {
    blocking(move || {
        let c = ctx()?;
        let _lease = Lease::take(&c.data_dir).map_err(e)?;
        c.swy.validate_drive_policy(&c.methods).map_err(e)?;
        let listed = c.swy.run(&["policy", "list", "--json"]).map_err(|_| "Cannot list local policies.")?;
        let expected = c.methods.policies(swytchdrive_core::POLICIES);
        if runtime_rules(&listed)? != runtime_rules(&expected)? {
            return Err("CLI rules differ from the installed pack.".into());
        }
        Ok(())
    })
    .await
}

// CLI 2.28.3 emits empty optional strings. Fixtures are checked by policy validate.
fn runtime_rules(input: &str) -> R<serde_json::Value> {
    let mut v: serde_json::Value = serde_json::from_str(input).map_err(|_| "Invalid policy JSON.")?;
    let defaults = v["defaults"].as_object_mut().ok_or("Missing defaults.")?;
    for key in ["on_violation", "evaluation"] {
        if defaults.get(key).and_then(|x|x.as_str()) == Some("") { defaults.remove(key); }
    }
    for rule in v["policies"].as_array_mut().ok_or("Missing policies.")? {
        rule.as_object_mut().ok_or("Invalid policy.")?.remove("tests");
        if rule["action"]["message"] == "" {
            rule["action"].as_object_mut().ok_or("Invalid action.")?.remove("message");
        }
    }
    Ok(v)
}

#[tauri::command]
pub async fn studio_update(rule: Rule, operation: String, revision: String, replaces: Option<Rule>) -> R<Library> {
    blocking(move || {
        let c = ctx()?;
        let _lease = Lease::take(&c.data_dir).map_err(e)?;
        let mut library = Library::load(&c.data_dir).map_err(e)?;
        library.check_revision(&revision).map_err(e)?;
        if operation == "forget" {
            library.forget(&c.data_dir, &rule).map_err(e)?;
            return Ok(library);
        }
        if operation != "save" {
            if let Some(job) = Job::view(&c.data_dir).map_err(e)? {
                if job.needs_resume() {
                    return Err("Finish the active job before changing rules.".into());
                }
            }
            c.swy.validate_drive_policy(&c.methods).map_err(e)?;
        }
        match replaces {
            Some(old) if operation == "activate" => library.replace(&c.data_dir, &old, rule).map_err(e)?,
            _ => library.update(&c.data_dir, rule, &operation).map_err(e)?,
        }
        Ok(library)
    })
    .await
}

pub fn scoped(
    items: &[Item],
    select: &[String],
    copy: bool,
    per: HashMap<String, String>,
    rules: &[Rule],
) -> R<Plan> {
    if select.is_empty() {
        return Err("Select at least one file or folder.".into());
    }
    let ids: HashSet<_> = items.iter().map(|x| &x.id).collect();
    if select.iter().chain(per.keys()).any(|id| !ids.contains(id)) {
        return Err("Inventory changed. Review your selection.".into());
    }
    let mut modes = HashMap::new();
    let mut holds = HashMap::new();
    for (id, method) in per {
        match method.as_str() {
            "copy" => {
                modes.insert(id, Mode::Copy);
            }
            "transfer" => {
                modes.insert(id, Mode::Transfer);
            }
            "exclude" | "review" => {
                holds.insert(
                    id,
                    if method == "exclude" {
                        "Excluded manually"
                    } else {
                        "Held for review"
                    }
                    .to_string(),
                );
            }
            _ => return Err("Unknown method.".into()),
        }
    }
    let mut plan = Plan::build_with(
        items,
        select,
        if copy { Mode::Copy } else { Mode::Transfer },
        &modes,
    );
    restrict(&mut plan, items, rules, &holds).map_err(e)?;
    Ok(plan)
}

#[tauri::command]
pub async fn studio_preview(
    rule: Rule,
    select: Vec<String>,
    copy: bool,
    per: HashMap<String, String>,
    app: tauri::AppHandle,
) -> R<serde_json::Value> {
    rule.check().map_err(e)?;
    let library = studio_library().await?;
    blocking(move || {
        let state = app.state::<AppState>();
        let inventory = state.scan.lock().unwrap_or_else(|p| p.into_inner());
        let items = &inventory.items;
        let mut plan = scoped(items, &select, copy, per, &library.active)?;
        let eligible = |a: &Action| matches!(a, Action::Copy | Action::Transfer);
        let candidates: HashSet<_> = plan.items.iter().filter(|i| eligible(&i.action)).map(|i| i.item.id.clone()).collect();
        let before = candidates.len();
        restrict(&mut plan, items, &[rule], &HashMap::new()).map_err(e)?;
        let after = plan.count(eligible);
        let sample: Vec<_> = plan
            .items
            .iter()
            .filter(|i| candidates.contains(&i.item.id))
            .filter_map(|i| {
                if let Action::Skip(reason) = &i.action {
                    Some((&i.path, reason))
                } else {
                    None
                }
            })
            .take(25)
            .collect();
        Ok(
            serde_json::json!({"before":before,"after":after,"held":before-after,"sample":sample,"revision":library.revision}),
        )
    })
    .await
}

#[tauri::command]
pub async fn studio_suggest(which: String, instruction: String) -> R<Rule> {
    let a = agent::Agent::parse(&which).map_err(e)?;
    let key = vault::secret_get(a.key_name())
        .map_err(e)?
        .ok_or("Configure the assistant key first.")?;
    if instruction.trim().is_empty() || instruction.chars().count() > 2000 {
        return Err("Enter up to 2,000 characters.".into());
    }
    let prompt=format!("Return only one JSON draft with these exact fields. name and folder are strings up to 80 characters. type is Any/PDF/XLSX/JPG/DOCX/MP4. action is Any/Copy/Transfer. effect is Block/Review. No tools. Request: {instruction}");
    let answer = blocking(move || {
        agent::chat(a.default_url(), a.model(), &key, &serde_json::json!({}), &[("user".into(), prompt)])
            .map_err(|_| "Assistant unavailable.".to_string())
    })
    .await?;
    let rule: Rule = serde_json::from_str(&answer)
        .map_err(|_| "Assistant returned an invalid rule. Use the builder.")?;
    rule.check().map_err(e)?;
    Ok(rule)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cli_defaults_do_not_hide_changed_actions() {
        let base = r#"{"defaults":{},"policies":[{"action":{"type":"ALLOW"}}]}"#;
        let cli = r#"{"defaults":{"evaluation":""},"policies":[{"action":{"type":"ALLOW","message":""}}]}"#;
        assert_eq!(runtime_rules(base).unwrap(), runtime_rules(cli).unwrap());
        assert_ne!(runtime_rules(base).unwrap(), runtime_rules(&cli.replace("ALLOW","BLOCK")).unwrap());
        assert!(runtime_rules("{}").is_err());
    }

    #[test]
    fn scope_never_defaults_to_everything() {
        assert!(scoped(&[], &[], true, HashMap::new(), &[]).is_err());
        assert!(scoped(&[], &["old".into()], true, HashMap::new(), &[]).is_err());
    }

    #[test]
    fn inventory_counts_nested_items_and_honors_holds() {
        let root = Item {
            id: "r".into(),
            name: "root".into(),
            mime: swytchdrive_core::drive::FOLDER.into(),
            parents: vec!["outside".into()],
            bytes: 0,
            md5: None,
            owned_by_me: true,
            can_copy: true,
            modified: None,
            permission_ids: None,
            ..Default::default()
        };
        let child = Item {
            id: "c".into(),
            parents: vec!["r".into()],
            ..root.clone()
        };
        let file = Item {
            id: "f".into(),
            parents: vec!["c".into()],
            mime: "text/plain".into(),
            bytes: 20,
            ..root.clone()
        };
        let blocked = Item {
            id: "b".into(),
            can_copy: false,
            modified: None,
            permission_ids: None,
            owned_by_me: false,
            ..file.clone()
        };
        let mut scan = vec![root, child, file, blocked];
        let view = crate::scan_view(&scan).unwrap();
        assert_eq!((view.files, view.restricted, view.size.as_str()), (2, 1, "40 B"));
        let rows = view.top;
        assert_eq!(
            (rows.len(), rows[0].files, rows[0].restricted, rows[0].bytes),
            (1, 2, 1, 20)
        );
        assert_eq!(crate::inventory_rows(&scan, Some("c")).unwrap().len(), 2);
        let plan = scoped(
            &scan,
            &["r".into()],
            true,
            HashMap::from([
                ("c".into(), "review".into()),
                ("f".into(), "transfer".into()),
            ]),
            &[],
        )
        .unwrap();
        assert_eq!(plan.bytes(), 0);
        scan[0].parents = vec!["c".into()];
        assert!(crate::inventory_rows(&scan, None).is_err());
    }

    #[test]
    fn ten_thousand_files_match_scope_and_policy_totals() {
        let mut items = Vec::with_capacity(10100);
        for i in 0..100 {
            let root = Item {
                id: format!("dir{i}"),
                name: format!("Group {i}"),
                mime: swytchdrive_core::drive::FOLDER.into(),
                parents: vec![],
                bytes: 0,
                md5: None,
                owned_by_me: true,
                can_copy: true,
                modified: None,
                permission_ids: None,
                ..Default::default()
            };
            for j in 0..100 {
                items.push(Item {
                    id: format!("file{i}_{j}"),
                    name: format!("item{j}.{}", if j % 2 == 0 { "pdf" } else { "jpg" }),
                    parents: vec![root.id.clone()],
                    bytes: 500_000,
                    mime: "test".into(),
                    ..root.clone()
                });
            }
            items.push(root);
        }
        let start = std::time::Instant::now();
        let rows = crate::inventory_rows(&items, None).unwrap();
        assert_eq!(rows.len(), 100);
        assert!(rows.iter().all(|r| r.files == 100 && r.bytes == 50_000_000));
        let ids = rows.into_iter().map(|r| r.id).collect::<Vec<_>>();
        let rule=serde_json::from_value(serde_json::json!({"name":"PDF review","type":"PDF","action":"Copy","folder":"","effect":"Review"})).unwrap();
        let plan = scoped(
            &items,
            &ids,
            true,
            HashMap::from([
                ("dir0".into(), "exclude".into()),
                ("dir1".into(), "transfer".into()),
            ]),
            &[rule],
        )
        .unwrap();
        assert_eq!(plan.count(|a| *a == Action::Transfer), 100);
        assert_eq!(plan.count(|a| *a == Action::Copy), 4900);
        assert_eq!(plan.bytes(), 2_500_000_000);
        let job = Job::new(&plan, "source", "dest");
        let allowed = job.allowed_ids();
        assert_eq!(allowed.len(), 5000);
        assert!(!allowed.contains(&"file0_1"));
        assert!(!allowed.contains(&"file2_2"));
        eprintln!(
            "Synthetic inventory, policy and job construction: {:?}",
            start.elapsed()
        );
    }
}
