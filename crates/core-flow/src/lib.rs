//! The flow graph of a method body and the dataflow framework that runs over it. The graph model is
//! language neutral; a provider exports it (C#: converted from Roslyn's operation-based control-flow
//! graph in the worker) or the core builds it from statement roles ([`build`]), and the analyses run
//! here, in the core.
//!
//! concept: none (glue: crate root)

mod analyses;
mod bitset;
mod build;
mod graph;
mod solver;
mod values;

pub use analyses::{
    DeadStore, Reachability, assigned_before_use, dead_stores, liveness, reachability,
    reaching_definitions, unassigned_reads,
};
pub use bitset::BitSet;
pub use build::{Flow, Reached, build, cases, endless_loop, is_leaf};
pub use graph::{
    Block, BodyGraph, Edge, EdgeKind, Local, LocalKind, Op, OpFlags, OpKind, body_kind,
};
pub use values::{Finding, Kind as ValueKind, Spec as ValueSpec, analyze as analyze_values};
pub use solver::{Direction, Lattice, Solution, solve};
