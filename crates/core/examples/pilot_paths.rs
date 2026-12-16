//! Read-only path comparison. Never open a path supplied by the manifest or Drive.
use anyhow::{ensure, Context, Result};
use std::collections::{HashMap, HashSet};
use swytchdrive_core::{
    drive::Role,
    lease::Lease,
    plan::{Mode, Plan},
    Ctx,
};

fn expected(manifest: &str) -> Result<HashSet<&str>> {
    let mut result = HashSet::new();
    for line in manifest.lines() {
        let (hash, path) = line.split_once("  ").context("Invalid manifest")?;
        ensure!(
            hash.len() == 64 && hash.bytes().all(|x| x.is_ascii_hexdigit()),
            "Invalid SHA-256"
        );
        let relative = path
            .strip_prefix("Drive-Pilot-5GB/")
            .context("Wrong pilot prefix")?;
        ensure!(
            relative
                .split('/')
                .all(|part| !matches!(part, "" | "." | ".."))
                && result.insert(relative),
            "Invalid or duplicate path"
        );
    }
    ensure!(!result.is_empty(), "Empty manifest");
    Ok(result)
}

fn main() -> Result<()> {
    let input = std::fs::read_to_string(
        std::env::args_os()
            .nth(1)
            .context("Supply the pilot manifest")?,
    )?;
    let paths = expected(&input)?;
    let ctx = Ctx::open()?;
    let _lease = Lease::take(&ctx.data_dir)?;
    ctx.swy.validate_drive_policy(&ctx.methods)?;
    let items = ctx.drive().scan(Role::Source, |_| {})?;
    ensure!(
        items
            .iter()
            .all(|i| !i.name.contains('/') && i.parents.len() <= 1),
        "Ambiguous path components"
    );
    let plan = Plan::build(&items, &[], Mode::Copy);
    ensure!(plan.items.len() == items.len(), "Incomplete inventory");
    compare(&plan, &paths)
}

fn compare(plan: &Plan, paths: &HashSet<&str>) -> Result<()> {
    let mut counts = HashMap::new();
    let mut wrappers = HashSet::new();
    let mut total = 0u128;
    for entry in plan.items.iter().filter(|e| !e.item.is_folder()) {
        let mut path = entry.path.as_str();
        loop {
            if paths.contains(path) {
                wrappers.insert(&entry.path[..entry.path.len() - path.len()]);
                total += entry.item.bytes as u128;
                *counts.entry(path).or_insert(0usize) += 1;
                break;
            }
            let Some((_, tail)) = path.split_once('/') else {
                break;
            };
            path = tail;
        }
    }
    println!(
        "Expected {} · unique matches {} · missing {} · ambiguous {}",
        paths.len(),
        counts.values().filter(|&&n| n == 1).count(),
        paths.len() - counts.len(),
        counts.values().filter(|&&n| n > 1).count()
    );
    println!(
        "Matched quota bytes {total} · distinct parent prefixes {} · at root {}",
        wrappers.len(),
        wrappers.contains("")
    );
    ensure!(
        counts.len() == paths.len() && counts.values().all(|&n| n == 1),
        "Review path differences"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use swytchdrive_core::drive::Item;

    #[test]
    fn matches_root_or_wrapper_but_never_counts_duplicates_as_success() {
        let row = format!("{}  Drive-Pilot-5GB/Office/file.txt", "0".repeat(64));
        let paths = expected(&row).unwrap();
        assert!(expected(&format!("{row}\n{row}")).is_err());
        assert!(expected(&row.replace("Office", "..")).is_err());
        assert!(expected("bad").is_err());
        let file = Item {
            id: "file".into(),
            name: "file.txt".into(),
            mime: "text/plain".into(),
            parents: vec!["office".into()],
            bytes: 3,
            md5: None,
            owned_by_me: true,
            can_copy: true,
        };
        let mut office = Item {
            name: "Office".into(),
            id: "office".into(),
            parents: vec![],
            mime: swytchdrive_core::drive::FOLDER.into(),
            ..file.clone()
        };
        assert!(compare(
            &Plan::build(&[file.clone(), office.clone()], &[], Mode::Copy),
            &paths
        )
        .is_ok());
        let wrapper = Item {
            name: "Upload".into(),
            id: "root".into(),
            ..office.clone()
        };
        office.parents.push("root".into());
        let mut items = vec![office, wrapper, file.clone()];
        assert!(compare(&Plan::build(&items, &[], Mode::Copy), &paths).is_ok());
        items.push(Item {
            id: "second".into(),
            ..file
        });
        assert!(compare(&Plan::build(&items, &[], Mode::Copy), &paths).is_err());
    }
}
