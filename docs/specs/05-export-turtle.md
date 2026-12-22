# 05 — `export` to RDF/OWL (Turtle)

**Status:** In review
**Backlog item:** 05 · **Depends on:** 01

Sources cited below. There is no ontoform code yet, so every `path:line` points to:
- `ACME:` [datadotworld/cwd-benchmark-data](https://github.com/datadotworld/cwd-benchmark-data)
  at commit `0b75eb62eaf7ea315a863cd7611ebc908149f7e0`, paths relative to its root.
- Other specs in `docs/specs/`.

Crate facts come from crates.io, read on 2026-12-22, and have no `path:line`.

## What

A person runs `ontoform export` on an `ontology.toml` and gets two Turtle documents: the ontology
as RDF/OWL — concepts as OWL classes, relationships as object properties, attributes as datatype
properties, metrics and rules as individuals of a small ontoform vocabulary, with labels and
descriptions — and an R2RML mapping from concepts to tables and attributes to columns. Both open
in existing semantic tools (Protégé, triple stores, R2RML processors), and the ontology can be
loaded in the same tools as the ACME reference. The same `ontology.toml` always
exports to the same bytes, so the Turtle files can be committed and diffed too.

## Why

- **Problem:** the TOML format of item 01 is meant for people and pull requests, but the
  semantic-web world exchanges ontologies as RDF/OWL. The benchmark's own reference ontology is
  Turtle (`ACME:ACME_Insurance/ontology/insurance.ttl:13`, `@prefix` lines from line 1) and its
  link to the database is R2RML, also Turtle
  (`ACME:ACME_Insurance/data/data.world_P&C_Insurance_Ontology_V1.r2rml:1`, `:4`). Without an
  export, an ontoform ontology cannot be loaded by tools that already read those files.
- **Who hits it:** ontology author working with semantic tools, data teams with a triple store,
  benchmark reader comparing the generated ontology with the reference.
- **Cost of not doing it:** ontoform is a closed format; adopting it would mean leaving the
  existing RDF tooling behind.

## Decisions

Decisions for this item (2026-12-22):

- **05.1 — OWL mapping.** Concepts → `owl:Class`, relationships → `owl:ObjectProperty`,
  attributes → `owl:DatatypeProperty`; labels and descriptions → `rdfs:label`, `rdfs:comment`
  and `skos:definition`.
- **05.2 — Metrics and rules.** Exported as individuals of a small ontoform vocabulary
  (`ofm:Metric`, `ofm:Rule`), with no OWL semantics claimed for them.
- **05.3 — R2RML.** `export` also writes an R2RML mapping built from the concept→table and
  attribute→column mappings.
- **05.4 — Base IRI.** Set in `ontology.toml`; the default is `urn:ontoform:<name>#`.
- **05.5 — No import.** Turtle import is a later item.
- **05.6 — No schema.** `export` needs no DDL.

## Effect on the three goals

| Goal | Effect (+ / 0 / −) | Reason |
|---|---|---|
| Reproducible | + | Output is a pure function of `ontology.toml` alone (05.6) with stable ordering and blank-node naming; byte-identical on every run. No LLM. |
| Lightweight | 0 | `export` has no Cargo feature of its own, so it is in every build (item 07, Decision 07.2 lists only `extract` and `mcp`). Containment: Turtle is written directly, and an RDF crate (for example `oxttl` 0.2) appears at most as a dev-dependency for AC3's independent parser; `cargo tree -e normal` checks this (AC8). |
| Honest numbers | 0 | Produces no numbers. Claims no OWL semantics for metrics and rules (05.2). |

## Non-goals

- No import from Turtle or OWL (05.5).
- No OWL semantics for metrics and rules (05.2), and no OWL reasoning, consistency checking or
  inference.
- No SPARQL endpoint.
- No DDL input (05.6).
- No relationships in the R2RML document (no `rr:RefObjectMap` or join conditions); 05.3 maps
  concepts and attributes only.

## Acceptance criteria

- [ ] AC1 — `ontoform export` on item 01's committed ACME example writes an ontology document and
  an R2RML document, each byte-identical to a committed expected file.
  (checked by: `tests/export.rs::acme_export_matches`)
- [ ] AC2 — Exporting the same input 100 times, and exporting a copy of the input with its
  entries reordered, gives byte-identical output, with LF line endings only and exactly one
  final newline. (checked by: `tests/export.rs::output_is_stable`)
- [ ] AC3 — Both documents parse as Turtle with an independent parser; in the ontology document
  every concept is exactly one `owl:Class`, every relationship one `owl:ObjectProperty`, every
  attribute one `owl:DatatypeProperty`, every metric one individual of `ofm:Metric` and every
  rule one individual of `ofm:Rule` (05.1, 05.2), and each of those totals equals the number of
  entries of that kind, so there are no extra terms.
  (checked by: `tests/export.rs::parses_and_counts_match`)
- [ ] AC4 — In the R2RML document every concept with a table has one `rr:TriplesMap` whose
  logical table is that table, with exactly one `rr:subjectMap` and one predicate-object map per
  attribute to its column; an abstract concept has none. (checked by: `tests/export.rs::r2rml_matches_mappings`)
- [ ] AC5 — Every IRI minted for an ontology entry (concept, relationship, attribute, metric,
  rule) starts with the base IRI from `ontology.toml`, or with `urn:ontoform:<name>#` when none
  is set (05.4); vocabulary IRIs (`owl:`, `rdfs:`, `skos:`, `rr:`, `ofm:`) are not affected.
  (checked by: `tests/export.rs::base_iri_and_default`)
- [ ] AC6 — Every minted term has exactly one `rdfs:label` equal to its name in `ontology.toml`,
  and every entry with a description has it as `rdfs:comment` or `skos:definition` (which one
  is Open question 1); an entry without a description has neither.
  (checked by: `tests/export.rs::labels_and_descriptions`)
- [ ] AC7 — `export` takes no DDL (05.6). It runs `check`'s diagnostics that need no DDL (item 01
  AC9) and refuses an ontology for which any error-level one fails, printing the diagnostics,
  exiting with item 01's codes (1 for error diagnostics, 2 for a missing or unparsable file) and
  writing no output. Warnings, such as the abstract-concept report, go to stderr and do not stop
  the export unless `--deny-warnings` is given (item 01, Decision 01.8).
  (checked by: `tests/export.rs::refuses_invalid_ontology`)
