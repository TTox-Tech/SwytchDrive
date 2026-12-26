//! What a move still needs, and what a scanned source looks like.
//!
//! The app works out the next question itself, so asking in the right order does not depend on
//! which model is behind the agent. Both tools only read: nothing is saved, connected or started.
use super::*;
use std::collections::{HashMap, HashSet};

/// The services a move can start from or go to: the id the account form uses, and its name.
pub(super) const SERVICES: [(&str, &str); 8] = [
    ("google", "Google Drive"),
    ("aws", "Amazon S3"),
    ("r2", "Cloudflare R2"),
    ("oci", "Oracle Cloud Object Storage"),
    ("gcs", "Google Cloud Storage"),
    ("azure", "Azure Blob Storage"),
    ("other", "Other S3-compatible storage"),
    ("local", "A folder on this computer"),
];
const DRIVE: &str = "google";

pub(super) fn service_ids() -> Vec<&'static str> {
    SERVICES.iter().map(|s| s.0).collect()
}

fn service_name(id: &str) -> &'static str {
    SERVICES.iter().find(|s| s.0 == id).map_or("Storage", |s| s.1)
}

/// What the agent has understood so far. Everything is optional.
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Known {
    #[serde(default)]
    from: Option<String>,
    #[serde(default)]
    to: Option<String>,
    /// Names of saved storage accounts the person picked.
    #[serde(default)]
    source: Option<String>,
    #[serde(default)]
    destination: Option<String>,
}

/// A saved storage account, as far as the next question depends on it.
struct Store {
    name: String,
    kind: String,
    keys_missing: bool,
    allowed: bool,
}

/// What is on this device. `google` is asked only for a Drive move: it can cost a billed call.
struct Found {
    stores: Vec<Store>,
    google: [Option<String>; 2],
    scanned: bool,
}

fn ask(question: &str, field: Value, why: &str) -> Value {
    json!({"do": "ask_person", "with": {"question": question, "fields": [field]}, "why": why})
}

const SIDES: [(&str, &str, &str); 2] = [("source_account", "Source", "copy from"), ("dest_account", "Destination", "copy to")];

