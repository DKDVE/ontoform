// The module tree, shared by the library (`src/lib.rs`) and the binary (`src/main.rs`) through
// `include!` (spec 07, plan decision P1). The published crate leaves out `src/lib.rs`, so it
// builds the binary alone; in the repository the library serves the tests and benches.

#[cfg(feature = "eval")]
pub mod bench;
pub mod check;
pub mod diff;
pub mod export;
#[cfg(feature = "extract")]
pub mod extract;
#[cfg(any(feature = "eval", feature = "extract"))]
mod hash;
mod json;
pub mod model_name;
pub mod ontology;
pub mod schema;
#[cfg(feature = "mcp")]
pub mod serve;
