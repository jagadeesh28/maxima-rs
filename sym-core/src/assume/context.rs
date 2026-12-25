//! Named layered assumption contexts (`newcontext`, `supcontext`, `killcontext`, `activate`, `deactivate`).
//!
//! Citations:
//! - Maxima 5.50: `src/db.lisp` (`newcontext`, `supcontext`, `killcontext`, `activate`, `deactivate`, `contexts`, `facts`).
//! - ADR-0011: No global mutable state; contexts live inside explicit caller-owned `ContextStore` instances.

use crate::assume::{Assumptions, Fact};
use std::collections::HashMap;

/// Named context entry with an optional parent (`supcontext`).
#[derive(Debug, Clone, PartialEq, Eq)]
struct ContextEntry {
    parent: Option<String>,
    assumptions: Assumptions,
}

/// Thread-safe, caller-owned store of named Maxima assumption contexts.
///
/// Mirrors Maxima's `initial` and `global` default contexts with zero global mutable state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextStore {
    entries: HashMap<String, ContextEntry>,
    /// Ordered list of registered context names (insertion order, `initial` and `global` first).
    order: Vec<String>,
    /// Currently active context name.
    current: String,
    /// Additional activated contexts whose facts are visible in queries.
    active: Vec<String>,
    /// Monotonic counter for anonymous `newcontext()` names.
    next_id: u64,
}

impl Default for ContextStore {
    fn default() -> Self {
        Self::new()
    }
}

impl ContextStore {
    /// Create a new `ContextStore` containing `initial` and `global` (with `initial` active).
    pub fn new() -> Self {
        let mut entries = HashMap::new();
        entries.insert(
            "global".to_string(),
            ContextEntry {
                parent: None,
                assumptions: Assumptions::new(),
            },
        );
        entries.insert(
            "initial".to_string(),
            ContextEntry {
                parent: Some("global".to_string()),
                assumptions: Assumptions::new(),
            },
        );
        Self {
            entries,
            order: vec!["initial".to_string(), "global".to_string()],
            current: "initial".to_string(),
            active: vec!["initial".to_string(), "global".to_string()],
            next_id: 1,
        }
    }

    /// Return the list of all registered context names (Maxima `contexts`).
    pub fn contexts(&self) -> &[String] {
        &self.order
    }

    /// Return the currently selected context name (Maxima `context`).
    pub fn current(&self) -> &str {
        &self.current
    }

    /// Return the currently active context names (Maxima `activecontexts`).
    pub fn active(&self) -> &[String] {
        &self.active
    }

    /// Create and switch to a new context (`newcontext()` or `newcontext(name)`).
    pub fn newcontext(&mut self, name: Option<String>) -> String {
        let ctx_name = name.unwrap_or_else(|| {
            let id = self.next_id;
            self.next_id += 1;
            format!("context{id}")
        });
        if !self.entries.contains_key(&ctx_name) {
            self.entries.insert(
                ctx_name.clone(),
                ContextEntry {
                    parent: Some("global".to_string()),
                    assumptions: Assumptions::new(),
                },
            );
            self.order.push(ctx_name.clone());
        }
        if !self.active.contains(&ctx_name) {
            self.active.push(ctx_name.clone());
        }
        self.current = ctx_name.clone();
        ctx_name
    }

    /// Create a subcontext inheriting from `parent` (defaults to current context) (`supcontext`).
    pub fn supcontext(&mut self, name: Option<String>, parent: Option<&str>) -> String {
        let parent_name = parent.unwrap_or(&self.current).to_string();
        let ctx_name = name.unwrap_or_else(|| {
            let id = self.next_id;
            self.next_id += 1;
            format!("context{id}")
        });
        if !self.entries.contains_key(&ctx_name) {
            self.entries.insert(
                ctx_name.clone(),
                ContextEntry {
                    parent: Some(parent_name),
                    assumptions: Assumptions::new(),
                },
            );
            self.order.push(ctx_name.clone());
        }
        if !self.active.contains(&ctx_name) {
            self.active.push(ctx_name.clone());
        }
        self.current = ctx_name.clone();
        ctx_name
    }

