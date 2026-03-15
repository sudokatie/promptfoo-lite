# promptfoo-lite

Minimal prompt A/B testing CLI. Compare prompts side-by-side without config files, YAML nightmares, or enterprise bloat.

## Why?

Because promptfoo is great but sometimes you just want to run `compare prompt1.txt prompt2.txt` without writing a config file first.

## Install

```bash
cargo install promptfoo-lite
```

Or build from source:

```bash
git clone https://github.com/sudokatie/promptfoo-lite
cd promptfoo-lite
cargo build --release
```

## Quick Start

Compare two prompts:

```bash
pf compare prompt_a.txt prompt_b.txt --model gpt-4o-mini
```

Run a single prompt:

```bash
pf run prompt.txt --model claude-3-haiku
```

Estimate costs without running:

```bash
pf cost prompt.txt --model gpt-4o
```

List available models:

```bash
pf models
```

## Features

- **Zero config** - Just point at prompt files
- **Side-by-side comparison** - See both responses at once
- **Cost tracking** - Know what you're spending
- **Multiple providers** - OpenAI, Anthropic, Ollama (local)
- **Test cases** - Run against JSON/JSONL test data
- **Variable substitution** - `{{name}}` in prompts
- **LLM-as-judge** - Let a model score the outputs
- **Multiple output formats** - Text, JSON, Markdown

## Commands

### compare

Compare two prompts against the same model:

```bash
pf compare prompt_a.txt prompt_b.txt [OPTIONS]

Options:
  -m, --model <MODEL>       Model to use [default: gpt-4o-mini]
  -v, --var <key=value>     Variable substitution (repeatable)
  -c, --cases <FILE>        Test cases (JSON or JSONL), or "-" for stdin
  -n, --runs <N>            Runs per test case [default: 1]
  -o, --output <FORMAT>     Output format: text, json, md [default: text]
  -f, --file <PATH>         Write output to file
  -j, --judge <MODEL>       Use LLM to score outputs (specify judge model)
  --judge-rubric <FILE>     Custom rubric file for judging
  --temperature <T>         Temperature [default: 0.7]
  --max-tokens <N>          Max output tokens [default: 1024]
  -p, --parallel <N>        Parallel requests [default: 2]
  -t, --timeout <SECS>      Request timeout [default: 60]
  --no-stream               Disable streaming (streaming enabled by default)
  --no-color                Disable colored output
  -q, --quiet               Suppress progress output
```

### run

Run a single prompt:

```bash
pf run prompt.txt [OPTIONS]

Options:
  -m, --model <MODEL>       Model to use [default: gpt-4o-mini]
  -v, --var <key=value>     Variable substitution (repeatable)
  -c, --cases <FILE>        Test cases (JSON or JSONL), or "-" for stdin
  -o, --output <FORMAT>     Output format: text, json, md [default: text]
  -f, --file <PATH>         Write output to file
  --temperature <T>         Temperature [default: 0.7]
  --max-tokens <N>          Max output tokens [default: 1024]
  -t, --timeout <SECS>      Request timeout [default: 60]
  --no-stream               Disable streaming (streaming enabled by default)
```

### cost

Estimate cost without making API calls:

```bash
pf cost prompt.txt [OPTIONS]

Options:
  -m, --model <MODEL>       Model to use [default: gpt-4o-mini]
  -V, --var <key=value>     Variable substitution
  -c, --cases <FILE>        Test cases file
  -o, --output <FORMAT>     Output format
```

### models

List available models with pricing:

```bash
pf models [OPTIONS]

Options:
  -p, --provider <NAME>     Filter by provider
  -o, --output <FORMAT>     Output format
```

## Variable Substitution

Use `{{variable}}` in your prompts:

```text
Summarize this text for a {{audience}} audience:

{{text}}
```

Then pass values via CLI:

```bash
pf run prompt.txt --var audience=technical --var text="Your text here"
```

Or use a test cases file for multiple runs:

