## CodeGraph (Read This Before Exploring Files)

This repository uses a local **CodeGraph** SQLite index (`.codegraph/`). **Main agents and subagents MUST query `codegraph` BEFORE grepping or reading multiple source files:**

- `codegraph explore "<question or symbol names>"` — verbatim relevant source + call paths in one shot (best first call).
- `codegraph context "<task description>" --format markdown` — symbols, relationships, and code for a task.
- `codegraph query <search> --limit 10` — locate definitions (`--kind`, `--json`).
- `codegraph callers <symbol>` / `codegraph callees <symbol>` — trace call chains without opening intermediate files.
- `codegraph impact <symbol> --depth 3` — blast radius before editing.
- `codegraph node <symbol|file>` — inspect one symbol's source + callers, or a file with line numbers.
- `codegraph sync` — fast incremental update after edits.

Do **not** re-read files already returned by `codegraph`. Only open raw files for unindexed configs/docs or exact line ranges you are editing.
