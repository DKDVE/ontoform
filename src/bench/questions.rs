//! Reading the benchmark questions from `acme-benchmark.ttl` (spec 00, How, "Reading the
//! questions").
//!
//! The file is read as text with a reader for the shape it has: `@prefix` lines, then blocks
//! separated by blank lines, each a subject line followed by `predicate object ;` lines, the
//! last ending in ` .`. Literals are one-line `"..."` strings.

use std::collections::HashMap;
use std::fmt;
use std::path::Path;

use super::error::BenchError;

/// Path of the question file inside `bench/acme/`.
pub const QUESTIONS_PATH: &str = "investigation/acme-benchmark.ttl";

/// The complexity quadrant of a question: low/high question complexity × low/high schema
/// complexity, from the title prefix of its gold SQL queries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Quadrant {
    /// Low question, low schema complexity.
    Lqls,
    /// High question, low schema complexity.
    Hqls,
    /// Low question, high schema complexity.
    Lqhs,
    /// High question, high schema complexity.
    Hqhs,
}

impl Quadrant {
    /// The four quadrants in report order.
    pub const ALL: [Quadrant; 4] = [Self::Lqls, Self::Hqls, Self::Lqhs, Self::Hqhs];

    /// The prefix as the benchmark writes it, e.g. `LQLS`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Lqls => "LQLS",
            Self::Hqls => "HQLS",
            Self::Lqhs => "LQHS",
            Self::Hqhs => "HQHS",
        }
    }

    fn from_prefix(prefix: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|q| q.as_str() == prefix)
    }
}

impl fmt::Display for Quadrant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A gold SQL query of a question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoldQuery {
    /// The query's local name, e.g. `query-5ff84445-…`.
    pub id: String,
    /// Its `dct:title`, e.g. `HQLS: Claim`.
    pub title: String,
    /// Its `QandA:queryText`.
    pub sql: String,
}

/// A benchmark question with its gold SQL queries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    /// The local name of the question's subject, e.g. `IQ_cea56ea8627729b96f12fb4714aa7547`.
    pub id: String,
    /// The question text (`QandA:prompt`).
    pub prompt: String,
    /// The quadrant shared by its gold SQL queries.
    pub quadrant: Quadrant,
    /// Its gold SQL queries, in `QandA:expects` order. SPARQL queries are left out (00.8).
    pub gold: Vec<GoldQuery>,
    /// Whether the file writes its prompt as several literals that differ only in whitespace;
    /// the first is used (build choice confirmed 2026-12-22).
    pub duplicated_prompt: bool,
}

/// Predicates a kept block may have. Any other is an error.
const KNOWN_PREDICATES: [&str; 10] = [
    "rdf:type",
    "QandA:expects",
    "QandA:prompt",
    "QandA:queryText",
    "QandA:inLanguage",
    "dct:title",
    "dct:description",
    "dwt:agentId",
    "dwt:content",
    "dwt:projectId",
];

/// One `predicate object` line of a block.
struct Triple<'a> {
    line: usize,
    predicate: &'a str,
    object: &'a str,
}

/// Reads the questions of `acme_dir`'s question file, in file order.
///
/// # Errors
///
/// [`BenchError::Format`] with a line number for a line the reader does not understand inside
/// a question or SQL query block, a question without gold SQL or one whose gold queries carry
/// different quadrant prefixes; [`BenchError::Io`] if the file cannot be read.
pub fn load_questions(acme_dir: &Path) -> Result<Vec<Question>, BenchError> {
    let path = acme_dir.join(QUESTIONS_PATH);
    let text = std::fs::read_to_string(&path).map_err(|e| BenchError::io(&path, e))?;
    parse_questions(&text).map_err(|message| BenchError::format(&path, message))
}

