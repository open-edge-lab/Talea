# Project Subway — Schema

Human-readable taxonomy + inclusion criteria + interchange types for this
repo's project-subway knowledge base. Mirrors `project-subway.config.json`
(if present) but with prose. AI agents and humans should read this when
ingesting, querying, or linting.

Edit freely — defaults are domain-agnostic, rename / add / remove as the KB grows.

---

## Lines

Each line captures one entity type. A page lives at
`lines/<line>/pages/YYYY-MM-DD-<kebab-slug>.md` (Reports is the exception:
inline blocks in `registry.md`, optional page in `pages/`).

| Line | Status values | Required frontmatter fields |
|---|---|---|
| `lessons` | `active` / `superseded` / `archived` | `title`, `date`, `categories`, `tags`, `status`, `links` |
| `reports` | `aperta` / `in-corso` / `risolta` / `non-risolvibile` / `duplicata` | `title`, `opened_date`, `closed_date?`, `area`, `tag`, `status`, `links`, `segnalata_da?` |
| `features` | `experimental` / `stable` / `deprecated` / `removed` | `title`, `date`, `deprecated_date?`, `removed_date?`, `area`, `owner`, `tags`, `status`, `links` |
| `roadmap` | `proposed` / `planned` / `in-progress` / `done` / `dropped` | `title`, `proposed_date`, `target_date?`, `done_date?`, `priority`, `owner?`, `tags`, `status`, `links` |
| `decisions` | `proposed` / `accepted` / `superseded` / `deprecated` | `title`, `date`, `deciders`, `tags`, `status`, `links` |
| `glossary` | `active` / `deprecated` | `title`, `date`, `aliases`, `tags`, `status`, `links` |

All lines share: `title`, `tags[]`, `status`, `links: {}`.

---

## Areas

Top-level areas — used to bucket Reports, Features, Roadmap items. Keep
short (≤10). Tags do finer-grained grouping.

- `frontend`
- `backend`
- `infra`
- `data`
- `docs`
- `process`
- `other`

A page may belong to multiple areas (`area: [a, b]` or single string).

---

## Inclusion criteria

### Lessons

A problem-solving session qualifies as a "lesson" if **at least one** holds:

1. **Cross-domain** — resolution spanned ≥2 distinct domains/layers.
2. **Multi-factor** — ≥2 distinct components, factors, or causes were involved.
3. **Non-obvious diagnosis** — cause not visible from immediate symptoms.

Trivial single-step fixes do not qualify. Manual override available via
`/subway-lesson`.

### Reports

Wide net: any session that **handled a user-facing report** qualifies for a
registry entry. Page (`--page`) only for substantive cases (>3-line summary,
multi-step resolution, cross-references).

### Features

A new feature qualifies for documenting when it adds:
- a new module / package
- a new endpoint / public surface
- a new user-facing flow

Skip pure refactors, bugfixes, dependency bumps.

### Roadmap

Any planned work item the team commits to. No threshold.

### Decisions

Architectural decision qualifies if **≥2 alternatives were considered with
rationale**. Quick / obvious choices don't need an ADR.

### Glossary

Any term introduced and explained in conversation that is not common English
and not already in the glossary.

---

## Interchanges

Typed bidirectional links between stations on different lines (or the same
line, for `supersedes` and `related`).

| Type | Origin → Destination | Inverse | Notes |
|---|---|---|---|
| `triggered_lesson` | Report → Lesson | `reports_resolved` | Set when a report's resolution produced a lesson |
| `planned_in` | Report → Roadmap | `requested_by` | Set when a report is deferred to roadmap |
| `implemented_by` | Roadmap → Feature | `implements` | Set when a roadmap item ships as a feature |
| `decided_by` | Feature → Decision | `enables` | Set when an ADR shaped a feature |
| `supersedes` | Lesson/Decision → Lesson/Decision | `superseded_by` | Same-line; also bumps status |
| `related` | any ↔ any | `related` | Symmetric — soft "see also" |
| `mentions` | any → Glossary | `mentioned_in` | Light-weight, often auto-suggested |

Slug format in `links:` values is **always** `<line>/<filename-without-md>`.
Example: `links: { related: [lessons/2026-05-22-vpn-audio-mute, decisions/0003-use-postgres] }`.

`/subway-lint --fix` auto-mirrors interchanges across both endpoints.

---

## Log operations

`log.md` is a single global cross-line timeline. Each entry:

```
## [YYYY-MM-DD] <line>/<op> | <title>
```

Where `<op>` is one of:

| op | when |
|---|---|
| `ingest` | new page added |
| `update` | substantive edit |
| `supersede` | new page supersedes a prior one |
| `archive` | page kept for history but no longer current |
| `migrate` | page came from legacy format |
| `transition` | status change (e.g., roadmap `in-progress` → `done`) |
| `register` | new inline block in `reports/registry.md` (no page) |

---

## File path conventions

- One page per file: `lines/<line>/pages/YYYY-MM-DD-<kebab-slug>.md`
- Reports registry: `lines/reports/registry.md` (inline blocks; page optional)
- Glossary slugs: `lines/glossary/pages/<term-lowercase-kebab>.md` (no date prefix)
- Decisions slugs: `lines/decisions/pages/NNNN-<kebab-title>.md` (ADR numbering)
- Markdown links inside pages reference other stations by relative path or
  by interchange. The lint command keeps both in sync.
