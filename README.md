# ontoform

Ontology as code: generate a business ontology from your database schema and docs, review it in
pull requests, and measure whether it actually makes agents more accurate.

**Status: in development.** There is no code yet; the roadmap and its specs are in
[docs/specs/](docs/specs/README.md).

## Planned commands

| Command | What it will do |
|---|---|
| `ontoform extract` | Draft an ontology (concepts, relationships, metrics, rules) as a TOML file from a schema and docs, using [dag-agent](https://crates.io/crates/dag-agent). Every LLM call is cached, so a draft can be replayed. |
| `ontoform check` | Validate the ontology against the schema. Deterministic; never calls an LLM. |
| `ontoform diff` | Show what changed between two versions in business terms, for pull requests. |
| `ontoform export` | Write the ontology as RDF/OWL in Turtle. |
| `ontoform serve` | Serve the ontology to agents over MCP. |
| `ontoform eval` | Measure agent accuracy on the ACME Insurance benchmark with the schema only, the generated ontology and the benchmark's reference ontology. |

Benchmark numbers will be published with the model, date, run count and replay cache they came
from. The ACME Insurance benchmark is
[datadotworld/cwd-benchmark-data](https://github.com/datadotworld/cwd-benchmark-data) (Apache-2.0).
