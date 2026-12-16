//! A copy plan: exactly which objects go where. Its hash is what a person approves.

use crate::{
    endpoint::Endpoint,
    keys::{check_prefix, map_key},
    store::{hex, Obj},
};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::path::Path;

pub const VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub src: String,
    pub dst: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Skip {
    pub src: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub version: u32,
    pub source: Endpoint,
    pub dest: Endpoint,
    pub src_prefix: String,
    pub dst_prefix: String,
    pub items: Vec<Item>,
    pub skipped: Vec<Skip>,
}

impl Plan {
    /// Pure planning from two listings. Never plans over an existing destination object.
    pub fn build(source: Endpoint, dest: Endpoint, src_prefix: &str, dst_prefix: &str, src: &[Obj], dst_existing: &[Obj]) -> Result<Plan> {
        check_prefix(src_prefix)?;
        check_prefix(dst_prefix)?;
        ensure!(source != dest || !overlaps(src_prefix, dst_prefix), "source and destination overlap; pick a destination prefix outside the source prefix");
        let existing: BTreeSet<&str> = dst_existing.iter().map(|o| o.key.as_str()).collect();
        let mut taken = BTreeSet::new();
        let (mut items, mut skipped) = (Vec::new(), Vec::new());
        for o in src {
            let skip = |reason: String| Skip { src: o.key.clone(), reason };
            match map_key(&o.key, src_prefix, dst_prefix) {
                Err(e) => skipped.push(skip(e.to_string())),
                Ok(d) if existing.contains(d.as_str()) => skipped.push(skip(format!("{d} already exists in the destination"))),
                Ok(d) if !taken.insert(d.clone()) => skipped.push(skip(format!("{d} is planned twice"))),
                Ok(d) => items.push(Item { src: o.key.clone(), dst: d, bytes: o.bytes }),
            }
        }
        items.sort_by(|a, b| a.src.cmp(&b.src));
        Ok(Plan { version: VERSION, source, dest, src_prefix: src_prefix.into(), dst_prefix: dst_prefix.into(), items, skipped })
    }

    pub fn bytes(&self) -> u64 {
        self.items.iter().map(|i| i.bytes).sum()
    }

    /// SHA-256 of the canonical JSON. Any change to endpoints, prefixes or items changes it.
    pub fn hash(&self) -> String {
        hex(&Sha256::digest(serde_json::to_vec(self).expect("plan serializes")))
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        crate::run::write_atomic(path, &serde_json::to_vec_pretty(self)?)
    }

    pub fn load(path: &Path) -> Result<Plan> {
        let p: Plan = serde_json::from_slice(&std::fs::read(path).with_context(|| format!("reading {}", path.display()))?)?;
        ensure!(p.version == VERSION, "plan version {} is not supported", p.version);
        p.source.check()?;
        p.dest.check()?;
        // A hand-edited plan gets the same checks as a fresh one.
        let mut seen = BTreeSet::new();
        for i in &p.items {
            ensure!(map_key(&i.src, &p.src_prefix, &p.dst_prefix)? == i.dst, "plan item {} does not follow the plan's prefixes", i.src);
            ensure!(seen.insert(&i.dst), "plan writes {} twice", i.dst);
        }
        Ok(p)
    }
}

fn overlaps(a: &str, b: &str) -> bool {
    a.starts_with(b) || b.starts_with(a)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::endpoint::Location;

    fn ep(name: &str) -> Endpoint {
        Endpoint { name: name.into(), location: Location::Local { root: format!("/data/{name}").into() } }
    }
    fn o(k: &str, n: u64) -> Obj {
        Obj { key: k.into(), bytes: n }
    }

    #[test]
    fn plans_skip_existing_and_hostile_objects_and_never_overwrite() {
        let src = [o("p/a.jpg", 3), o("p/b.jpg", 4), o("p/../x", 1), o("p/c.jpg", 5)];
        let existing = [o("out/b.jpg", 9)];
        let p = Plan::build(ep("a"), ep("b"), "p/", "out/", &src, &existing).unwrap();
        assert_eq!(p.items.iter().map(|i| i.dst.as_str()).collect::<Vec<_>>(), ["out/a.jpg", "out/c.jpg"]);
        assert_eq!(p.bytes(), 8);
        assert_eq!(p.skipped.len(), 2);
        assert!(p.skipped.iter().any(|s| s.reason.contains("already exists")));
    }

    #[test]
    fn hash_changes_with_any_detail() {
        let src = [o("a", 1)];
        let p = Plan::build(ep("a"), ep("b"), "", "", &src, &[]).unwrap();
        let mut q = p.clone();
        q.items[0].bytes = 2;
        assert_ne!(p.hash(), q.hash());
        let r = Plan::build(ep("a"), ep("c"), "", "", &src, &[]).unwrap();
        assert_ne!(p.hash(), r.hash());
        assert_eq!(p.hash(), Plan::build(ep("a"), ep("b"), "", "", &src, &[]).unwrap().hash());
    }

    #[test]
    fn same_endpoint_needs_separate_prefixes() {
        assert!(Plan::build(ep("a"), ep("a"), "p/", "p/q/", &[], &[]).is_err());
        assert!(Plan::build(ep("a"), ep("a"), "p/", "copy/", &[], &[]).is_ok());
        assert!(Plan::build(ep("a"), ep("a"), "", "copy/", &[], &[]).is_err());
    }

    #[test]
    fn edited_plans_are_rejected_on_load() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plan.json");
        let mut p = Plan::build(ep("a"), ep("b"), "p/", "out/", &[o("p/a", 1)], &[]).unwrap();
        p.items[0].dst = "../../etc/cron.d/x".into();
        std::fs::write(&path, serde_json::to_vec(&p).unwrap()).unwrap();
        assert!(Plan::load(&path).is_err());
    }
}
