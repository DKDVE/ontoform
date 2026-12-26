//! `ontoform export` (spec 05): the ontology as RDF/OWL and its R2RML mapping, in Turtle.
//!
//! Output is a pure function of the parsed `ontology.toml` (05.6): no LLM, clock, randomness,
//! environment or hash-map iteration. Turtle is written directly; no RDF crate is a normal
//! dependency (AC8).

mod error;
// Used by the writers of the next steps (plan steps 4 and 5).
#[allow(dead_code)]
mod iri;
#[allow(dead_code)]
mod owl;
#[allow(dead_code)]
mod turtle;

pub use error::ExportError;