/// The one thing to do next. Every form in the answer is one `ask_person` accepts.
fn next(known: &Known, found: &Found) -> Result<Value> {
    for id in [&known.from, &known.to].into_iter().flatten() {
        ensure!(SERVICES.iter().any(|s| s.0 == id), "Unknown service. Use one of {:?}.", service_ids());
    }
    // A saved account the person named says which service it is.
    let named = |name: &Option<String>| -> Result<Option<&Store>> {
        name.as_ref().map(|n| found.stores.iter().find(|s| &s.name == n).context("No saved storage account by that name. Call list_setups for the names.")).transpose()
    };
    let stores = [named(&known.source)?, named(&known.destination)?];
    let mut kinds = [known.from.clone(), known.to.clone()];
    for (kind, store) in kinds.iter_mut().zip(&stores) {
        if let Some(s) = store {
            ensure!(kind.as_ref().is_none_or(|k| *k == s.kind), "{} is {}, not the service you gave.", s.name, service_name(&s.kind));
            *kind = Some(s.kind.clone());
        }
    }
    let (from, to) = match &kinds {
        [None, None] => {
            let options = ["Google Drive to Google Drive", "Amazon S3 to Cloudflare R2", "Between two other storage services", "I'm not sure, help me choose"];
            return Ok(ask("What do you want to move?", json!({"id": "move", "label": "Kind of move", "kind": "choice", "options": options}),
                "The kind of move decides which accounts are needed. Skip this when the person already said it."));
        }
        [Some(k), None] | [None, Some(k)] => {
            let first = kinds[0].is_none();
            if k == DRIVE {
                // Only Drive to Drive can run, so there is nothing to choose.
                (DRIVE.to_owned(), DRIVE.to_owned())
            } else {
                let options: Vec<&str> = SERVICES.iter().filter(|s| s.0 != DRIVE).map(|s| s.1).collect();
                return Ok(ask(if first { "Where are the files now?" } else { "Where should the copies go?" },
                    json!({"id": "service", "label": "Service", "kind": "choice", "options": options}), "One side of the move is still open."));
            }
        }
        [Some(a), Some(b)] => (a.clone(), b.clone()),
    };
    if (from == DRIVE) != (to == DRIVE) {
        return Ok(json!({"do": "tell_person", "say": "Moving between Google Drive and storage cannot run yet. Drive to Drive and storage to storage can.",
            "why": "Do not plan it. Offer the two kinds that work."}));
    }
    if from == DRIVE {
        for ((field, label, what), email) in SIDES.iter().zip(&found.google) {
            if email.is_none() {
                return Ok(ask(&format!("Which Google account should I {what}?"), json!({"id": field, "label": label, "kind": field, "options": [DRIVE]}),
                    "The form opens Google's sign-in in the browser. The answer comes back by itself."));
            }
        }
        return Ok(if found.scanned {
            json!({"do": "study_source", "why": "The source was scanned a short time ago. Study it, then suggest what to move and what to leave out."})
        } else {
            json!({"do": "scan_source", "why": "Both accounts are connected. Say which two they are, then scan."})
        });
    }
    ensure!(known.source.is_none() || known.source != known.destination, "The source and the destination are the same saved account. Ask for another one.");
    for (((field, label, what), store), kind) in SIDES.iter().zip(&stores).zip([&from, &to]) {
        let Some(s) = store else {
            let saved: Vec<&str> = found.stores.iter().filter(|s| s.kind == *kind).map(|s| s.name.as_str()).collect();
            let mut v = ask(&format!("Which {} account should I {what}?", service_name(kind)), json!({"id": field, "label": label, "kind": field, "options": [kind]}),
                "The form offers the saved accounts of this service first, then a new one. Use the account's name from the answer in the next call.");
            v["saved_already"] = json!(saved);
            return Ok(v);
        };
        if s.keys_missing {
            return Ok(ask(&format!("{} has no keys yet. Add them here.", s.name), json!({"id": "access", "label": "Storage access", "kind": "endpoint_keys", "options": [s.name]}),
                "The app keeps them in the keychain. You never see them."));
        }
    }
    if let Some(s) = stores[1].filter(|s| !s.allowed) {
        return Ok(json!({"do": "tell_person", "say": format!("Copies to {} are not allowed yet. Open Accounts, choose {} and allow it.", s.name, s.name),
            "why": "Only the person can allow a destination. Continue when they say it is done."}));
    }
    Ok(json!({"do": "draft_spec", "why": "Both accounts are ready. If the person did not say it, ask which folder to copy and whether anything stays out. Then save the move and build the plan."}))
}

pub(super) fn next_step(ctx: &Ctx, args: &Value) -> Result<Value> {
    let known: Known = serde_json::from_value(args.clone()).context("Give from, to, source and destination as text, or leave them out.")?;
    let approved = crate::objects_gate::destinations(&ctx.objects_swy()).unwrap_or_default();
    let stores = crate::endpoints::list(&ctx.data_dir).into_iter()
        .map(|e| Store { keys_missing: e.key_vars.iter().any(|v| crate::endpoints::credential(v).is_none()), allowed: approved.contains(&e.approval), name: e.name, kind: e.kind })
        .collect();
    let drive = [&known.from, &known.to].into_iter().flatten().any(|k| k == DRIVE);
    let (a, b) = if drive { accounts(ctx) } else { (None, None) };
    let found = Found { stores, google: [a.map(|x| x.email), b.map(|x| x.email)], scanned: drive && ctx.reusable_scan().is_some() };
    let mut out = json!({"next": next(&known, &found)?});
    if drive {
        out["google_accounts"] = json!({"source": found.google[0], "destination": found.google[1]});
    }
    if let Some(j) = Job::view(&ctx.data_dir)?.filter(|j| j.needs_resume()) {
        out["unfinished_move"] = json!({"plan_id": j.id, "note": "An earlier move is not finished. Ask whether to continue it before you plan a new one: a new plan takes its place."});
    }
    Ok(out)
}

