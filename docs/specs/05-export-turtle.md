# 05 — `export` to RDF/OWL (Turtle)

**Status:** Approved
**Backlog item:** 05 · **Depends on:** 01

Sources cited below. Every `path:line` points to:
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

Further decisions for this item (2026-12-22, second round):

- **05.7 — Subject IRIs.** R2RML subject IRIs are `{base}{concept}/{key values}`, using the
  concept's `key` from item 01 (Decision 01.11, made explicit by 01.12).
- **05.8 — Descriptions.** Descriptions are written only as `skos:definition`; `rdfs:comment` is
  never written. This settles which of the two properties named in 05.1 is used.

Further decision for this item (2026-12-22, third round):

- **05.9 — Key required.** `export` requires `key` on every concept with a table and needs no DDL
  (05.6 stands). `extract` always writes `key` (item 02, Decision 02.14), and `check` reports a
  concept with a table and no `key` as an error, with or without the DDL (item 01, Decision
  01.12).

Further decisions for this item (2026-12-22, fourth round):

- **05.10 — The `ofm:` vocabulary.** Namespace `https://dkdve.github.io/ontoform/ns#`; terms
  `ofm:Metric`, `ofm:Rule`, `ofm:aggregation`, `ofm:measure`, `ofm:filter`, `ofm:grain`,
  `ofm:statement` and `ofm:predicate`. (`ofm:values` added by 05.14, 2026-12-22.)
- **05.11 — Output.** `export --out-dir <dir>` (default `export/`) writes `ontology.ttl` and
  `mapping.r2rml.ttl`; nothing is written to stdout.
- **05.12 — Local names.** Names are percent-encoded as IRI path segments. Several key values are
  each percent-encoded and joined with `/`: `{base}{concept}/{k1}/{k2}`.

Further decisions for this item (2026-12-22, fifth round: code values, after item 01's Decision
01.18):

- **05.13 — Values as SKOS.** Each attribute with `values` is exported as a `skos:ConceptScheme`
  with one `skos:Concept` per value: `skos:notation` holds the code, `skos:prefLabel` the meaning,
  and `skos:inScheme` links the concept to its scheme. The scheme's IRI is
  `{base}{concept}/{attribute}/values` and a value's IRI is
  `{base}{concept}/{attribute}/values/{code}`, each segment percent-encoded as in 05.12. Schemes
  and value concepts carry no `rdfs:label`; their names are the code and the meaning above. Values
  are not part of the R2RML mapping.

Further decisions for this item (2026-12-22, sixth round):

- **05.14 — `ofm:values`.** The vocabulary of 05.10 gains `ofm:values`: the attribute's
  `owl:DatatypeProperty` is its subject and the attribute's `skos:ConceptScheme` (05.13) its
  object. Resolves Open question 2.
- **05.15 — No empty codes.** An empty code cannot reach `export`: it is `error[invalid-values]`
  in `check` (item 01, Decision 01.20), which `export` runs (AC7). Resolves Open question 4.

Note (2026-12-23): relationships now have names. Item 01's plan decision P4 gives every
relationship a required `name`, unique among relationships (item 01, Decision 01.5 as refined by
P3 and P4), so the `rdfs:label` of AC6 and the minted IRI of AC5 have a name to use for a
relationship.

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
- No R2RML mapping of attribute values: 05.13 exports them in the ontology document only.
- No relationships in the R2RML document (no `rr:RefObjectMap` or join conditions); 05.3 maps
  concepts and attributes only.

## Acceptance criteria

- [ ] AC1 — `ontoform export` on item 01's committed ACME example writes `ontology.ttl` and
  `mapping.r2rml.ttl` into `export/` by default, or into the directory given with `--out-dir`,
  each byte-identical to a committed expected file, and writes nothing to stdout (05.11).
  (checked by: `tests/export.rs::acme_export_matches`)
- [ ] AC2 — Exporting the same input 100 times, and exporting a copy of the input with its
  entries reordered, gives byte-identical output, with LF line endings only and exactly one
  final newline. (checked by: `tests/export.rs::output_is_stable`)
- [ ] AC3 — Both documents parse as Turtle with an independent parser; in the ontology document
  every concept is exactly one `owl:Class`, every relationship one `owl:ObjectProperty`, every
  attribute one `owl:DatatypeProperty`, every metric one individual of `ofm:Metric` and every rule
  one individual of `ofm:Rule` (05.1, 05.2), and each of those totals equals the number of entries
  of that kind, so there are no extra terms. Each `ofm:Metric` carries `ofm:aggregation` and
  `ofm:measure`, plus `ofm:filter` and one `ofm:grain` per grain attribute when present; each
  `ofm:Rule` carries `ofm:statement`, plus `ofm:predicate` when present; each attribute with
  `values` carries exactly one `ofm:values` (05.14); the `ofm:` prefix is
  `https://dkdve.github.io/ontoform/ns#`, and no other `ofm:` term appears (05.10).
  (checked by: `tests/export.rs::parses_and_counts_match`)
- [ ] AC9 — For a fixture with two attributes carrying `values` (one with a code that needs
  percent-encoding), the ontology document has one `skos:ConceptScheme` per such attribute and one
  `skos:Concept` per value, each with exactly one `skos:notation` equal to the code, one
  `skos:prefLabel` equal to the meaning and one `skos:inScheme` naming its attribute's scheme, at
  the IRIs of 05.13; the totals equal the numbers in the fixture, and an attribute without
  `values` mints no scheme. The attribute's `owl:DatatypeProperty` has exactly one `ofm:values`
  whose object is its scheme (05.14); an attribute without `values` has none. A fixture with an
  empty key is refused with `error[invalid-values]` and writes nothing (05.15, AC7).
  (checked by: `tests/export.rs::values_as_skos`)
