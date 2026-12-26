//! Integration tests of `ontoform export` (spec 05). No test needs a feature, an API key or
//! the network.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use ontoform::export::{render, Documents, MAPPING_FILE, ONTOLOGY_FILE};
use ontoform::ontology::{parse, Ontology, Parsed, Values};
use oxrdf::{NamedOrBlankNode, Term};

/// The repository root.
fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// A fixture of `tests/fixtures/export/`.
fn fixture(name: &str) -> PathBuf {
    root().join("tests/fixtures/export").join(name)
}

/// What one run of the binary did.
struct Run {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

/// Runs `ontoform export <args>` in `dir`.
fn export(dir: &Path, args: &[&str]) -> Run {
    let output = Command::new(env!("CARGO_BIN_EXE_ontoform"))
        .arg("export")
        .args(args)
        .current_dir(dir)
        .output()
        .expect("run ontoform");
    Run {
        code: output.status.code(),
        stdout: String::from_utf8(output.stdout).expect("UTF-8 stdout"),
        stderr: String::from_utf8(output.stderr).expect("UTF-8 stderr"),
    }
}

/// Copies `file` into `dir` under `name` and returns the name.
fn copy_in(dir: &Path, file: &Path, name: &str) -> String {
    std::fs::copy(file, dir.join(name)).expect("copy fixture");
    name.to_owned()
}

/// AC7: refused files print diagnostics on stderr, exit 1 or 2, and write nothing; warnings
/// stop the export only under --deny-warnings.
#[test]
fn refuses_invalid_ontology() {
    let cases: [(&str, i32, &str); 4] = [
        ("missing-key.toml", 1, "error[missing-key]"),
        (
            "bad-base-iri.toml",
            1,
            "error: base_iri `example.com/acme#` is not an absolute IRI",
        ),
        (
            "empty-key-column.toml",
            1,
            "error: concept `claim` has an empty key entry",
        ),
        ("empty-code.toml", 1, "error[invalid-values]"),
    ];
    for (name, code, expected) in cases {
        let temp = tempfile::tempdir().expect("temp dir");
        let file = copy_in(temp.path(), &fixture(name), name);
        let run = export(temp.path(), &[&file]);
        assert_eq!(run.code, Some(code), "{name}: {}", run.stderr);
        assert!(run.stderr.contains(expected), "{name}: {}", run.stderr);
        assert_eq!(run.stdout, "", "{name}");
        assert!(!temp.path().join("export").exists(), "{name} wrote output");
    }

    // A missing file and a file that is not TOML exit 2.
    let temp = tempfile::tempdir().expect("temp dir");
    std::fs::write(
        temp.path().join("ontology.ttl"),
        "@prefix owl: <http://www.w3.org/2002/07/owl#> .\n<urn:x> a owl:Class .\n",
    )
    .expect("write");
    for args in [&["missing.toml"][..], &[][..], &["ontology.ttl"][..]] {
        let run = export(temp.path(), args);
        assert_eq!(run.code, Some(2), "{args:?}: {}", run.stderr);
        assert_eq!(run.stdout, "", "{args:?}");
        assert!(
            !temp.path().join("export").exists(),
            "{args:?} wrote output"
        );
    }

    // A warning alone does not stop the export, unless --deny-warnings.
    let temp = tempfile::tempdir().expect("temp dir");
    let file = copy_in(
        temp.path(),
        &fixture("abstract-only.toml"),
        "abstract-only.toml",
    );
    let run = export(
        temp.path(),
        &[&file, "--deny-warnings", "--out-dir", "denied"],
    );
    assert_eq!(run.code, Some(1), "{}", run.stderr);
    assert!(
        run.stderr.contains("warning[abstract-concept]"),
        "{}",
        run.stderr
    );
    assert_eq!(run.stdout, "");
    assert!(!temp.path().join("denied").exists());
    let run = export(temp.path(), &[&file]);
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    assert!(
        run.stderr.contains("warning[abstract-concept]"),
        "{}",
        run.stderr
    );
    assert_eq!(run.stdout, "");
    for written in ["ontology.ttl", "mapping.r2rml.ttl"] {
        assert!(
            temp.path().join("export").join(written).is_file(),
            "{written}"
        );
    }
}

const RDF_TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
const OWL: &str = "http://www.w3.org/2002/07/owl#";
const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
const RDFS: &str = "http://www.w3.org/2000/01/rdf-schema#";
const SKOS: &str = "http://www.w3.org/2004/02/skos/core#";
const XSD: &str = "http://www.w3.org/2001/XMLSchema#";
const RR: &str = "http://www.w3.org/ns/r2rml#";
const OFM: &str = "https://dkdve.github.io/ontoform/ns#";

/// The ten `ofm:` terms (05.10, 05.14, and `ofm:concept`).
const OFM_TERMS: [&str; 10] = [
    "Metric",
    "Rule",
    "aggregation",
    "measure",
    "filter",
    "grain",
    "statement",
    "predicate",
    "values",
    "concept",
];

/// The ACME example (item 01).
fn acme_path() -> PathBuf {
    root().join("examples/acme/ontology.toml")
}

/// Reads and parses an ontology file.
fn ontology(path: &Path) -> Ontology {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    match parse(&text) {
        Ok(Parsed::Supported(ontology)) => ontology,
        other => panic!("{}: {other:?}", path.display()),
    }
}

/// Renders an ontology file through the library.
fn documents(path: &Path) -> Documents {
    render(&ontology(path)).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// A node or literal, as the tests compare them.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Node {
    Iri(String),
    Blank(String),
    Literal(String),
}

/// A parsed Turtle document: its triples and prefixes.
struct Graph {
    triples: Vec<(Node, String, Node)>,
    prefixes: BTreeMap<String, String>,
}

/// Parses `document` with oxttl, an independent Turtle parser (AC3). Literals must be plain
/// strings (plan, Answer 2).
fn graph(document: &str) -> Graph {
    let mut parser = oxttl::TurtleParser::new().for_slice(document.as_bytes());
    let mut triples = Vec::new();
    for triple in parser.by_ref() {
        let triple = triple.unwrap_or_else(|e| panic!("{e}\n{document}"));
        let subject = match triple.subject {
            NamedOrBlankNode::NamedNode(n) => Node::Iri(n.into_string()),
            NamedOrBlankNode::BlankNode(b) => Node::Blank(b.into_string()),
        };
        let object = match triple.object {
            Term::NamedNode(n) => Node::Iri(n.into_string()),
            Term::BlankNode(b) => Node::Blank(b.into_string()),
            Term::Literal(l) => {
                assert!(l.language().is_none(), "{l}");
                assert_eq!(l.datatype().as_str(), format!("{XSD}string"), "{l}");
                Node::Literal(l.value().to_owned())
            }
            #[allow(unreachable_patterns)]
            other => panic!("unexpected term {other}"),
        };
        triples.push((subject, triple.predicate.into_string(), object));
    }
    let prefixes = parser
        .prefixes()
        .map(|(name, iri)| (name.to_owned(), iri.to_owned()))
        .collect();
    Graph { triples, prefixes }
}

impl Graph {
    /// The subjects with `rdf:type` `class`, one per type triple.
    fn typed(&self, class: &str) -> Vec<&Node> {
        self.triples
            .iter()
            .filter(|(_, p, o)| p == RDF_TYPE && *o == Node::Iri(class.to_owned()))
            .map(|(s, _, _)| s)
            .collect()
    }