const OLD_YEARS: u64 = 3;
const TOP: usize = 10;

/// A scan in numbers: what takes the space, what may not be worth moving and what a copy can't
/// carry. Names follow Private names, like every other tool. No Google call.
pub(super) fn study(items: &[Item], private: bool, now: u64) -> Value {
    let at: HashMap<&str, usize> = items.iter().enumerate().map(|(n, i)| (i.id.as_str(), n)).collect();
    // The top folder each item is in. A loop in the parents ends at the first repeat.
    let top_of = |mut n: usize| {
        let mut seen = HashSet::new();
        while let Some(&p) = items[n].parents.iter().find_map(|p| at.get(p.as_str())) {
            if !seen.insert(n) {
                break;
            }
            n = p;
        }
        n
    };
    let row = |n: usize| match private {
        true => json!({"ref": n, "kind": kind(&items[n])}),
        false => json!({"ref": n, "name": items[n].name}),
    };
    // RFC 3339 in UTC sorts by time. Drive adds milliseconds, so compare up to the second.
    let cutoff = crate::audit::rfc3339(now.saturating_sub(OLD_YEARS * 365 * 86_400));
    let is_old = |i: &Item| i.modified.as_deref().and_then(|m| m.get(..19)).is_some_and(|m| m < &cutoff[..19]);
    #[derive(Default)]
    struct Sum { files: u64, bytes: u64, old: u64 }
    impl Sum {
        fn add(&mut self, bytes: u64, old: bool) {
            self.files += 1;
            self.bytes = self.bytes.saturating_add(bytes);
            self.old += u64::from(old);
        }
        fn json(&self) -> Value {
            json!({"files": self.files, "bytes": self.bytes})
        }
    }
    let (mut all, mut old, mut others, mut google, mut stuck, mut again) = <(Sum, Sum, Sum, Sum, Sum, Sum)>::default();
    let mut kinds: HashMap<&str, Sum> = HashMap::new();
    let mut tops: HashMap<usize, Sum> = HashMap::new();
    let mut same: HashMap<(&str, u64), Vec<usize>> = HashMap::new();
    for (n, i) in items.iter().enumerate().filter(|(_, i)| !i.is_folder()) {
        let is_old = is_old(i);
        all.add(i.bytes, is_old);
        kinds.entry(kind(i)).or_default().add(i.bytes, is_old);
        tops.entry(top_of(n)).or_default().add(i.bytes, is_old);
        if is_old { old.add(i.bytes, true); }
        if !i.owned_by_me { others.add(i.bytes, is_old); }
        if kind(i) == "google_doc" { google.add(i.bytes, is_old); }
        if !i.can_copy { stuck.add(i.bytes, is_old); }
        if let Some(md5) = i.md5.as_deref().filter(|_| i.bytes > 0) {
            same.entry((md5, i.bytes)).or_default().push(n);
        }
    }
    let mut groups: Vec<Vec<usize>> = same.into_values().filter(|g| g.len() > 1).collect();
    for g in &groups {
        g[1..].iter().for_each(|&n| again.add(items[n].bytes, false));
    }
    let extra = |g: &[usize]| items[g[0]].bytes.saturating_mul(g.len() as u64 - 1);
    groups.sort_by_key(|g| (std::cmp::Reverse(extra(g)), g[0]));
    let mut tops: Vec<(usize, Sum)> = tops.into_iter().collect();
    tops.sort_by_key(|(n, s)| (std::cmp::Reverse(s.bytes), *n));
    let mut big: Vec<usize> = (0..items.len()).filter(|&n| !items[n].is_folder()).collect();
    big.sort_by_key(|&n| (std::cmp::Reverse(items[n].bytes), n));
    let kinds: serde_json::Map<String, Value> = kinds.into_iter().map(|(k, s)| (k.to_owned(), s.json())).collect();
    let with = |n: usize, extra: Value| {
        let mut v = row(n);
        if let (Some(v), Value::Object(extra)) = (v.as_object_mut(), extra) {
            v.extend(extra);
        }
        v
    };
    json!({
        "all": all.json(),
        "by_kind": kinds,
        "biggest_at_the_top": tops.iter().take(TOP).map(|(n, s)| with(*n, json!({"files": s.files, "bytes": s.bytes, "untouched_for_years": s.old == s.files}))).collect::<Vec<_>>(),
        "biggest_files": big.iter().take(TOP).map(|&n| with(n, json!({"bytes": items[n].bytes}))).collect::<Vec<_>>(),
        "not_changed_in_3_years": old.json(),
        "exact_duplicates": {"files": again.files, "bytes": again.bytes, "groups": groups.len(),
            "largest": groups.iter().take(TOP).map(|g| json!({"same_content": g.iter().take(TOP).map(|&n| row(n)).collect::<Vec<_>>(), "copies": g.len(), "bytes_each": items[g[0]].bytes})).collect::<Vec<_>>()},
        "owned_by_other_people": others.json(),
        "google_docs": google.json(),
        "cannot_be_copied": stuck.json(),
    })
}