- [ ] AC4 — In the R2RML document every concept with a table has one `rr:TriplesMap` whose
  logical table is that table, with exactly one `rr:subjectMap` whose template is
  `{base}{concept}/{k1}/{k2}…`: the base IRI, the concept's name percent-encoded as an IRI path
  segment, then one `/`-separated slot per `key` column (05.7, 05.12), and one predicate-object
  map per attribute to its column; an abstract concept has none. A fixture with a name containing
  a space and a non-ASCII letter, and a two-column key, checks the encoding.
  (checked by: `tests/export.rs::r2rml_matches_mappings`)
- [ ] AC5 — Every IRI minted for an ontology entry (concept, relationship, attribute, metric,
  rule, values scheme or value concept, 05.13) starts with the base IRI from `ontology.toml`, or
  with `urn:ontoform:<name>#` when none is set (05.4); vocabulary IRIs (`owl:`, `rdfs:`, `skos:`,
  `rr:`, `ofm:`) are not affected.
  (checked by: `tests/export.rs::base_iri_and_default`)
- [ ] AC6 — Every minted term other than a values scheme or value concept (05.13) has exactly one
  `rdfs:label` equal to its name in `ontology.toml`,
  every entry with a description has exactly one `skos:definition` holding it, an entry without
  a description has none, and no `rdfs:comment` appears anywhere in either document (05.8).
  (checked by: `tests/export.rs::labels_and_descriptions`)
- [ ] AC7 — `export` takes no DDL (05.6). It runs `check`'s diagnostics that need no DDL (item 01
  AC9) and refuses an ontology for which any error-level one fails, printing the diagnostics on
  stderr with stdout left empty, exiting with item 01's codes (1 for error diagnostics, 2 for a
  missing or unparsable file) and writing no output. Warnings, such as the abstract-concept report, go to stderr and do not stop
  the export unless `--deny-warnings` is given (item 01, Decision 01.8). A concept with a table
  and no `key` is one of these errors (05.9), tested by its own fixture.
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
- **Subject IRIs need a key.** Every `rr:TriplesMap` needs a subject map, which the ACME mapping
  builds from a key column (`Claim-{claim_identifier}`,
  `data.world_P&C_Insurance_Ontology_V1.r2rml:20`). 05.9 requires `key` in the file, so a
  hand-written ontology must carry it; a missing one is refused (AC7).
- **Table names in R2RML.** The ACME R2RML names tables with a database prefix
  (`myinsurancecompany.omg-pc-database.claim`, `data.world_P&C_Insurance_Ontology_V1.r2rml:21`);
  ontoform's R2RML uses the table names as written in `ontology.toml`, so the two mappings are not
  interchangeable without editing.
- **Values IRIs share a path space with R2RML subjects.**
  `{base}{concept}/{attribute}/values/{code}` (05.13) and a subject IRI
  `{base}{concept}/{k1}/{k2}/{k3}` (05.7) can collide in two ways: a two-column key whose values
  are an attribute name and `values` gives the scheme's IRI `{base}{concept}/{attribute}/values`,
  and a three-column key whose values are an attribute name, `values` and a code gives a value's
  IRI. Both are unlikely, but IRIs are a public contract (above).
- **Comparison is not equality.** Exported terms will not share IRIs with the reference
  (`http://data.world/schema/insurance/`, `insurance.ttl:11`); comparing the two needs a mapping,
  which no item in 0.1 provides.

## Open questions

1. (plan stage) Which RDF crate, if any, is the dev-dependency parser for AC3.
2. Resolved 2026-12-22 by 05.14. Linking a values scheme to its attribute (raised 2026-12-22;
   not plan stage, as it adds a term to the published vocabulary of 05.10 or uses one from
   outside it). SKOS has no property from a datatype property to a concept scheme. Proposal: a
   new term `ofm:values`, with the attribute's `owl:DatatypeProperty` as subject and the
   `skos:ConceptScheme` as object; AC3's list of `ofm:` terms then grows by one.
3. (plan stage) The literal form of `skos:notation` and `skos:prefLabel` (plain string or typed,
   with or without a language tag), fixed for byte-stable output (AC2).
4. Resolved 2026-12-22 by 05.15. An empty code (raised 2026-12-22 by the spec review; not plan
   stage, as it decides an IRI that `export` publishes). Under 05.13 a value with an empty code
   would get the IRI `{base}{concept}/{attribute}/values/` and an empty `skos:notation`. If item
   01's Open question 6 is decided as proposed (an empty key is `error[invalid-values]`),
   `export` refuses such a file (AC7) and this case cannot occur. If it is decided otherwise,
   proposal: an empty code is percent-encoded like any other, giving the IRI above, with
   `skos:notation ""`.
5. (plan stage) Per-kind IRI segments (raised 2026-12-23 by the person, item 01 plan decision
   P7). Relationship names are unique among relationships but may equal a concept's name (item
   01, P4), so IRIs minted from names alone can collide. IRIs need a path segment per kind, for
   example `{base}concept/{name}` and `{base}relationship/{name}`. The plan has to apply this
   to every minted IRI and say how it fits the IRI forms written in 05.7, 05.13 and AC4
   (`{base}{concept}/...`).

## How

_Left empty until Status is `Approved`._
