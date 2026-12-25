---
name: codegraph
description: >-
  Locate symbols, trace call paths, inspect blast radius, and gather minimal
  verbatim source using the local Tree-sitter + SQLite `codegraph` CLI before
  grepping or opening multiple files. Use for every non-trivial code question,
  refactor, or bug investigation in repositories indexed with `.codegraph/`.
license: MIT
---

# Using CodeGraph

Use the `codegraph` CLI **before** grepping, globbing, or opening multiple source files — especially in subagents that start cold.

If `.codegraph/` does not exist at the repository root and `codegraph` is installed, run `codegraph init` once first.

## Primary Commands

1. **Best first call for any question, bug, or refactor:**
   ```bash
   codegraph explore "<question or symbol names>"
   ```
   Returns verbatim relevant source code and call paths in one shot.

2. **Gather task-scoped context (symbols, relationships, code):**
   ```bash
   codegraph context "<task description>" --format markdown
   ```

3. **Find symbol definitions without grepping:**
   ```bash
   codegraph query <search> --limit 10
   ```
   Supports `--kind` (e.g., `function`, `class`, `method`) and `--json`.

4. **Read one symbol's source + callers, or a single file with line numbers:**
   ```bash
   codegraph node <symbol|file>
   ```

5. **Trace callers and callees without opening intermediate files:**
   ```bash
   codegraph callers <symbol>
   codegraph callees <symbol>
   ```

6. **Check blast radius before changing a symbol:**
   ```bash
   codegraph impact <symbol> --depth 3
   ```

7. **Find implementations / subclasses:**
   ```bash
   codegraph implementations <symbol>
   ```

8. **Incremental refresh after editing files:**
   ```bash
   codegraph sync
   ```

## Discipline

- **Treat returned source as already read** — do not re-read the same files or re-verify graph results with grep.
- **Only open raw files** for unindexed assets (configs, docs, YAML/JSON) or to read exact line ranges you need to edit.
- **Keep it current** — run `codegraph sync` after making multi-file edits if subsequent subagents will query the graph.