pub(super) fn study_source(ctx: &Ctx, args: &Value) -> Result<Value> {
    let items = ctx.load_scan()?;
    check_scan(&items, args)?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let mut v = study(&items, private_names(ctx), now);
    let m = crate::usage::meter(&ctx.data_dir);
    v["scan_id"] = args["scan_id"].clone();
    v["swytchcode_calls"] = json!({"a_full_copy_needs_at_least": items.len(), "left_this_month": m.limit.map(|l| if m.reached { 0 } else { l.saturating_sub(m.used) })});
    v["note"] = json!("Suggest one to three choices with their numbers, and ask with ask_person. Duplicates can be there on purpose: never leave anything out unless the person agrees. To leave something out, give its ref to draft_spec in exclude_refs.");
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(name: &str, kind: &str) -> Store {
        Store { name: name.into(), kind: kind.into(), keys_missing: false, allowed: true }
    }
    fn found(stores: Vec<Store>, google: [Option<&str>; 2]) -> Found {
        Found { stores, google: google.map(|g| g.map(str::to_owned)), scanned: false }
    }
    fn known(v: Value) -> Known {
        serde_json::from_value(v).unwrap()
    }
    /// The form in the answer, checked the way ask_person checks it.
    fn form(v: &Value) -> AskRequest {
        assert_eq!(v["do"], "ask_person", "{v}");
        let req = AskRequest { question: v["with"]["question"].as_str().unwrap().into(), fields: serde_json::from_value(v["with"]["fields"].clone()).unwrap(), at: crate::audit::now() };
        req.check().unwrap();
        req
    }

    #[test]
    fn a_storage_move_is_asked_for_one_step_at_a_time() {
        let mut f = found(vec![store("old", "aws"), store("new", "r2")], [None, None]);
        let at = |k: Value, f: &Found| next(&known(k), f).unwrap();
        assert_eq!(form(&at(json!({}), &f)).fields[0].kind, "choice");
        assert!(form(&at(json!({"from": "aws"}), &f)).question.contains("copies go"));
        assert!(form(&at(json!({"to": "r2"}), &f)).question.contains("files now"));
        let ask = form(&at(json!({"from": "aws", "to": "r2"}), &f));
        assert_eq!((ask.fields[0].kind.as_str(), ask.fields[0].options[0].as_str()), ("source_account", "aws"));
        let v = at(json!({"from": "aws", "to": "r2", "source": "old"}), &f);
        assert_eq!((form(&v).fields[0].kind.as_str(), &v["saved_already"]), ("dest_account", &json!(["new"])));
        // The name alone is enough: it says which service it is.
        assert_eq!(at(json!({"source": "old", "destination": "new"}), &f)["do"], "draft_spec");
        f.stores[1].allowed = false;
        let v = at(json!({"source": "old", "destination": "new"}), &f);
        assert_eq!(v["do"], "tell_person");
        f.stores[0].keys_missing = true;
        assert_eq!(form(&at(json!({"source": "old", "destination": "new"}), &f)).fields[0].kind, "endpoint_keys");
    }

    #[test]
    fn a_drive_move_asks_only_for_the_account_that_is_missing() {
        let at = |g, scanned| next(&known(json!({"from": "google"})), &Found { scanned, ..found(vec![], g) }).unwrap();
        assert_eq!(form(&at([None, None], false)).fields[0].kind, "source_account");
        assert_eq!(form(&at([Some("a@x"), None], false)).fields[0].kind, "dest_account");
        assert_eq!(at([Some("a@x"), Some("b@x")], false)["do"], "scan_source");
        assert_eq!(at([Some("a@x"), Some("b@x")], true)["do"], "study_source");
    }

    #[test]
    fn what_cannot_work_is_said_before_anything_is_planned() {
        let f = found(vec![store("old", "aws")], [None, None]);
        assert_eq!(next(&known(json!({"from": "google", "to": "r2"})), &f).unwrap()["do"], "tell_person");
        assert!(next(&known(json!({"from": "ftp"})), &f).is_err());
        assert!(next(&known(json!({"source": "gone"})), &f).is_err());
        assert!(next(&known(json!({"source": "old", "destination": "old"})), &f).is_err());
        assert!(next(&known(json!({"from": "r2", "source": "old"})), &f).is_err());
        assert!(serde_json::from_value::<Known>(json!({"approve": true})).is_err());
    }

    #[test]
    fn a_scan_is_studied_in_numbers_and_keeps_private_names() {
        let item = |id: &str, parent: &str, bytes: u64, md5: Option<&str>, modified: &str| Item {
            id: id.into(), name: format!("name-{id}"), mime: if md5.is_none() { crate::drive::FOLDER.into() } else { "application/pdf".into() },
            parents: vec![parent.into()], bytes, md5: md5.map(Into::into), owned_by_me: id != "c", can_copy: id != "d", modified: Some(modified.into()), ..Default::default()
        };
        let items = [
            item("old", "root", 0, None, "2015-01-01T00:00:00.000Z"),
            item("sub", "old", 0, None, "2015-01-01T00:00:00.000Z"),
            item("a", "sub", 100, Some("m1"), "2015-01-01T00:00:00.000Z"),
            item("b", "root", 100, Some("m1"), "2026-12-01T00:00:00.000Z"),
            item("c", "root", 7, Some("m2"), "2026-12-01T00:00:00Z"),
            // An empty file is no duplicate of another empty file.
            item("d", "root", 0, Some("m0"), "2026-12-01T00:00:00Z"),
            item("e", "root", 0, Some("m0"), "2026-12-01T00:00:00Z"),
        ];
        let now = crate::audit::parse_rfc3339("2026-12-26T00:00:00Z").unwrap();
        let v = study(&items, false, now);
        assert_eq!(v["all"], json!({"files": 5, "bytes": 207}));
        assert_eq!(v["not_changed_in_3_years"], json!({"files": 1, "bytes": 100}));
        assert_eq!(v["owned_by_other_people"]["files"], 1);
        assert_eq!(v["cannot_be_copied"]["files"], 1);
        assert_eq!((&v["exact_duplicates"]["files"], &v["exact_duplicates"]["bytes"]), (&json!(1), &json!(100)));
        assert_eq!(v["biggest_at_the_top"][0], json!({"ref": 0, "name": "name-old", "files": 1, "bytes": 100, "untouched_for_years": true}));
        let private = study(&items, true, now).to_string();
        assert!(!private.contains("name-"), "{private}");
        // Folders that contain each other must not hang it.
        let mut round = items.to_vec();
        round[0].parents = vec!["sub".into()];
        study(&round, false, now);
    }
}