    /// The objects of `subject` and `predicate`.
    fn objects(&self, subject: &Node, predicate: &str) -> Vec<&Node> {
        self.triples
            .iter()
            .filter(|(s, p, _)| s == subject && p == predicate)
            .map(|(_, _, o)| o)
            .collect()
    }

    /// The one object of `subject` and `predicate`.
    fn one(&self, subject: &Node, predicate: &str) -> &Node {
        let objects = self.objects(subject, predicate);
        assert_eq!(objects.len(), 1, "{subject:?} {predicate}: {objects:?}");
        objects[0]
    }

    /// The one subject typed `class` whose `rdfs:label` is `label`.
    fn labelled(&self, class: &str, label: &str) -> &Node {
        let found: Vec<&Node> = self
            .typed(class)
            .into_iter()
            .filter(|s| {
                self.objects(s, &format!("{RDFS}label")) == [&Node::Literal(label.to_owned())]
            })
            .collect();
        assert_eq!(found.len(), 1, "{class} labelled {label}: {found:?}");
        found[0]
    }

    /// The one datatype property labelled `attribute` whose domain is the class labelled
    /// `concept`: attribute names are unique only within their concept.
    fn attribute(&self, concept: &str, attribute: &str) -> &Node {
        let class = self.labelled(&format!("{OWL}Class"), concept);
        let found: Vec<&Node> = self
            .typed(&format!("{OWL}DatatypeProperty"))
            .into_iter()
            .filter(|s| {
                self.objects(s, &format!("{RDFS}label")) == [&literal(attribute)]
                    && self.objects(s, &format!("{RDFS}domain")) == [class]
            })
            .collect();
        assert_eq!(
            found.len(),
            1,
            "attribute {attribute} of {concept}: {found:?}"
        );
        found[0]
    }