```json
[
  {"vars": {"audience": "technical", "text": "..."}, "description": "Tech audience"},
  {"vars": {"audience": "general", "text": "..."}, "description": "General audience"}
]
```

## Test Cases

Test cases can be JSON, JSONL, or CSV format:

**JSON array:**
```json
[
  {"vars": {"name": "Alice"}, "expected": "Hello Alice"},
  {"vars": {"name": "Bob"}, "description": "Test with Bob"}
]
```

**JSONL (one per line):**
```jsonl
{"vars": {"name": "Alice"}}
{"vars": {"name": "Bob"}}
```

**CSV (header row defines variable names):**
```csv
name,input,expected,description
Alice,Hello,Hi Alice,Greeting test
Bob,Goodbye,Bye Bob,Farewell test
```

Special columns `expected` and `description` are handled specially. All other columns become template variables.

**From stdin:**
```bash
cat inputs.jsonl | pf compare a.txt b.txt --cases -
echo '{"vars": {"name": "Test"}}' | pf run prompt.txt --cases -
```

### Matrix Output

When running many test cases, use matrix output to see results in a grid:

```bash
pf compare a.txt b.txt --cases tests.csv --output matrix
```

This displays a table with test cases as rows and prompts as columns, plus summary statistics showing wins and average scores.

## Output Formats

**Text** (default) - Colored terminal tables with side-by-side comparison

**JSON** - Structured output for programmatic use:
```json
{
  "total_runs": 5,
  "prompt_a": {"name": "prompt_a.txt", "total_cost_usd": 0.01, ...},
  "prompt_b": {"name": "prompt_b.txt", "total_cost_usd": 0.008, ...},
  "results": [...]
}
```

**Markdown** - For reports and documentation

## Environment Variables

### API Keys

```bash
export OPENAI_API_KEY=sk-...
export ANTHROPIC_API_KEY=sk-ant-...
export OPENROUTER_API_KEY=sk-or-...
```

Ollama doesn't need an API key (runs locally). Configure its URL with:
```bash
export OLLAMA_HOST=http://localhost:11434
```

### Defaults

Override default CLI values:
```bash
export PROMPTFOO_LITE_MODEL=gpt-4o        # Default model
export PROMPTFOO_LITE_PARALLEL=4          # Default parallelism
export PROMPTFOO_LITE_TIMEOUT=120         # Default timeout (seconds)
```

### Variable Fallback

Variables in prompts can be set via environment with the `PROMPTFOO_VAR_` prefix:
```bash
export PROMPTFOO_VAR_STYLE=formal
export PROMPTFOO_VAR_AUDIENCE=technical
# Now {{style}} and {{audience}} resolve automatically
```
CLI `--var` flags take priority over environment variables.

## Supported Models

| Provider | Models | Notes |
|----------|--------|-------|
| OpenAI | gpt-4o, gpt-4o-mini, gpt-4-turbo, gpt-3.5-turbo, o1-preview, o1-mini | Requires OPENAI_API_KEY |
| Anthropic | claude-3-opus, claude-3-sonnet, claude-3-haiku, claude-3-5-sonnet | Requires ANTHROPIC_API_KEY |
| OpenRouter | Any model via `openrouter/provider/model` | Requires OPENROUTER_API_KEY |
| Ollama | Any local model | Uses OLLAMA_HOST or localhost:11434 |

## Cost Tracking

Every comparison shows token usage and estimated costs. Use `pf cost` to estimate before running.

Pricing is embedded for common models. Unknown models show $0.00 (no pricing data, not free).

## LLM-as-Judge

Let a model evaluate which response is better:

```bash
pf compare a.txt b.txt --judge gpt-4o
```

The judge scores on relevance, quality, and completeness. Custom rubrics are supported via `--judge-rubric`.

## Philosophy

1. **Prompts are just text files** - No special format, no frontmatter
2. **Config files are optional** - CLI flags for everything
3. **Minimal dependencies** - Fast startup, small binary
4. **Predictable costs** - Always show what you're spending

## License

MIT

## Author

Katie

---

*promptfoo-lite: Because YAML is not a personality trait.*
