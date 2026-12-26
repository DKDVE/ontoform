# 05 — `export` to RDF/OWL (Turtle)

**Status:** Ready to merge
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

- **05.7 — Subject IRIs.** R2RML subject IRIs are `{base}concept/{concept}/{key values}`, using
  the concept's `key` from item 01 (Decision 01.11, made explicit by 01.12). (Kind-prefixed form
  decided by the person, 2026-12-26: plan decision P1.)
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
  `ofm:statement` and `ofm:predicate`. (`ofm:values` added by 05.14, 2026-12-22. `ofm:concept`,
  linking a metric to its concept's `owl:Class`, added as decided by the person, 2026-12-26.)
- **05.11 — Output.** `export --out-dir <dir>` (default `export/`) writes `ontology.ttl` and
  `mapping.r2rml.ttl`; nothing is written to stdout.
- **05.12 — Local names.** Names are percent-encoded as IRI path segments. Several key values are
  each percent-encoded and joined with `/`: `{base}concept/{concept}/{k1}/{k2}` (decided by the
  person, 2026-12-26).

Further decisions for this item (2026-12-22, fifth round: code values, after item 01's Decision
01.18):

- **05.13 — Values as SKOS.** Each attribute with `values` is exported as a `skos:ConceptScheme`
  with one `skos:Concept` per value: `skos:notation` holds the code, `skos:prefLabel` the meaning,
  and `skos:inScheme` links the concept to its scheme. The scheme's IRI is
  `{base}attribute/{concept}/{attribute}/values` and a value's IRI is
  `{base}attribute/{concept}/{attribute}/values/{code}`, each segment percent-encoded as in
  05.12 (kind-prefixed forms decided by the person, 2026-12-26: plan decision P1). Schemes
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

- [x] AC1 — `ontoform export` on item 01's committed ACME example writes `ontology.ttl` and
  `mapping.r2rml.ttl` into `export/` by default, or into the directory given with `--out-dir`,
  each byte-identical to a committed expected file, and writes nothing to stdout (05.11).
  (checked by: `tests/export.rs::acme_export_matches`)
- [x] AC2 — Exporting the same input 100 times, and exporting a copy of the input with its
  entries reordered, gives byte-identical output, with LF line endings only and exactly one
  final newline. (checked by: `tests/export.rs::output_is_stable`)
- [x] AC3 — Both documents parse as Turtle with an independent parser; in the ontology document
  every concept is exactly one `owl:Class`, every relationship one `owl:ObjectProperty`, every
  attribute one `owl:DatatypeProperty`, every metric one individual of `ofm:Metric` and every rule
  one individual of `ofm:Rule` (05.1, 05.2), and each of those totals equals the number of entries
  of that kind, so there are no extra terms. Each `ofm:Metric` carries `ofm:aggregation` and
  `ofm:measure`, exactly one `ofm:concept` whose object is its concept's `owl:Class` (added as
  decided by the person, 2026-12-26), plus `ofm:filter` and one `ofm:grain` per grain attribute
  when present; each `ofm:Rule` carries `ofm:statement`, plus `ofm:predicate` when present; each
  attribute with `values` carries exactly one `ofm:values` (05.14); the `ofm:` prefix is
  `https://dkdve.github.io/ontoform/ns#`, and no other `ofm:` term appears (05.10). (checked by:
  `tests/export.rs::parses_and_counts_match`)
- [x] AC9 — For a fixture with two attributes carrying `values` (one with a code that needs
  percent-encoding), the ontology document has one `skos:ConceptScheme` per such attribute and one
  `skos:Concept` per value, each with exactly one `skos:notation` equal to the code, one
  `skos:prefLabel` equal to the meaning and one `skos:inScheme` naming its attribute's scheme, at
  the IRIs of 05.13; the totals equal the numbers in the fixture, and an attribute without
  `values` mints no scheme. The attribute's `owl:DatatypeProperty` has exactly one `ofm:values`
  whose object is its scheme (05.14); an attribute without `values` has none. A fixture with an
  empty code is refused with `error[invalid-values]` and writes nothing (05.15, AC7; "empty
  code" decided by the person, 2026-12-26).
  (checked by: `tests/export.rs::values_as_skos`)
- [x] AC4 — In the R2RML document every concept with a table has one `rr:TriplesMap` whose logical
  table is that table, with exactly one `rr:subjectMap` whose template is
  `{base}concept/{concept}/{k1}/{k2}…`: the base IRI, `concept/`, the concept's name
  percent-encoded as an IRI path segment, then one `/`-separated slot per `key` column (05.7,
  05.12; kind-prefixed form decided by the person, 2026-12-26: plan decision P1), and one
  predicate-object map per attribute to its column; an abstract concept has none. A fixture with a
  name containing a space and a non-ASCII letter, and a two-column key, checks the encoding.
  (checked by: `tests/export.rs::r2rml_matches_mappings`)
- [x] AC5 — Every IRI minted for an ontology entry (concept, relationship, attribute, metric,
  rule, values scheme or value concept, 05.13) starts with the base IRI from `ontology.toml`, or
  with `urn:ontoform:<name>#` when none is set (05.4); vocabulary IRIs (`owl:`, `rdfs:`, `skos:`,
  `rr:`, `ofm:`) are not affected.
  (checked by: `tests/export.rs::base_iri_and_default`)
- [x] AC6 — Every minted term other than a values scheme or value concept (05.13) has exactly one
  `rdfs:label` equal to its name in `ontology.toml`, every entry with a description has exactly
  one `skos:definition` holding it, an entry without a description has none, and no `rdfs:comment`
  appears anywhere in either document (05.8). (checked by:
  `tests/export.rs::labels_and_descriptions`)
- [x] AC7 — `export` takes no DDL (05.6). It runs `check`'s diagnostics that need no DDL (item 01
  AC9) and refuses an ontology for which any error-level one fails, printing the diagnostics on
  stderr with stdout left empty, exiting with item 01's codes (1 for error diagnostics, 2 for a
  missing or unparsable file) and writing no output. Warnings, such as the abstract-concept
  report, go to stderr and do not stop the export unless `--deny-warnings` is given (item 01,
  Decision 01.8). A concept with a table and no `key` is one of these errors (05.9), tested by its
  own fixture. (checked by: `tests/export.rs::refuses_invalid_ontology`)