/// Parses the question file's text. Errors are messages with a line number.
fn parse_questions(text: &str) -> Result<Vec<Question>, String> {
    // (subject line, subject, triples) of each block.
    let mut blocks: Vec<(usize, &str, Vec<&str>, usize)> = Vec::new();
    let mut current: Option<(usize, &str, Vec<&str>, usize)> = None;
    for (index, line) in text.lines().enumerate() {
        let number = index + 1;
        if line.trim().is_empty() {
            if let Some(block) = current.take() {
                blocks.push(block);
            }
        } else if line.starts_with("@prefix") && current.is_none() {
            continue;
        } else if let Some(block) = current.as_mut() {
            block.2.push(line);
        } else {
            current = Some((number, line.trim(), Vec::new(), number + 1));
        }
    }
    if let Some(block) = current.take() {
        blocks.push(block);
    }

    let mut inquiries = Vec::new();
    let mut sql_queries: HashMap<String, GoldQuery> = HashMap::new();
    for (subject_line, subject, lines, first_line) in blocks {
        let kind = lines.iter().find_map(|l| {
            let mut words = l.split_whitespace();
            (words.next() == Some("rdf:type")).then(|| words.next().unwrap_or_default())
        });
        let kept = matches!(kind, Some("QandA:Inquiry") | Some("dwt:SqlQuery"));
        if !kept {
            continue;
        }
        let triples = parse_triples(&lines, first_line)?;
        let id = local_name(subject)
            .ok_or_else(|| format!("line {subject_line}: unexpected subject `{subject}`"))?;
        let get = |predicate: &str| triples.iter().find(|t| t.predicate == predicate);
        if kind == Some("QandA:Inquiry") {
            let expects = get("QandA:expects")
                .ok_or_else(|| format!("line {subject_line}: question without QandA:expects"))?;
            let prompt = get("QandA:prompt")
                .ok_or_else(|| format!("line {subject_line}: question without QandA:prompt"))?;
            let (prompt, duplicated) =
                literal_list(prompt.object).map_err(|e| format!("line {}: {e}", prompt.line))?;
            let mut expected = Vec::new();
            for name in expects.object.split(',') {
                let name = name.trim();
                expected.push(
                    local_name(name).ok_or_else(|| {
                        format!("line {}: unexpected object `{name}`", expects.line)
                    })?,
                );
            }
            inquiries.push((subject_line, id, prompt, duplicated, expected));
        } else {
            let field = |predicate: &str| -> Result<String, String> {
                let triple = get(predicate)
                    .ok_or_else(|| format!("line {subject_line}: SQL query without {predicate}"))?;
                literal(triple.object).map_err(|e| format!("line {}: {e}", triple.line))
            };
            let query = GoldQuery {
                id: id.clone(),
                title: field("dct:title")?,
                sql: field("QandA:queryText")?,
            };
            sql_queries.insert(id, query);
        }
    }

    let mut questions = Vec::new();
    for (line, id, prompt, duplicated_prompt, expected) in inquiries {
        let gold: Vec<GoldQuery> = expected
            .iter()
            .filter_map(|name| sql_queries.get(name).cloned())
            .collect();
        let mut quadrant = None;
        for query in &gold {
            let prefix = query.title.split(':').next().unwrap_or_default().trim();
            let this = Quadrant::from_prefix(prefix).ok_or_else(|| {
                format!(
                    "line {line}: gold query `{}` of question `{id}` has no quadrant prefix",
                    query.id
                )
            })?;
            match quadrant {
                None => quadrant = Some(this),
                Some(q) if q == this => {}
                Some(q) => {
                    return Err(format!(
                        "line {line}: gold queries of question `{id}` carry different quadrant prefixes ({q} and {this})"
                    ))
                }
            }
        }
        let quadrant = quadrant
            .ok_or_else(|| format!("line {line}: question `{id}` has no gold SQL query"))?;
        questions.push(Question {
            id,
            prompt,
            quadrant,
            gold,
            duplicated_prompt,
        });
    }
    Ok(questions)
}

/// Splits a kept block's lines into triples; every line must be `predicate object ;` or end in
/// ` .`, with a known predicate.
fn parse_triples<'a>(lines: &[&'a str], first_line: usize) -> Result<Vec<Triple<'a>>, String> {
    let mut triples = Vec::new();
    for (offset, raw) in lines.iter().enumerate() {
        let line = first_line + offset;
        let trimmed = raw.trim();
        let body = trimmed
            .strip_suffix(" ;")
            .or_else(|| trimmed.strip_suffix(" ."))
            .ok_or_else(|| format!("line {line}: expected a line ending in ` ;` or ` .`"))?;
        let (predicate, object) = body
            .split_once(char::is_whitespace)
            .ok_or_else(|| format!("line {line}: expected `predicate object`"))?;
        if !KNOWN_PREDICATES.contains(&predicate) {
            return Err(format!("line {line}: unknown predicate `{predicate}`"));
        }
        triples.push(Triple {
            line,
            predicate,
            object: object.trim(),
        });
    }
    Ok(triples)
}

/// The local name of `dwt:<name>`.
fn local_name(name: &str) -> Option<String> {
    name.strip_prefix("dwt:").map(str::to_owned)
}

