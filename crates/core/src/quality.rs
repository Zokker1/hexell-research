use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Criterion {
    pub id: String,
    pub question: String,
    pub test: String,
    pub impact: String,
    pub expected: String,
    pub required: bool,
    pub dependencies: BTreeSet<String>,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Fact,
    Assumption,
    Hypothesis,
    Conclusion,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Claim {
    pub text: String,
    pub kind: Kind,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Locator {
    pub url: String,
    pub version: String,
    pub paragraph: u64,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub enum Support {
    Direct,
    Partial,
    Contradiction,
    None,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Verdict {
    pub support: Support,
    pub reason: String,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Edge {
    pub source: Locator,
    pub result: Verdict,
    pub reviewer: String,
    pub prompt_hash: String,
}
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct Node {
    pub claim: Option<Claim>,
    pub checks: Vec<Edge>,
}
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct Graph {
    pub goal_rev: u64,
    pub criteria: BTreeMap<String, Criterion>,
    #[serde(default)]
    pub order: Vec<String>,
    pub nodes: BTreeMap<String, Vec<Node>>,
    /// Additional sources: checked additional excerpts for an already supported subquestion (one check per entry).
    /// They deepen the report but do not change the state of the subquestion.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub notes: BTreeMap<String, Vec<Node>>,
    /// The summary and conclusions drawn up by the Writer model from the checked evidence (Markdown).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub synthesis: Option<String>,
    /// The short title of the report from the outline. Missing from old studies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The user ordered the work without sources. The check is then a separate checker's assessment
    /// of the reasoning, and the report must say so.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unsourced: bool,
}
#[derive(Debug, PartialEq)]
pub enum Status {
    Proposed,
    Supported,
    Disputed,
    Refuted,
    Unknown,
}
impl Graph {
    pub fn plan(goal_rev: u64, criteria: Vec<Criterion>) -> Result<Self, &'static str> {
        let mut g = Graph {
            goal_rev,
            ..Default::default()
        };
        for c in criteria {
            if [&c.id, &c.question, &c.test, &c.impact, &c.expected]
                .iter()
                .any(|s| s.trim().is_empty())
                || g.criteria.contains_key(&c.id)
            {
                return Err("invalid criterion");
            }
            g.criteria.insert(c.id.clone(), c);
        }
        if !g.criteria.values().any(|c| c.required) {
            return Err("missing requirement");
        }
        g.statuses()?;
        Ok(g)
    }
    pub fn statuses(&self) -> Result<BTreeMap<String, Status>, &'static str> {
        use Status::*;
        let mut result = BTreeMap::new();
        while result.len() < self.criteria.len() {
            let before = result.len();
            for (id, c) in &self.criteria {
                if result.contains_key(id) || !c.dependencies.iter().all(|d| result.contains_key(d))
                {
                    continue;
                }
                let mut status = Proposed;
                if let Some(node) = self.nodes.get(id).and_then(|v| v.last()) {
                    let has = |s| node.checks.iter().any(|e| e.result.support == s);
                    status = match (has(Support::Direct), has(Support::Contradiction)) {
                        (true, true) => Disputed,
                        (_, true) => Refuted,
                        (true, false)
                            if node.claim.as_ref().is_some_and(|c| {
                                matches!(c.kind, Kind::Fact | Kind::Conclusion)
                            }) =>
                        {
                            Supported
                        }
                        _ => Unknown,
                    };
                }
                if status == Supported && c.dependencies.iter().any(|d| result[d] != Supported) {
                    status = Unknown
                }
                result.insert(id.clone(), status);
            }
            if result.len() == before {
                return Err("missing dependency or cycle");
            }
        }
        Ok(result)
    }
}