- [x] AC8 — `cargo tree -e normal` for the default build lists none of `oxttl`, `oxrdf`,
  `oxrdfio`, `rio_api`, `rio_turtle` or any `sophia` crate, and the stripped release binary is
  measured before and after this item, both sizes recorded in this spec with the date and commit.
  (checked by: a `cargo tree` step in `.claude/scripts/verify.sh`, and the build step that records
  binary size)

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
  IRI. Both are unlikely, but IRIs are a public contract (above). (Resolved by item 05,
  2026-12-26: plan decision P1, decided by the person, puts values under `attribute/` and subjects
  under `concept/`.)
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
   would get the IRI `{base}attribute/{concept}/{attribute}/values/` (aligned with P1,
   2026-12-26) and an empty `skos:notation`. If item
   01's Open question 6 is decided as proposed (an empty key is `error[invalid-values]`),
   `export` refuses such a file (AC7) and this case cannot occur. If it is decided otherwise,
   proposal: an empty code is percent-encoded like any other, giving the IRI above, with
   `skos:notation ""`.
5. (plan stage) Per-kind IRI segments (raised 2026-12-23 by the person, item 01 plan decision P7).
   Relationship names are unique among relationships but may equal a concept's name (item 01, P4),
   so IRIs minted from names alone can collide. IRIs need a path segment per kind, for example
   `{base}concept/{name}` and `{base}relationship/{name}`. The plan has to apply this to every
   minted IRI and say how it fits the IRI forms written in 05.7, 05.13 and AC4
   (`{base}{concept}/...`). (Resolved by item 05, 2026-12-26: plan decision P1, decided by the
   person.)

## How

