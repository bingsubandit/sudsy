//! What Gradle says to the shared scope rules (`core_rules::scope_rules`): `../scope.rows` and the
//! token kind that holds the `$name` reads of a GString.
//!
//! concept: scope-tables

use core_rules::{Family, ScopeLang};

static LANG: ScopeLang = ScopeLang::new(include_str!("../scope.rows")).expansions(&["String"]);

pub const FAMILY: Family = Family {
    name: "scope",
    build: |meta, p| core_rules::scope_rules::build(&LANG, meta, p),
};
