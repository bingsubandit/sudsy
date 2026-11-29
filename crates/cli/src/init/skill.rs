//! The Claude Code project skill `sudsy init` adds with the agent block: `.claude/skills/sudsy/
//! SKILL.md`, what an agent needs to fix or silence a finding, change `sudsy.yaml` or write a
//! rule (`skill.md`, whose tagged fences `tests/init.rs` runs). Written once; a file that is there
//! is the project's and is left alone.

use super::editor;
use super::plan::Plan;
use std::path::Path;

pub const FILE: &str = ".claude/skills/sudsy/SKILL.md";

const TEMPLATE: &str = include_str!("skill.md");

/// The text of the skill file: its links name the tag of this version.
pub fn text() -> String {
    TEMPLATE.replace("@VERSION@", env!("CARGO_PKG_VERSION"))
}

/// Adds the skill file to `plan`, or a note that it is there.
pub fn add(dir: &Path, plan: &mut Plan) {
    if dir.join(FILE).exists() {
        plan.notes.push(format!("{FILE} already exists"));
    } else {
        editor::push(
            dir,
            plan,
            FILE,
            text(),
            "Claude Code skill: sudsy.yaml, suppressions, rules",
        );
    }
}