    /// Kill a named context (`killcontext`). Protected contexts `initial`/`global` are cleared rather than removed.
    pub fn killcontext(&mut self, name: &str) -> Result<(), String> {
        if name == "initial" || name == "global" {
            if let Some(entry) = self.entries.get_mut(name) {
                entry.assumptions = Assumptions::new();
            }
            return Ok(());
        }
        if self.entries.remove(name).is_none() {
            return Err(format!("killcontext: unknown context `{name}`"));
        }
        self.order.retain(|c| c != name);
        self.active.retain(|c| c != name);
        if self.current == name {
            self.current = "initial".to_string();
        }
        Ok(())
    }

    /// Activate one or more contexts (`activate`).
    pub fn activate(&mut self, name: &str) -> Result<(), String> {
        if !self.entries.contains_key(name) {
            return Err(format!("activate: unknown context `{name}`"));
        }
        if !self.active.iter().any(|c| c == name) {
            self.active.push(name.to_string());
        }
        Ok(())
    }

    /// Deactivate a context (`deactivate`).
    pub fn deactivate(&mut self, name: &str) -> Result<(), String> {
        if !self.entries.contains_key(name) {
            return Err(format!("deactivate: unknown context `{name}`"));
        }
        self.active.retain(|c| c != name);
        Ok(())
    }

    /// Add a fact into the current context.
    pub fn assume_fact(&mut self, fact: Fact) -> Result<(), String> {
        let entry = self
            .entries
            .get_mut(&self.current)
            .ok_or_else(|| format!("missing current context `{}`", self.current))?;
        let updated = entry.assumptions.assume(fact)?;
        entry.assumptions = updated;
        Ok(())
    }

    /// Forget a fact from the current context.
    pub fn forget_fact(&mut self, fact: &Fact) {
        if let Some(entry) = self.entries.get_mut(&self.current) {
            entry.assumptions = entry.assumptions.forget(fact);
        }
    }

    /// Return the direct facts of a named context (or the current context if `None`).
    pub fn facts(&self, name: Option<&str>) -> Vec<Fact> {
        let key = name.unwrap_or(&self.current);
        self.entries
            .get(key)
            .map(|e| e.assumptions.facts().to_vec())
            .unwrap_or_default()
    }

    /// Merge all active contexts (and their parent chains) into a single [`Assumptions`] snapshot.
    pub fn merged(&self) -> Assumptions {
        let mut combined = Assumptions::new();
        let mut visited = Vec::new();
        for ctx in &self.active {
            self.collect_chain(ctx, &mut visited);
        }
        for ctx_name in visited {
            if let Some(entry) = self.entries.get(&ctx_name) {
                for fact in entry.assumptions.facts() {
                    if let Ok(next) = combined.assume(fact.clone()) {
                        combined = next;
                    }
                }
            }
        }
        combined
    }

    /// Access mutable assumptions for the current context directly.
    pub fn current_assumptions(&self) -> &Assumptions {
        self.entries
            .get(&self.current)
            .map(|e| &e.assumptions)
            .unwrap_or_else(|| {
                static EMPTY: std::sync::OnceLock<Assumptions> = std::sync::OnceLock::new();
                EMPTY.get_or_init(Assumptions::new)
            })
    }

    /// Replace the current context's assumptions snapshot.
    pub fn set_current_assumptions(&mut self, assumptions: Assumptions) {
        if let Some(entry) = self.entries.get_mut(&self.current) {
            entry.assumptions = assumptions;
        }
    }

    fn collect_chain(&self, name: &str, out: &mut Vec<String>) {
        if out.iter().any(|c| c == name) {
            return;
        }
        if let Some(entry) = self.entries.get(name) {
            if let Some(parent) = &entry.parent {
                self.collect_chain(parent, out);
            }
            out.push(name.to_string());
        }
    }
}