- [ ] AC8 — `cargo tree -e normal` for the default build lists none of `oxttl`, `oxrdf`,
  `oxrdfio`, `rio_api`, `rio_turtle` or any `sophia` crate, and the stripped release binary is
  measured before and after this item, both sizes recorded in this spec with the date and
  commit. (checked by: a `cargo tree` step in
  `.claude/scripts/verify.sh`, and the build step that records binary size)

## Constraints from CLAUDE.md

- **Deterministic output:** `export` makes no LLM call and uses no clock or random input, like
  `check`. AC1 and AC2 check this.
- **`check` never calls an LLM:** `export` reuses `check`'s DDL-free diagnostics as a library
  function (AC7).
- **Every LLM call goes through `ResponseCache`:** not applicable; `export` makes none.
- **Lightweight:** no RDF crate enters the default build's non-dev dependencies (AC8).

## Risks and catches

- **A custom vocabulary limits interoperability.** Tools that do not know `ofm:` see metrics and
  rules as opaque individuals (05.2); only ontoform-aware tools can use them.
- **IRIs are a public contract.** Once published, the base IRI and naming scheme of exported
  terms are what other tools link to; changing them later breaks those links. The `urn:` default
  (05.4) is not resolvable on the web.
- **Blank nodes and ordering.** Turtle serializers differ in how they order triples and name
  blank nodes; without a fixed rule, AC2 fails.
- **Subject IRIs need a key.** Every `rr:TriplesMap` needs a subject map, which the ACME
  mapping builds from a key column (`Claim-{claim_identifier}`,
  `data.world_P&C_Insurance_Ontology_V1.r2rml:20`). Item 01's concept model (Decision 01.2) has a
  table and attributes but no key column, so where subject IRIs come from is Open question 2.
- **Table names in R2RML.** The ACME R2RML names tables with a database prefix
  (`myinsurancecompany.omg-pc-database.claim`, `data.world_P&C_Insurance_Ontology_V1.r2rml:21`);
  ontoform's R2RML uses the table names as written in `ontology.toml`, so the two mappings are not
  interchangeable without editing.
- **Comparison is not equality.** Exported terms will not share IRIs with the reference
  (`http://data.world/schema/insurance/`, `insurance.ttl:11`); comparing the two needs a mapping,
  which no item in 0.1 provides.

## Open questions

1. (plan stage) Which TOML field maps to `rdfs:comment` and which to `skos:definition` (05.1),
   given the description field item 01 carries.
2. Where R2RML subject IRIs come from: a key column added to item 01's concept model, or another
   rule (see Risks).
3. (plan stage) The `ofm:` vocabulary's namespace IRI and the properties of `ofm:Metric` and
   `ofm:Rule`.
4. (plan stage) Which RDF crate, if any, is the dev-dependency parser for AC3.
5. (plan stage) Where the two documents are written: two files, a directory, or stdout.
6. (plan stage) How names become IRI local names (spaces, non-ASCII), including escaping
   `<name>` in the default `urn:ontoform:<name>#`.

## How

_Left empty until Status is `Approved`._