/// Reads one object that is a `"..."` literal, or a ` , `-separated list of literals whose
/// values are equal once runs of whitespace are collapsed (three prompts in the file are written
/// twice, differing in a trailing line break or a doubled space); the first value is returned. Escapes: `\n`, `\t`, `\"`, `\\`.
fn literal(object: &str) -> Result<String, String> {
    literal_list(object).map(|(value, _)| value)
}

/// Like [`literal`], and also says whether the object held more than one literal.
fn literal_list(object: &str) -> Result<(String, bool), String> {
    let mut values = Vec::new();
    let mut rest = object.trim();
    loop {
        let (value, after) = one_literal(rest)?;
        values.push(value);
        let after = after.trim_start();
        if after.is_empty() {
            break;
        }
        rest = after
            .strip_prefix(',')
            .ok_or_else(|| format!("unexpected text after a literal: `{after}`"))?
            .trim_start();
    }
    let first = values.remove(0);
    let words = |v: &str| v.split_whitespace().collect::<Vec<_>>().join(" ");
    if values.iter().any(|v| words(v) != words(&first)) {
        return Err("a list of different literals where one is expected".into());
    }
    Ok((first, !values.is_empty()))
}

/// Reads the literal at the start of `text`; returns its value and the text after it.
fn one_literal(text: &str) -> Result<(String, &str), String> {
    let inner = text
        .strip_prefix('"')
        .ok_or_else(|| format!("expected a string literal, found `{text}`"))?;
    let mut out = String::new();
    let mut chars = inner.char_indices();
    while let Some((index, c)) = chars.next() {
        match c {
            '\\' => match chars.next().map(|(_, c)| c) {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                other => return Err(format!("unsupported escape `\\{}`", other.unwrap_or(' '))),
            },
            '"' => return Ok((out, &inner[index + 1..])),
            c => out.push(c),
        }
    }
    Err("unterminated string literal".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = r#"@prefix QandA: <http://models.data.world/benchmarks/QandA#> .

dwt:IQ_1
        rdf:type       QandA:Inquiry ;
        QandA:expects  dwt:query-a , dwt:query-b ;
        QandA:prompt   "How \"many\"?\tA\\B" .

dwt:query-a
        rdf:type          dwt:SqlQuery ;
        QandA:queryText   "SELECT 1\nFROM claim" ;
        dct:title         "HQLS: Claim" .

dwt:query-b
        rdf:type          dwt:SparqlQuery ;
        QandA:queryText   "select ?x" ;
        dct:title         "HQLS: Claim" .

<https://example.org/other>
        rdf:type    QandA:Investigation ;
        QandA:pursues  dwt:IQ_1 ,
            dwt:IQ_2 .
"#;

    #[test]
    fn reads_question_and_escapes() {
        let questions = parse_questions(FILE).unwrap();
        assert_eq!(questions.len(), 1);
        let q = &questions[0];
        assert_eq!(q.id, "IQ_1");
        assert_eq!(q.prompt, "How \"many\"?\tA\\B");
        assert_eq!(q.quadrant, Quadrant::Hqls);
        assert_eq!(q.gold.len(), 1);
        assert_eq!(q.gold[0].sql, "SELECT 1\nFROM claim");
    }

    #[test]
    fn unknown_predicate_is_an_error_with_its_line() {
        let file = FILE.replace(
            "dct:title         \"HQLS: Claim\" .\n\ndwt:query-b",
            "dct:subject  \"x\" .\n\ndwt:query-b",
        );
        let error = parse_questions(&file).unwrap_err();
        assert!(error.contains("line 11"), "{error}");
        assert!(error.contains("dct:subject"), "{error}");
    }

    #[test]
    fn literal_lists_must_agree() {
        assert_eq!(literal(r#""a b" , "a b\n""#).unwrap(), "a b");
        assert_eq!(literal(r#""a b" , "a  b""#).unwrap(), "a b");
        assert!(literal(r#""a" , "b""#).is_err());
        assert!(literal(r#""a" "b""#).is_err());
        assert_eq!(literal_list(r#""a""#).unwrap(), ("a".to_owned(), false));
        assert_eq!(
            literal_list(r#""a" , "a ""#).unwrap(),
            ("a".to_owned(), true)
        );
    }

    #[test]
    fn unsupported_escape_is_an_error() {
        assert!(literal(r#""a\u0041""#).is_err());
    }
}
