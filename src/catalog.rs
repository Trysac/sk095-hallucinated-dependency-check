//! The local catalog of known package names, read from a bundled data file.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use crate::Error;

/// Bundled catalog. Data only, never executed.
const BUNDLED: &str = include_str!("data/known.txt");
const ECOSYSTEMS: [&str; 5] = ["npm", "pypi", "crates", "go", "maven"];
const ANY: &str = "*";

/// Canonical form of a package name used for catalog and lockfile lookups.
pub(crate) fn normalize_name(eco: &str, name: &str) -> String {
    let lower = name.to_lowercase();
    if eco == "pypi" || eco == "crates" {
        lower.replace(['_', '.'], "-")
    } else {
        lower
    }
}

/// True when the two names differ by exactly one insertion, deletion, substitution
/// or swap of two adjacent characters.
fn within_one(a: &[char], b: &[char]) -> bool {
    if a == b || a.len().abs_diff(b.len()) > 1 {
        return false;
    }
    let prefix = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let (ra, rb) = (&a[prefix..], &b[prefix..]);
    match a.len().cmp(&b.len()) {
        Ordering::Equal => {
            ra[1..] == rb[1..]
                || (ra.len() >= 2 && ra[0] == rb[1] && ra[1] == rb[0] && ra[2..] == rb[2..])
        }
        Ordering::Greater => ra[1..] == *rb,
        Ordering::Less => *ra == rb[1..],
    }
}

/// Known package names, known npm scopes and filler patterns.
#[derive(Debug, Clone, Default)]
pub struct Catalog {
    names: BTreeMap<String, BTreeSet<String>>,
    scopes: BTreeSet<String>,
    fillers: BTreeSet<String>,
}

impl Catalog {
    /// The catalog bundled with the crate.
    #[must_use]
    pub fn bundled() -> Self {
        let mut catalog = Self::default();
        let _ = catalog.extend_from_text(BUNDLED);
        catalog
    }

    /// Adds the entries of a catalog text. Lines are `<ecosystem> <name>`,
    /// `scope <@scope>`, `filler <pattern>` or a bare name that applies to every
    /// ecosystem; blank lines and lines starting with `#` are ignored.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Usage`] naming the line number of the first malformed line.
    pub fn extend_from_text(&mut self, text: &str) -> Result<(), Error> {
        for (index, raw) in text.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let parts: Vec<&str> = line.split_whitespace().collect();
            match parts.as_slice() {
                ["filler", pattern] => {
                    self.fillers.insert(pattern.to_lowercase());
                }
                ["scope", scope] => {
                    self.scopes.insert(scope.to_lowercase());
                }
                [eco, name] if ECOSYSTEMS.contains(eco) => self.add(eco, name),
                [name] => self.add(ANY, name),
                _ => return Err(Error::Usage(format!("invalid catalog line {}", index + 1))),
            }
        }
        Ok(())
    }

    fn add(&mut self, eco: &str, name: &str) {
        let key = normalize_name(eco, name);
        let scope = key.split_once('/').map(|(s, _)| s);
        if let Some(scope) = scope.filter(|s| s.starts_with('@')) {
            self.scopes.insert(scope.to_string());
        }
        self.names.entry(eco.to_string()).or_default().insert(key);
    }

    /// True when the name is a known package of the ecosystem.
    #[must_use]
    pub fn contains(&self, eco: &str, name: &str) -> bool {
        let key = normalize_name(eco, name);
        [eco, ANY]
            .iter()
            .any(|e| self.names.get(*e).is_some_and(|set| set.contains(&key)))
    }

    /// True when the npm scope (with its `@`) is known.
    #[must_use]
    pub fn has_scope(&self, scope: &str) -> bool {
        self.scopes.contains(&scope.to_lowercase())
    }

    /// A known name at edit distance one from `name`, for names of 4 or more characters.
    #[must_use]
    pub fn closest(&self, eco: &str, name: &str) -> Option<String> {
        let chars: Vec<char> = normalize_name(eco, name).chars().collect();
        if chars.len() < 4 {
            return None;
        }
        let sets = [eco, ANY].into_iter().filter_map(|e| self.names.get(e));
        let mut candidates = sets.flat_map(BTreeSet::iter);
        candidates
            .find(|c| within_one(&chars, &c.chars().collect::<Vec<char>>()))
            .cloned()
    }

    pub(crate) fn fillers(&self) -> impl Iterator<Item = &str> {
        self.fillers.iter().map(String::as_str)
    }
}