    /// Every IRI in the graph, in any position.
    fn iris(&self) -> BTreeSet<&str> {
        let mut iris = BTreeSet::new();
        for (s, p, o) in &self.triples {
            iris.insert(p.as_str());
            for node in [s, o] {
                if let Node::Iri(iri) = node {
                    iris.insert(iri.as_str());
                }
            }
        }
        iris
    }
}

/// A literal node.
fn literal(text: &str) -> Node {
    Node::Literal(text.to_owned())
}

/// An IRI node.
fn iri(text: &str) -> Node {
    Node::Iri(text.to_owned())
}

/// The base IRI the files of these tests set or default to.
fn base(ontology: &Ontology) -> String {
    match &ontology.base_iri {
        Some(base) => base.clone(),
        None => format!(
            "urn:ontoform:{}#",
            ontology
                .name
                .as_ref()
                .map_or("", |n| n.value.as_str())
                .replace(' ', "%20")
        ),
    }
}

/// AC1: the ACME example exports to the committed files, into `export/` by default or into
/// `--out-dir`, with nothing on stdout.
#[test]
fn acme_export_matches() {
    let expected_ontology = std::fs::read(fixture("acme").join(ONTOLOGY_FILE)).expect("golden");
    let expected_mapping = std::fs::read(fixture("acme").join(MAPPING_FILE)).expect("golden");
    let temp = tempfile::tempdir().expect("temp dir");
    copy_in(temp.path(), &acme_path(), "ontology.toml");
    for (args, dir) in [(&[][..], "export"), (&["--out-dir", "out"][..], "out")] {
        let run = export(temp.path(), args);
        assert_eq!(run.code, Some(0), "{args:?}: {}", run.stderr);
        assert_eq!(run.stdout, "", "{args:?}");
        assert!(
            run.stderr
                .contains("warning[abstract-concept]: concept `party`"),
            "{}",
            run.stderr
        );
        let out = temp.path().join(dir);
        assert!(
            std::fs::read(out.join(ONTOLOGY_FILE)).expect("ontology.ttl") == expected_ontology,
            "{dir}/{ONTOLOGY_FILE} differs from tests/fixtures/export/acme/"
        );
        assert!(
            std::fs::read(out.join(MAPPING_FILE)).expect("mapping") == expected_mapping,
            "{dir}/{MAPPING_FILE} differs from tests/fixtures/export/acme/"
        );
    }
}

/// AC2: the same input, or the same entries in another order, gives the same bytes, with LF
/// line endings and one final newline.
#[test]
fn output_is_stable() {
    let first = documents(&acme_path());
    for _ in 0..100 {
        assert_eq!(documents(&acme_path()), first);
    }
    let temp = tempfile::tempdir().expect("temp dir");
    let file = copy_in(temp.path(), &acme_path(), "acme.toml");
    for dir in ["a", "b", "c"] {
        let run = export(temp.path(), &[&file, "--out-dir", dir]);
        assert_eq!(run.code, Some(0), "{}", run.stderr);
        let out = temp.path().join(dir);
        assert_eq!(
            std::fs::read_to_string(out.join(ONTOLOGY_FILE)).expect("read"),
            first.ontology
        );
        assert_eq!(
            std::fs::read_to_string(out.join(MAPPING_FILE)).expect("read"),
            first.mapping
        );
    }
    assert_eq!(documents(&fixture("acme-reordered.toml")), first);
    let values = documents(&fixture("values.toml"));
    assert_eq!(documents(&fixture("values-reordered.toml")), values);
    for documents in [&first, &values] {
        for text in [&documents.ontology, &documents.mapping] {
            assert!(!text.contains('\r'));
            assert!(text.ends_with('\n') && !text.ends_with("\n\n"));
        }
    }
}

/// AC3: both documents parse; one term per entry of each kind and nothing more; the `ofm:`
/// properties of metrics, rules and attributes with values; only the ten `ofm:` terms.
#[test]
fn parses_and_counts_match() {
    for path in [acme_path(), fixture("values.toml")] {
        let model = ontology(&path);
        let docs = documents(&path);
        let owl = graph(&docs.ontology);
        let mapping = graph(&docs.mapping);
        assert!(!mapping.triples.is_empty());
        assert_eq!(owl.prefixes.get("ofm").map(String::as_str), Some(OFM));

        let attributes: Vec<_> = model
            .concepts
            .iter()
            .flat_map(|c| c.attributes.iter().map(move |a| (c, a)))
            .collect();
        let counts = [
            ("owl:Class", format!("{OWL}Class"), model.concepts.len()),
            (
                "owl:ObjectProperty",
                format!("{OWL}ObjectProperty"),
                model.relationships.len(),
            ),
            (
                "owl:DatatypeProperty",
                format!("{OWL}DatatypeProperty"),
                attributes.len(),
            ),
            ("ofm:Metric", format!("{OFM}Metric"), model.metrics.len()),
            ("ofm:Rule", format!("{OFM}Rule"), model.rules.len()),
        ];
        for (name, class, expected) in &counts {
            let typed = owl.typed(class);
            assert_eq!(typed.len(), *expected, "{}: {name}", path.display());
            let distinct: BTreeSet<_> = typed.iter().collect();
            assert_eq!(
                distinct.len(),
                *expected,
                "{}: {name} typed twice",
                path.display()
            );
            assert!(mapping.typed(class).is_empty());
        }
        for concept in &model.concepts {
            owl.labelled(&format!("{OWL}Class"), &concept.name.value);
        }
        for relationship in &model.relationships {
            owl.labelled(&format!("{OWL}ObjectProperty"), &relationship.name.value);
        }
        for (concept, attribute) in &attributes {
            let property = owl.attribute(&concept.name.value, &attribute.name.value);
            let values = owl.objects(property, &format!("{OFM}values"));
            let expected = usize::from(attribute.values.is_some());
            assert_eq!(values.len(), expected, "{}", attribute.name.value);
        }
        for metric in &model.metrics {
            let subject = owl.labelled(&format!("{OFM}Metric"), &metric.name.value);
            let class = owl.labelled(&format!("{OWL}Class"), &metric.concept.value);
            assert_eq!(owl.one(subject, &format!("{OFM}concept")), class);
            assert_eq!(
                owl.one(subject, &format!("{OFM}aggregation")),
                &literal(&metric.aggregation.value)
            );
            assert_eq!(
                owl.one(subject, &format!("{OFM}measure")),
                &literal(&metric.measure.value)
            );
            let filters = owl.objects(subject, &format!("{OFM}filter"));
            match &metric.filter {
                Some(filter) => assert_eq!(filters, [&literal(&filter.value)]),
                None => assert!(filters.is_empty()),
            }
            let grain: BTreeSet<&str> = metric
                .grain
                .iter()
                .flatten()
                .map(|g| g.value.as_str())
                .collect();
            let objects = owl.objects(subject, &format!("{OFM}grain"));
            assert_eq!(objects.len(), grain.len(), "{}", metric.name.value);
            for g in grain {
                let attribute = owl
                    .typed(&format!("{OWL}DatatypeProperty"))
                    .into_iter()
                    .find(|a| {
                        owl.objects(a, &format!("{RDFS}label")) == [&literal(g)]
                            && owl.objects(a, &format!("{RDFS}domain")) == [class]
                    })
                    .unwrap_or_else(|| panic!("no attribute {g}"));
                assert!(objects.contains(&attribute), "grain {g}");
            }
        }
        for rule in &model.rules {
            let subject = owl.labelled(&format!("{OFM}Rule"), &rule.name.value);
            assert_eq!(
                owl.one(subject, &format!("{OFM}statement")),
                &literal(&rule.statement)
            );
            let predicates = owl.objects(subject, &format!("{OFM}predicate"));
            match &rule.predicate {
                Some(predicate) => assert_eq!(predicates, [&literal(&predicate.value)]),
                None => assert!(predicates.is_empty()),
            }
        }
        let allowed: BTreeSet<String> = OFM_TERMS.iter().map(|t| format!("{OFM}{t}")).collect();
        for graph in [&owl, &mapping] {
            for iri in graph.iris() {
                if iri.starts_with(OFM) {
                    assert!(allowed.contains(iri), "{iri} is not an ofm: term");
                }
            }
        }
    }
}

/// AC9: values as SKOS concept schemes; an empty code is refused.
#[test]
fn values_as_skos() {
    let path = fixture("values.toml");
    let model = ontology(&path);
    let owl = graph(&documents(&path).ontology);
    let b = "https://example.com/values#";
    let schemes = owl.typed(&format!("{SKOS}ConceptScheme"));
    let expected_schemes = [
        format!("{b}attribute/claim/kind/values"),
        format!("{b}attribute/claim/status/values"),
    ];
    let found: BTreeSet<&Node> = schemes.iter().copied().collect();
    assert_eq!(
        found,
        expected_schemes
            .iter()
            .map(|s| iri(s))
            .collect::<BTreeSet<_>>()
            .iter()
            .collect()
    );
    assert_eq!(schemes.len(), 2);

    let concepts = owl.typed(&format!("{SKOS}Concept"));
    let mut expected_values = 0;
    for concept in &model.concepts {
        for attribute in &concept.attributes {
            let property = owl.attribute(&concept.name.value, &attribute.name.value);
            let Some(values) = &attribute.values else {
                assert!(owl.objects(property, &format!("{OFM}values")).is_empty());
                let scheme = iri(&format!(
                    "{b}attribute/claim/{}/values",
                    attribute.name.value
                ));
                assert!(!owl
                    .triples
                    .iter()
                    .any(|(s, _, o)| *s == scheme || *o == scheme));
                continue;
            };
            let Values::Map(values) = &values.value else {
                panic!("malformed values in the fixture");
            };
            let scheme = iri(&format!(
                "{b}attribute/claim/{}/values",
                attribute.name.value
            ));
            assert_eq!(owl.one(property, &format!("{OFM}values")), &scheme);
            for (code, meaning) in values {
                expected_values += 1;
                let encoded = if code == "A B/é" {
                    "A%20B%2Fé".to_owned()
                } else {
                    code.clone()
                };
                let subject = iri(&format!(
                    "{b}attribute/claim/{}/values/{encoded}",
                    attribute.name.value
                ));
                assert!(concepts.contains(&&subject), "{subject:?}");
                assert_eq!(
                    owl.one(&subject, &format!("{SKOS}notation")),
                    &literal(code)
                );
                assert_eq!(
                    owl.one(&subject, &format!("{SKOS}prefLabel")),
                    &literal(meaning)
                );
                assert_eq!(owl.one(&subject, &format!("{SKOS}inScheme")), &scheme);
            }
        }
    }
    assert_eq!(expected_values, 5);
    assert_eq!(concepts.len(), expected_values);

    let temp = tempfile::tempdir().expect("temp dir");
    let file = copy_in(temp.path(), &fixture("empty-code.toml"), "empty-code.toml");
    let run = export(temp.path(), &[&file]);
    assert_eq!(run.code, Some(1), "{}", run.stderr);
    assert!(
        run.stderr.contains("error[invalid-values]"),
        "{}",
        run.stderr
    );
    assert_eq!(run.stdout, "");
    assert!(!temp.path().join("export").exists());
}

/// The triples maps of a mapping document, by table name: (subject template, class,
/// predicate → column).
fn triples_maps(mapping: &Graph) -> BTreeMap<String, (Node, Node, BTreeMap<Node, Node>)> {
    let mut maps = BTreeMap::new();
    for map in mapping.typed(&format!("{RR}TriplesMap")) {
        let table = mapping.one(map, &format!("{RR}logicalTable"));
        let Node::Literal(table) = mapping.one(table, &format!("{RR}tableName")) else {
            panic!("table name is not a literal");
        };
        let subject_map = mapping.one(map, &format!("{RR}subjectMap"));
        let template = mapping.one(subject_map, &format!("{RR}template")).clone();
        let class = mapping.one(subject_map, &format!("{RR}class")).clone();
        let mut columns = BTreeMap::new();
        for pom in mapping.objects(map, &format!("{RR}predicateObjectMap")) {
            let predicate = mapping.one(pom, &format!("{RR}predicate")).clone();
            let object_map = mapping.one(pom, &format!("{RR}objectMap"));
            let column = mapping.one(object_map, &format!("{RR}column")).clone();
            assert!(columns.insert(predicate, column).is_none());
        }
        assert!(
            maps.insert(table.clone(), (template, class, columns))
                .is_none(),
            "{table} twice"
        );
    }
    maps
}

/// AC4: one triples map per concept with a table, with its subject template and one
/// predicate-object map per attribute; none for an abstract concept.
#[test]
fn r2rml_matches_mappings() {
    // ACME: every name is ASCII-safe, so the expected IRIs are written plainly.
    let model = ontology(&acme_path());
    let maps = triples_maps(&graph(&documents(&acme_path()).mapping));
    let b = base(&model);
    let tabled: Vec<_> = model
        .concepts
        .iter()
        .filter(|c| c.table.is_some())
        .collect();
    assert_eq!(maps.len(), tabled.len());
    for concept in tabled {
        let table = &concept.table.as_ref().expect("table").value;
        let (template, class, columns) = &maps[table];
        let name = &concept.name.value;
        let key = &concept.key.as_ref().expect("key").value;
        assert_eq!(
            template,
            &literal(&format!("{b}concept/{name}/{{{}}}", key.join("}/{")))
        );
        assert_eq!(class, &iri(&format!("{b}concept/{name}")));
        let expected: BTreeMap<Node, Node> = concept
            .attributes
            .iter()
            .map(|a| {
                (
                    iri(&format!("{b}attribute/{name}/{}", a.name.value)),
                    literal(&a.column.value),
                )
            })
            .collect();
        assert_eq!(columns, &expected);
    }

    // A name with a space and a non-ASCII letter, a two-column key, an abstract concept.
    let maps = triples_maps(&graph(&documents(&fixture("encoding.toml")).mapping));
    let b = "https://example.com/enc#";
    assert_eq!(maps.len(), 1);
    let (template, class, columns) = &maps["Claim_Line"];
    assert_eq!(
        template,
        &literal(&format!("{b}concept/Claim%20Line%20é/{{K1}}/{{K2}}"))
    );
    assert_eq!(class, &iri(&format!("{b}concept/Claim%20Line%20é")));
    let expected: BTreeMap<Node, Node> = [
        (
            iri(&format!("{b}attribute/Claim%20Line%20é/amount")),
            literal("Amount"),
        ),
        (
            iri(&format!("{b}attribute/Claim%20Line%20é/line%20status")),
            literal("Line_Status"),
        ),
    ]
    .into_iter()
    .collect();
    assert_eq!(columns, &expected);
}

/// AC5: every minted IRI starts with the base IRI, or with `urn:ontoform:<name>#` when the
/// file sets none.
#[test]
fn base_iri_and_default() {
    let vocabularies = [OWL, RDF, RDFS, SKOS, RR, OFM, XSD];
    for (file, expected) in [
        ("values.toml", "https://example.com/values#"),
        ("values-no-base.toml", "urn:ontoform:values%20test#"),
    ] {
        let path = fixture(file);
        assert_eq!(base(&ontology(&path)), expected);
        let docs = documents(&path);
        let mut minted = 0;
        for graph in [graph(&docs.ontology), graph(&docs.mapping)] {
            for iri in graph.iris() {
                if !vocabularies.iter().any(|v| iri.starts_with(v)) {
                    assert!(iri.starts_with(expected), "{file}: {iri}");
                    minted += 1;
                }
            }
            for (_, p, o) in &graph.triples {
                if p == &format!("{RR}template") {
                    let Node::Literal(template) = o else {
                        panic!("template")
                    };
                    assert!(template.starts_with(expected), "{file}: {template}");
                }
            }
        }
        assert!(minted > 10, "{file}: {minted} minted IRIs");
    }
}

/// AC6: one `rdfs:label` per minted term, one `skos:definition` per description and none
/// without, no `rdfs:comment`, no label on schemes and value concepts.
#[test]
fn labels_and_descriptions() {
    for path in [acme_path(), fixture("values.toml")] {
        let model = ontology(&path);
        let docs = documents(&path);
        let owl = graph(&docs.ontology);
        let mapping = graph(&docs.mapping);
        let mut entries: Vec<(String, Option<&str>, &str, Option<&str>)> = vec![(
            format!("{OWL}Ontology"),
            None,
            model.name.as_ref().map_or("", |n| n.value.as_str()),
            model.description.as_deref(),
        )];
        for concept in &model.concepts {
            entries.push((
                format!("{OWL}Class"),
                None,
                &concept.name.value,
                concept.description.as_deref(),
            ));
            for attribute in &concept.attributes {
                entries.push((
                    format!("{OWL}DatatypeProperty"),
                    Some(concept.name.value.as_str()),
                    &attribute.name.value,
                    attribute.description.as_deref(),
                ));
            }
        }
        for r in &model.relationships {
            entries.push((
                format!("{OWL}ObjectProperty"),
                None,
                &r.name.value,
                r.description.as_deref(),
            ));
        }
        for m in &model.metrics {
            entries.push((
                format!("{OFM}Metric"),
                None,
                &m.name.value,
                m.description.as_deref(),
            ));
        }
        for r in &model.rules {
            entries.push((
                format!("{OFM}Rule"),
                None,
                &r.name.value,
                r.description.as_deref(),
            ));
        }
        let mut with_description = 0;
        for (class, concept, name, description) in &entries {
            let subject = match concept {
                Some(concept) => owl.attribute(concept, name),
                None => owl.labelled(class, name),
            };
            assert_eq!(owl.objects(subject, &format!("{RDFS}label")).len(), 1);
            let definitions = owl.objects(subject, &format!("{SKOS}definition"));
            match description {
                Some(description) => {
                    with_description += 1;
                    assert_eq!(definitions, [&literal(description)], "{name}");
                }
                None => assert!(definitions.is_empty(), "{name}"),
            }
        }
        assert!(with_description > 0);
        // Every typed subject of these six kinds is one of the entries.
        let classes: BTreeSet<&String> = entries.iter().map(|(c, _, _, _)| c).collect();
        let typed: usize = classes.iter().map(|c| owl.typed(c).len()).sum();
        assert_eq!(typed, entries.len(), "{}", path.display());
        for graph in [&owl, &mapping] {
            assert!(!graph
                .triples
                .iter()
                .any(|(_, p, _)| p == &format!("{RDFS}comment")));
        }
        for class in ["ConceptScheme", "Concept"] {
            for subject in owl.typed(&format!("{SKOS}{class}")) {
                assert!(owl.objects(subject, &format!("{RDFS}label")).is_empty());
            }
        }
        // Labels only on the entries above.
        let labelled = owl
            .triples
            .iter()
            .filter(|(_, p, _)| p == &format!("{RDFS}label"))
            .count();
        assert_eq!(labelled, entries.len());
    }
}
