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
  -V, --var <key=value>     Variable substitution
  -c, --cases <FILE>        Test cases (JSON or JSONL)
  -o, --output <FORMAT>     Output format: text, json, markdown
  --judge                   Use LLM to score outputs
  --judge-model <MODEL>     Model for judging [default: gpt-4o]
  -t, --temperature <T>     Temperature [default: 0.7]
  --max-tokens <N>          Max output tokens [default: 1024]
  --no-color                Disable colored output
```

### run

Run a single prompt:

```bash
pf run prompt.txt [OPTIONS]

Options:
  -m, --model <MODEL>       Model to use [default: gpt-4o-mini]
  -V, --var <key=value>     Variable substitution
  -o, --output <FORMAT>     Output format: text, json, markdown
  -t, --temperature <T>     Temperature [default: 0.7]
  --max-tokens <N>          Max output tokens [default: 1024]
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

Test cases can be JSON or JSONL format:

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

Set API keys for providers:

```bash
export OPENAI_API_KEY=sk-...
export ANTHROPIC_API_KEY=sk-ant-...
```

Ollama doesn't need an API key (runs locally).

## Supported Models

| Provider | Models | Notes |
|----------|--------|-------|
| OpenAI | gpt-4o, gpt-4o-mini, gpt-4-turbo, gpt-3.5-turbo, o1-preview, o1-mini | Requires OPENAI_API_KEY |
| Anthropic | claude-3-opus, claude-3-sonnet, claude-3-haiku, claude-3-5-sonnet | Requires ANTHROPIC_API_KEY |
| Ollama | Any model | Runs locally at localhost:11434 |

## Cost Tracking

Every comparison shows token usage and estimated costs. Use `pf cost` to estimate before running.

Pricing is embedded for common models. Unknown models show $0.00 (no pricing data, not free).

## LLM-as-Judge

Let a model evaluate which response is better:

```bash
pf compare a.txt b.txt --judge --judge-model gpt-4o
```

The judge scores on accuracy, completeness, clarity, and relevance.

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