Plan written 2026-12-26; the person settled its decisions the same day ("Decisions of the
person" below). `path:line` citations are to `main` at `1d8b5ec` (item 12 merged).
Facts about oxttl 0.2.6 and oxrdf 0.3.6 come from their crates.io records (`cargo info`, read
2026-12-26: MIT OR Apache-2.0, `rust-version` 1.87) and their source as downloaded by Cargo; they
have no `path:line`. The R2RML rules cited are from the W3C Recommendation "R2RML: RDB to RDF
Mapping Language" (2012), §7.3 (templates and IRI-safe encoding) and §5.1 (table names); the
IRI character classes from RFC 3987 §2.2.

### Answers to the plan-stage questions

1. **Parser for AC3 (Open question 1).** `oxttl = "0.2"` and `oxrdf = "0.3"`, both
   **dev-dependencies only**. oxttl's `TurtleParser` is a conforming Turtle 1.1 parser that also
   validates every IRI (it is not put in `lenient` or `unchecked` mode), so a malformed IRI the
   writer produced fails the tests. oxrdf names the parsed terms (`NamedNode`, `Literal`,
   `Term`); oxttl pins it to `=0.3.6`. Neither enters the default build's normal dependencies
   (AC8, checked by a new `verify.sh` step). The tests never compare our writer with oxttl's
   serializer: they parse our bytes and query the triples.
2. **Literal form (Open question 3).** Every literal ontoform writes is a plain string, `"..."`
   (an `xsd:string` in RDF 1.1), with **no language tag and no datatype**: `rdfs:label`,
   `skos:definition`, `skos:notation`, `skos:prefLabel` and the `ofm:` literals alike. The file
   declares no language, so a tag would be a guess, and `skos:notation` is a code, not
   language-tagged text. Strings are always single-line Turtle strings: `\` → `\\`, `"` → `\"`,
   LF → `\n`, CR → `\r`, TAB → `\t`, any other character below U+0020 and U+007F → `\uXXXX`
   (uppercase hex); every other character is written as UTF-8. One rule, so the bytes are
   fixed (AC2).
3. **Per-kind IRI segments (Open question 5).** Every minted IRI is `{base}{kind}/` followed by
   the path the spec writes after `{base}`, where `{kind}` is the kind of the entry the IRI
   belongs to. 05.7 and AC4 first wrote `{base}{concept}/…` and 05.13
   `{base}{concept}/{attribute}/values…`; P1 read them as `{base}concept/{concept}/…` and
   `{base}attribute/{concept}/{attribute}/values…`, and the person changed 05.7, 05.13 and AC4
   to these forms (2026-12-26; AC9 refers to 05.13's IRIs), and 05.12's example likewise
   (2026-12-26):

   | Term | IRI |
   |---|---|
   | concept (class) | `{base}concept/{c}` |
   | R2RML subject (05.7) | `{base}concept/{c}/{k1}/{k2}…` |
   | attribute (datatype property) | `{base}attribute/{c}/{a}` |
   | values scheme (05.13) | `{base}attribute/{c}/{a}/values` |
   | value concept (05.13) | `{base}attribute/{c}/{a}/values/{code}` |
   | relationship (object property) | `{base}relationship/{r}` |
   | metric | `{base}metric/{m}` |
   | rule | `{base}rule/{r}` |

   `{c}`, `{a}`, `{r}`, `{m}`, `{code}` are percent-encoded as in P2 below. No two terms can
   share an IRI: the first segment is the kind; within `concept/`, a class has two segments and
   a subject at least three (`key` is never empty: `missing-key`, `src/check/free.rs:217`,
   `:222`); within `attribute/`, an attribute has three segments, a scheme four ending in
   `values` and a value five; names are unique within each of these paths (concepts, metrics
   and rules share one namespace, relationships have their own and attributes are unique within
   their concept, `src/check/free.rs:161`); an encoded name never contains `/`; and R2RML
   IRI-safe encoding (§7.3) percent-encodes `/` in key values. This also removes both
   collisions listed under Risks ("Values IRIs share a path space with R2RML subjects"), since
   values now live under `attribute/` and subjects under `concept/`.

### Plan decisions

Proposed with the plan and accepted by the person on 2026-12-26 ("Decisions of the person").
P1 and P7's `ofm:concept` changed approved text (05.7, 05.10, 05.12, 05.13, AC3, AC4, AC9), by the
person's decision; the others change no acceptance criterion.

- **P1 — Kind segments** (Answer 3).
- **P2 — Percent-encoding (05.12).** A name or code becomes one path segment by the rule R2RML
  uses for column values in templates (§7.3, "IRI-safe"): every character that is not
  `iunreserved` (ASCII letters and digits, `-`, `.`, `_`, `~`, and RFC 3987's `ucschar`, which
  covers non-ASCII letters) is replaced by the `%XX` encoding of its UTF-8 bytes, uppercase hex.
  So `Claim Line` → `Claim%20Line`, `é` stays `é`, `A/B` → `A%2FB`. A segment that would be
  exactly `.` or `..` is written `%2E` or `%2E%2E`, so no IRI has a dot segment. This is the
  rule R2RML uses for key values, except the `.`/`..` case, which is ontoform's own: an R2RML
  processor applying §7.3 leaves a key value `..` as a dot segment of a subject IRI (see Plan
  risks). AC4's fixture checks a space and a non-ASCII letter.
- **P3 — Ontology IRI and header.** `ontology.ttl` starts with the base IRI itself as an
  `owl:Ontology`, with `rdfs:label` the ontology's `name` and `skos:definition` its
  `description` when present. It starts with the base, so AC5 holds; AC6 holds for it as for any
  minted term.
- **P4 — Base IRI.** `base_iri` when set (`src/ontology/model.rs:42`), else
  `urn:ontoform:{name}#` with `{name}` encoded as in P2 (05.4). `check` does not look at
  `base_iri` (item 01, AC11), so `export` checks it itself: it must start with a scheme
  (`[A-Za-z][A-Za-z0-9+.-]*:`) and contain none of the characters Turtle forbids in an IRI
  (below U+0021, `<>"{}|^` `` ` `` and `\`). Otherwise `export` prints ``error: base_iri `X` is
  not an absolute IRI`` on stderr, exits 1 and writes nothing, as for an error diagnostic
  (AC7). It is also refused when it contains a second `#` (every minted IRI would then have
  two) or a `%` not followed by two hex digits. No other check: the full RFC 3987 grammar is not
  applied (a malformed authority such as `http://[x` passes P4 and fails the AC3 parser), and a
  base that ends in neither `#` nor `/` is the author's choice.
- **P4a — Empty names, columns and key entries.** Item 01's `check` does not refuse an empty
  concept, attribute, relationship, metric or rule `name`, an empty attribute `column`, an
  empty `table` or an empty entry in `key` (`src/check/free.rs:213`, which refuses only an
  empty `key` list). Each would give an empty IRI segment, an `rr:column ""` or a `{}` template
  slot, none of which is valid R2RML. `export` refuses them: ``error: <kind> `<owner>` has an
  empty <field>`` on stderr (the first one found in P9's order), exit 1, nothing written, as for
  P4. A `check` diagnostic for them would be item 01's to add; this plan adds none.
- **P5 — Domains and ranges.** Each relationship's object property gets `rdfs:domain` its
  `from` concept and `rdfs:range` its `to` concept; each attribute's datatype property gets
  `rdfs:domain` its concept. These are what Protégé shows for a property and follow from the
  file alone. No `rdfs:range` for attributes (the type of a column needs the DDL, 05.6) and no
  cardinality restrictions (blank nodes, and OWL semantics the file does not state).
- **P6 — Annotation properties.** The ontology document declares the eight `ofm:` properties of
  05.10 and 05.14 and the four SKOS properties it uses as data (`skos:definition`,
  `skos:notation`, `skos:prefLabel`, `skos:inScheme`) as `owl:AnnotationProperty`, so an OWL
  tool loads the file without undeclared-property warnings, and annotations claim no OWL
  semantics (05.2). `ofm:Metric` and `ofm:Rule` are **not** declared as `owl:Class`: AC3 counts
  `owl:Class` subjects and allows none beyond the concepts. `ofm:values`, `ofm:grain` and
  `ofm:concept` have an IRI as object, which annotation properties allow.
- **P7 — What each metric and rule carries.** `ofm:concept` (its concept's class IRI),
  `ofm:aggregation` (the kebab-case name, e.g.
  `"count"`), `ofm:measure` (the column, as a string), `ofm:filter` (the expression verbatim),
  one `ofm:grain` per grain attribute whose object is that attribute's IRI; `ofm:statement` and
  `ofm:predicate` verbatim. `ofm:concept` was added to 05.10 by the person (2026-12-26).
- **P8 — R2RML shape.** One anonymous triples map per concept with a table, written as a Turtle
  blank-node property list (`[ a rr:TriplesMap ; … ] .`), so no blank-node label exists to
  order (Risks, "Blank nodes and ordering"), and no IRI is minted for it (AC5 and AC6 cover
  ontology entries; a triples map has no name in `ontology.toml`). Inside:
  `rr:logicalTable [ rr:tableName "T" ]` (the table as written: no SQL identifier quoting is
  added, so a table or column whose name needs delimiting in SQL must be written delimited in
  `ontology.toml`; see Plan risks), `rr:subjectMap
  [ rr:template "…" ; rr:class <concept IRI> ]`, and one `rr:predicateObjectMap [ rr:predicate
  <attribute IRI> ; rr:objectMap [ rr:column "C" ] ]` per attribute. In the template, the
  literal part is the encoded IRI prefix and each slot is `{column}` with `\`, `{` and `}` in
  the column name escaped by a backslash (§7.3); the base cannot contain them (P4).
- **P9 — Order.** Both documents follow one fixed order, independent of file order (AC2).
  `ontology.ttl`: the header line, the prefixes, the `owl:Ontology` block (P3), the
  `owl:AnnotationProperty` declarations (P6) sorted by IRI, then the entries. `mapping.r2rml.ttl`:
  the header line, the prefix, then one triples map per tabled concept by concept name. Entries:
  concepts by name (byte order), each followed by its attributes by name, each attribute followed
  by its scheme and then its values by code; then relationships, metrics and rules, each by name.
  Objects of one predicate are sorted and repeats dropped (`ofm:grain` by attribute IRI, so `grain
  = ["status", "status"]` gives one triple, as RDF would anyway). `key` keeps its order, which is
  meaningful (05.7). Within a subject, predicates come in a fixed order: `a`, `rdfs:label`,
  `skos:definition`, then the kind's own (`rdfs:domain`, `rdfs:range`, `ofm:values`,
  `ofm:concept`, `ofm:aggregation`, `ofm:measure`, `ofm:filter`, `ofm:grain`, `ofm:statement`,
  `ofm:predicate`, `skos:notation`, `skos:prefLabel`, `skos:inScheme`). Minted IRIs are written in
  full (`<…>`), never as prefixed names, so no Turtle local-name escaping is needed; vocabulary
  terms use fixed prefixes declared at the top of each file whether used or not (`owl`, `rdfs`,
  `skos`, `ofm` in `ontology.ttl`; `rr` in `mapping.r2rml.ttl`). One blank line between subjects,
  LF only, exactly one final newline. A first line `# Written by ontoform export from
  ontology.toml; edit that file instead.` names no version or path, so a release or a different
  directory does not change the bytes.
- **P10 — Writing.** Both documents are rendered in memory before anything touches the disk; on a
  refusal (P4, P4a, AC7) the out directory is not even created. Then `--out-dir` is created if
  missing and each file is written to a temporary name in that directory and then renamed over the
  old one: they are generated output meant to be re-exported and committed. If the second write or
  rename fails, the first file is already replaced; the error names the file that failed. The
  temporary names are fixed, `.ontology.ttl.tmp` and `.mapping.r2rml.ttl.tmp` in the out directory
  (standard library only; `tempfile` is not a normal dependency of every build), and a temporary
  file is removed when its write fails. Refusals are checked in a fixed order, so stderr is
  deterministic: `check` diagnostics (AC7), then the base IRI (P4), then P4a in P9's order; the
  first refusal stops the export. An I/O error is exit 1 with the path in the message.

A sketch of the ACME output (one concept, one relationship; full files are the AC1 goldens):

```turtle
<https://example.com/acme#concept/claim> a owl:Class ;
    rdfs:label "claim" ;
    skos:definition "A request for payment under a policy." .

<https://example.com/acme#attribute/claim/status> a owl:DatatypeProperty ;
    rdfs:label "status" ;
    skos:definition "The claim's status code." ;
    rdfs:domain <https://example.com/acme#concept/claim> .

[ a rr:TriplesMap ;
    rr:logicalTable [ rr:tableName "Claim" ] ;
    rr:subjectMap [ rr:template "https://example.com/acme#concept/claim/{Claim_Identifier}" ;
        rr:class <https://example.com/acme#concept/claim> ] ;
    rr:predicateObjectMap [ rr:predicate <https://example.com/acme#attribute/claim/status> ;
        rr:objectMap [ rr:column "Claim_Status_Code" ] ] ] .
```

### Design

**Module `src/export/` (no Cargo feature: 07.2 names only `extract` and `mcp`).** Standard
library only; no new normal dependency.

```rust
// src/export/mod.rs
pub use error::ExportError;
/// The two files `export` writes (05.11).
pub const ONTOLOGY_FILE: &str = "ontology.ttl";
// Every const, struct field and enum field gets its own `///` (`src/lib.rs:12`).
/// The R2RML mapping's file name.
pub const MAPPING_FILE: &str = "mapping.r2rml.ttl";
/// Both documents, rendered.
pub struct Documents {
    /// `ontology.ttl`.
    pub ontology: String,
    /// `mapping.r2rml.ttl`.
    pub mapping: String,
}
/// Renders both documents. `ontology` must have passed `check_without_schema` with no error.
pub fn render(ontology: &Ontology) -> Result<Documents, ExportError>;
/// Creates `out_dir` if needed and writes both files (P10).
pub fn write(documents: &Documents, out_dir: &Path) -> Result<(), ExportError>;

// src/export/iri.rs — P1, P2, P4
pub(crate) fn encode_segment(text: &str) -> String;
pub(crate) fn base_iri(ontology: &Ontology) -> Result<String, ExportError>;
pub(crate) struct Iris<'a> { base: &'a str }   // concept(), attribute(), scheme(), value(),
                                              // relationship(), metric(), rule(),
                                              // subject_template()
// src/export/turtle.rs — literal and template escaping (Answer 2, P8), and a small block
// writer: subject, then (predicate, objects) pairs in the order given, ` ;`/` ,`/` .` layout.
// src/export/owl.rs — ontology.ttl (05.1, 05.2, 05.8, 05.10, 05.13, 05.14, P3, P5–P7, P9)
// src/export/r2rml.rs — mapping.r2rml.ttl (05.3, 05.7, P8)

// src/export/error.rs — thiserror
pub enum ExportError {
    /// P4.
    InvalidBaseIri(String),
    /// P4a: the message names the entry and the empty field.
    Empty(String),
    /// An entry `check_without_schema` refuses reached `render` (a missing name or key,
    /// malformed values); never returned for a checked ontology.
    Unchecked(String),
    /// Creating the directory or writing a file failed.
    Write {
        /// The directory or file.
        path: PathBuf,
        /// The I/O error.
        source: std::io::Error,
    },
}
```

`render` never panics on an unchecked ontology: a missing name, a tabled concept without key,
or `Values::Malformed` returns `Unchecked` (no `unwrap`, CLAUDE.md). Strings are built with
`String` and `push_str`/`write!` into a `String`; sorting uses `BTreeMap`/sorted `Vec`s of
references, no clones of the model.

**CLI (`src/main.rs`).** `ontoform export [ONTOLOGY] [--out-dir DIR] [--deny-warnings]`;
`ONTOLOGY` defaults to `ontology.toml` and `--out-dir` to `export` (05.11). Like `serve`
(`src/main.rs:279`): `check::load_ontology` (`src/check/mod.rs:97`; a `CheckError` exits 2 through
`src/main.rs:53`), `check_without_schema` (`src/check/mod.rs:49`), every diagnostic through
`render_human` to **stderr**, and exit 1 if `exit_code(&diagnostics, deny_warnings)`
(`src/check/mod.rs:106`) is non-zero, before anything is written (AC7). Warnings such as
`abstract-concept` (`src/check/code.rs:149`) print and do not stop the export unless
`--deny-warnings`. Then `render`, then `write`. Nothing is printed on stdout, ever (05.11). An
`ExportError` exits 1 (the fall-through `1` of `exit_code`, `src/main.rs:69`), its message on
stderr as for every error. `export` is in every build, so it has no stub.

**Gate (`.claude/scripts/verify.sh`).** A step "no RDF crates in the default build" (AC8): `cargo
tree -e normal --prefix none` must list none of `oxttl`, `oxrdf`, `oxrdfio`, `rio_api`,
`rio_turtle`, or a crate whose name starts with `sophia`; it loops over the default features,
`--no-default-features` and `--no-default-features --features mcp`, in the same shape as
`no_llm_in_default_build`. A second new step runs `cargo test $flags --no-default-features --test
export` next to the existing `check` one, since `export` is in every build. The closing summary
line of `verify.sh` names the new steps.

**CI time.** CI's `timeout-minutes: 10` comes from a measured cold run
(`.github/workflows/ci.yml:18`). The dev-dependencies add compile time to the gate's test
builds, so step 9 re-measures a cold CI-equivalent run of `verify.sh` and records it; if it
nears the limit, the person decides a new one (item 12's method).

### What the dev-dependencies add

oxttl 0.2.6 depends on `oxrdf` 0.3.6, `oxiri` 0.2, `oxilangtag` 0.1, `memchr` 2 and
`thiserror` (already in the build), all MIT OR Apache-2.0. They are compiled for tests only;
the default, `--no-default-features` and `mcp` normal trees are unchanged, which the AC8 step
checks. No new normal dependency, so this plan expects the binary to grow only by the export
code itself; per CLAUDE.md the growth is measured, not estimated: step 1 records the stripped
release binary for the default build and `--no-default-features` at `main`, step 9 records both
again on the branch, under a Measurements heading with date, commit, machine and CPU (AC8).

### Files touched

- `Cargo.toml`, `Cargo.lock`: `oxttl = "0.2"`, `oxrdf = "0.3"` under `[dev-dependencies]`;
  `[[test]] name = "export"` with no required feature.
- `src/lib.rs`: `pub mod export;` and its doc line.
- New `src/export/{mod,error,iri,turtle,owl,r2rml}.rs`.
- `src/main.rs`: the `export` subcommand.
- New `tests/export.rs`.
- New `tests/fixtures/export/`: `acme/ontology.ttl` and `acme/mapping.r2rml.ttl` (AC1's
  expected files, written by the code at step 7 and reviewed by hand line by line against
  `examples/acme/ontology.toml`), `acme-reordered.toml` (AC2), `values.toml` and
  `values-no-base.toml` (AC9, AC5), `encoding.toml` (AC4), `empty-code.toml`,
  `missing-key.toml`, `bad-base-iri.toml`, `empty-key-column.toml` and `abstract-only.toml`
  (AC7).
- `.claude/scripts/verify.sh`: the AC8 step, the `--no-default-features --test export` step,
  and the closing summary line.
- This spec: Measurements, ticked criteria.

Public API changes: the new `ontoform::export` module (`render`, `write`, `Documents`,
`ExportError`, `ONTOLOGY_FILE`, `MAPPING_FILE`). Nothing existing changes.

### Test plan

`tests/export.rs` runs the built binary (`CARGO_BIN_EXE_ontoform`) in a `tempfile` directory
for the CLI criteria, and calls `ontoform::export::render` for the rest. Triples are read with
`oxttl::TurtleParser::new().for_slice(...)`, collected into a `Vec<oxrdf::Triple>`, and queried
by small helpers (subjects of a type, objects of a subject and predicate). All tests are
synchronous `#[test]`s.

| Test | Checks |
|---|---|
| `acme_export_matches` | AC1: `export examples/acme/ontology.toml` (copied into the temp dir) writes `export/ontology.ttl` and `export/mapping.r2rml.ttl` equal byte for byte to `tests/fixtures/export/acme/`; a second run with `--out-dir out` writes the same bytes into `out/`; stdout is empty in both; stderr has the `abstract-concept` warning for `party`; exit 0. |
| `output_is_stable` | AC2: `render` on the parsed ACME example 100 times gives the same `Documents`, and three `export` runs of the binary into three directories write the same bytes as `render`; `acme-reordered.toml` (concepts, attributes, relationships, metrics, rules and a `values` table in another order, `grain` reversed) renders to the same bytes; neither document contains `\r`, and each ends in exactly one `\n`. |
| `parses_and_counts_match` | AC3: on ACME and on `values.toml`, both documents parse; `owl:Class` subjects = concepts, `owl:ObjectProperty` = relationships, `owl:DatatypeProperty` = attributes, `ofm:Metric` = metrics, `ofm:Rule` = rules, each entry's IRI typed exactly once; each metric has one `ofm:concept` naming its concept's IRI, one `ofm:aggregation` and one `ofm:measure`, one `ofm:filter` when the file has one and none otherwise, and as many `ofm:grain` as distinct grain attributes; each rule one `ofm:statement` and `ofm:predicate` when present; each attribute with `values` exactly one `ofm:values`; the `ofm` prefix maps to `https://dkdve.github.io/ontoform/ns#`; every IRI in that namespace is one of the ten terms. |
| `values_as_skos` | AC9: on `values.toml` (two attributes with `values`, one code `A B/é` that needs encoding, and one attribute without), schemes and value concepts are at the IRIs of Answer 3, one `skos:ConceptScheme` per such attribute, one `skos:Concept` per value with exactly one `skos:notation` (the code), `skos:prefLabel` (the meaning) and `skos:inScheme` (its scheme); the attribute without `values` has no scheme and no `ofm:values`; each with `values` has one `ofm:values` naming its scheme. `export empty-code.toml` exits 1 with `error[invalid-values]` on stderr, empty stdout, and no out directory. |
| `r2rml_matches_mappings` | AC4: on ACME and on `encoding.toml` (a concept `Claim Line é` with a two-column key and two attributes, plus an abstract concept), one `rr:TriplesMap` per concept with a table, found by its `rr:tableName`; exactly one `rr:subjectMap` whose `rr:template` is `{base}concept/Claim%20Line%20é/{K1}/{K2}`; one predicate-object map per attribute whose `rr:column` is the attribute's column and `rr:predicate` its IRI; no triples map for the abstract concept; total triples maps = tabled concepts. |
| `base_iri_and_default` | AC5: on `values.toml` (`base_iri` set) and `values-no-base.toml` (none, name `values test`), every IRI outside the `owl`, `rdf`, `rdfs`, `skos`, `rr`, `ofm` and `xsd` namespaces, in either document, starts with the base or with `urn:ontoform:values%20test#`, and every `rr:template` does too. |
| `labels_and_descriptions` | AC6: on ACME and `values.toml`, every subject typed `owl:Ontology`, `owl:Class`, `owl:ObjectProperty`, `owl:DatatypeProperty`, `ofm:Metric` or `ofm:Rule` has exactly one `rdfs:label` equal to its name; entries with a description have exactly one `skos:definition` equal to it, entries without have none; no `rdfs:comment` triple in either document; schemes and value concepts have no `rdfs:label`. |
| `refuses_invalid_ontology` | AC7: `missing-key.toml` (a concept with a table and no `key`) exits 1 with `error[missing-key]` on stderr; `bad-base-iri.toml` exits 1 with the P4 message; `empty-key-column.toml` (`key = [""]`) exits 1 with the P4a message; a missing file and a Turtle file exit 2; each with empty stdout and no out directory. `abstract-only.toml` (one abstract concept) exits 0 with its warning on stderr and writes both files, and exits 1 with `--deny-warnings`, writing nothing. |

Unit tests in `src/export/`: `encode_segment` (ASCII kept, space, `/`, `%`, `#`, `{`, a non-ASCII
letter kept, a private-use character encoded, `.` and `..`); P4a's `Empty` for an empty concept
name, attribute column, table and key entry, each naming the entry; Turtle string escaping (quote,
backslash, LF, CR, TAB, U+0000, U+007F, non-ASCII); template escaping of `{`, `}`, `\` in a column
name; P4 accepted and refused bases; a second `#` and a bad `%`; the default base for a name with
a space; `Unchecked` for a tabled concept without key and for malformed values. Proptest
invariants: for any string, `encode_segment` gives only `iunreserved` characters and `%XX`
triples, never `/`, never `.` or `..`, and decoding the `%XX` triples gives back the input; any
Turtle string literal written for any string parses with oxttl back to the same string (unit tests
may use dev-dependencies); and for generated small ontologies (concepts with and without tables,
attributes with `values`, relationships, metrics with grain, rules), any permutation of the
entries renders to the same bytes, and both documents parse.

AC8: the `verify.sh` step above, and the two measurements (steps 1 and 9).

### Cache and determinism

No LLM call and no `ResponseCache`: `export` has no dependency that can make one, and the
module uses no clock, randomness, environment or hash-map iteration. The output is a function
of the parsed `ontology.toml` alone (05.6): file order is erased by the sorts of P9, the
header line names no version or path, and every literal and IRI has one written form (Answer
2, P2). No replay cache is added or re-recorded.

### Steps

Each step is one commit; tests first where the step has behaviour.

1. Record the "before" stripped release binary sizes (default and `--no-default-features`) at
   `main` in this spec.
2. `Cargo.toml`: dev-dependencies and `[[test]] export`; `src/export/error.rs`, `iri.rs` with
   `encode_segment` and `base_iri`, and their unit and proptest tests.
3. `src/export/turtle.rs`: literal and template escaping and the block writer, with tests.
4. `src/export/owl.rs`: `ontology.ttl`, with unit tests for each kind (P3, P5–P7, P9).
5. `src/export/r2rml.rs` and `render`/`write` in `mod.rs`, with unit tests; the permutation
   proptest.
6. The `export` subcommand with `refuses_invalid_ontology` and its fixtures (tests first).
7. The ACME goldens (written by the code, reviewed by hand) and the other fixtures;
   `acme_export_matches`, `output_is_stable`, `parses_and_counts_match`, `values_as_skos`,
   `r2rml_matches_mappings`, `base_iri_and_default`, `labels_and_descriptions`. Steps 4–5's
   unit tests come first in their steps; these acceptance tests can only run once the CLI exists.
8. `verify.sh` AC8 step and the `--no-default-features` export test step; `/verify` passes.
9. Record the "after" sizes and the cold gate time under Measurements; rust-reviewer on
   `git diff main...HEAD`, fixes, `/verify`, tick criteria, `Ready to merge`.

### Plan risks

Added by this plan; the approved Risks section is not reworded (one dated resolution note added).

- **Dot segments from key values.** P2 writes a name `..` as `%2E%2E`, but an R2RML processor
  encodes key values by §7.3 alone, so a key value `.` or `..` becomes a dot segment of a
  subject IRI, which IRI resolution may remove.
- **SQL identifiers in R2RML.** `rr:tableName` and `rr:column` are SQL identifiers (R2RML
  §5.1). ontoform writes them as `ontology.toml` has them, with no quoting, so a name with a
  space or whose case matters must be written delimited in the file for an R2RML processor to
  find it; this adds to "Table names in R2RML" above.

### Decisions of the person

Settled on 2026-12-26:

1. P1 accepted. 05.7, 05.13 and AC4 changed to the kind-prefixed forms: subject IRIs
   `{base}concept/{concept}/{k1}/…` and value schemes
   `{base}attribute/{concept}/{attribute}/values…`, each marked as decided by the person.
   05.12's example changed to match, marked the same way.
2. `ofm:concept` added now: each exported metric names the concept it belongs to. Added to
   05.10's list of terms and to AC3's checks; P6, P7 and P9 updated to match.
3. P4, P4a, P5 and P6 accepted as written.
4. AC9's "a fixture with an empty key" changed to "an empty code", marked as decided by the
   person, so it is not confused with P4a's empty `key` entry.

### Build notes

Recorded by the build, 2026-12-26; the approved text above is not reworded.

- **P4a messages.** P4a's template is ``<kind> `<owner>` has an empty <field>``. The messages
  are: ``concept `c` has an empty table``, ``concept `c` has an empty key entry``, ``attribute
  `s` of concept `c` has an empty column`` (an attribute name is unique only within its concept,
  so the concept is named too), and, where the empty field is the name itself and there is no
  owner to quote, `a concept has an empty name`, ``concept `c` has an attribute with an empty
  name``, `a relationship has an empty name`, `a metric has an empty name`, `a rule has an
  empty name`. Each is printed as `error: …` with exit 1 (`src/export/mod.rs`, `refuse_empty`).
- **AC2's reordered ACME.** `examples/acme/ontology.toml` has one attribute per concept and a
  one-entry `grain`, so `acme-reordered.toml` cannot reorder attributes or reverse the grain; it
  repeats the grain entry instead. Attribute order and a reversed grain are covered by
  `values-reordered.toml` (also in `output_is_stable`) and by the permutation proptest
  `export::tests::any_order_renders_the_same_bytes`.
- **Object order.** Objects of one predicate are sorted by the term without its `<…>`, so IRIs
  sort as IRIs (`…/s` before `…/s2`), as P9 says for `ofm:grain` (rust-reviewer finding).

### Measurements

Recorded by the build (AC8; What the dev-dependencies add). Machine: WSL2 on Linux 6.6.87.2,
Intel(R) Core(TM) i5-10300H CPU @ 2.50GHz, 8 logical CPUs; rustc 1.100.1. Model: none, cache:
none (`export` makes no LLM call). Each build is a clean `cargo build --release` into an empty
target directory; the size is the binary after `strip`.

| When | Commit | Build | Stripped release binary | Clean release build |
|---|---|---|---|---|
| Before (2026-12-26) | `main` at `1d8b5ec` | default (`extract`, `mcp`) | 11,082,848 bytes | 221.3 s |
| Before (2026-12-26) | `main` at `1d8b5ec` | `--no-default-features` | 3,258,488 bytes | 60.3 s |
| After (2026-12-26) | `feat/05-export-turtle` at `decc4ec` | default (`extract`, `mcp`) | 11,181,440 bytes | not timed |
| After (2026-12-26) | `feat/05-export-turtle` at `decc4ec` | `--no-default-features` | 3,363,424 bytes | not timed |
| After (2026-12-26) | `feat/05-export-turtle` at `decc4ec` | `--no-default-features --features mcp` | 4,834,272 bytes | not timed |

The "before" builds ran while debug builds of this branch were compiling on the same machine,
so their times are high by an unknown amount; the sizes do not depend on it.

**AC8.** `export` adds 98,592 bytes to the stripped default binary (11,082,848 → 11,181,440,
+0.9%) and 104,936 bytes to the `--no-default-features` binary (3,258,488 → 3,363,424, +3.2%):
the export code itself, with no new normal dependency. `cargo tree -e normal` lists no RDF crate
in the default, `--no-default-features` or `mcp`-only build (the `verify.sh` step "no RDF crates
in the shipped builds"). A first "after" measurement at `3d9c72c`, before the rust-reviewer
fixes, gave 11,172,544 and 3,360,344 bytes.

**Cold gate time (step 9).** `VERIFY_CARGO_FLAGS=--locked bash .claude/scripts/verify.sh` with an
empty `CARGO_TARGET_DIR`, run back to back on the machine above with nothing else building, both
passing:

| Commit | Cold `verify.sh` |
|---|---|
| `main` at `1d8b5ec` | 724.3 s |
| `feat/05-export-turtle` at `decc4ec` | 676.4 s |

The difference is within run-to-run noise on this machine: the branch adds the oxttl/oxrdf test
builds and two gate steps but no measurable time here. This machine is about twice as slow as
CI's runner (item 12 measured a 6 min 2 s cold CI run of `main`'s gate), so this gives no reason
to change CI's `timeout-minutes: 10`; the branch's first CI run is the real check.

