# Project Subway

This folder is a **360° project knowledge base** for this repo, maintained by
the [`project-subway`](https://github.com/open-edge-lab/project-subway) plugin.

The KB is modeled as a **subway map**: each *line* is one entity type; each
page is a *station*. *Interchanges* are typed bidirectional links between
stations on different lines.

## Lines

| Line | What it captures | Status values |
|---|---|---|
| [`lessons/`](lines/lessons/index.md) | Hard-won problem-solving lessons (cross-domain, multi-factor, non-obvious) | `active` / `superseded` / `archived` |
| [`reports/`](lines/reports/registry.md) | User-facing reports / segnalazioni (registry + optional pages) | `aperta` / `in-corso` / `risolta` / `non-risolvibile` / `duplicata` |
| [`features/`](lines/features/index.md) | Implemented features (what they do, where they live) | `experimental` / `stable` / `deprecated` / `removed` |
| [`roadmap/`](lines/roadmap/index.md) | Planned / in-progress / done work items | `proposed` / `planned` / `in-progress` / `done` / `dropped` |
| [`decisions/`](lines/decisions/index.md) | ADR-style architectural decisions | `proposed` / `accepted` / `superseded` / `deprecated` |
| [`glossary/`](lines/glossary/index.md) | Domain terms, acronyms, project-specific vocabulary | `active` / `deprecated` |

## Shared files

| File | Purpose |
|---|---|
| `README.md` | This file — humans start here |
| `schema.md` | Tassonomia, inclusion criteria per linea, tipi di interchange |
| `log.md` | Append-only timeline cross-linea (one entry per ingest/update/transition) |
| `map.md` | Generated subway view — counts, current state, top interchanges. Re-run `/subway-status`. |

## Interchanges (typed cross-links)

Stations link to each other through typed, bidirectional interchanges in
frontmatter: `links: { <type>: [<slug>, ...] }`. Slug = path relative to
`lines/` (es. `lessons/2026-05-22-vpn-audio-mute`).

| Type | Direction | Inverse |
|---|---|---|
| `triggered_lesson` | Report → Lesson | `reports_resolved` |
| `planned_in` | Report → Roadmap | `requested_by` |
| `implemented_by` | Roadmap → Feature | `implements` |
| `decided_by` | Feature → Decision | `enables` |
| `supersedes` | Lesson/Decision → Lesson/Decision | `superseded_by` |
| `related` | any ↔ any | `related` (symmetric) |
| `mentions` | any → Glossary | `mentioned_in` |

`/subway-lint --fix` reconciles bidirectional consistency.

## When to read / update

- **Before investigating a problem** — `consulting-knowledge` skill checks
  `lessons/index.md` and `reports/registry.md` and surfaces relevant prior art.
- **After resolving a non-trivial problem** — `recording-lesson` proposes
  ingest if inclusion criteria apply.
- **After handling a user report** — `recording-report` adds to the registry
  (with optional page for complex cases).
- **When completing planned work** — `tracking-progress` flips roadmap items
  and proposes feature docs.
- **When deciding between alternatives** — `capturing-decision` files an ADR.
- **When introducing a new term** — `defining-term` writes a glossary entry
  automatically.

## Tooling

Native Claude Code plugin. Slash commands: `/subway-init`, `/subway-search`,
`/subway-status`, `/subway-lint`, `/subway-migrate-lessons`, plus per-line
creators (`/subway-lesson`, `/subway-report`, `/subway-feature`,
`/subway-roadmap`, `/subway-decision`).
