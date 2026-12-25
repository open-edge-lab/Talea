# Talea — regole di progetto

Client Git con grafo ad albero e flusso di lavoro in stile GitKraken. Un solo motore in Rust, più
interfacce: finestra desktop (Tauri), browser tramite un servizio HTTPS locale, LLM esterni via MCP
e, dopo la v1, terminale.

Le scelte di fondo e i loro motivi stanno in `docs/project-subway/lines/decisions/`, le fasi in
`docs/project-subway/lines/roadmap/`. **Ogni fase si avvia solo dopo che l'utente ne ha approvato
il piano.**

## Regole obbligatorie

### 1. Lingua: codice in inglese, testi in italiano

- **Tutto ciò che è codice è in inglese**: file e cartelle, funzioni, variabili, tipi, nomi delle
  operazioni, chiavi JSON, nomi dei test, script, messaggi di log e di commit.
- **L'italiano solo per** commenti, documentazione, guide e decisioni.
- I testi dell'interfaccia stanno solo in `ui/src/i18n/`, sempre in italiano e in inglese. Il
  motore restituisce codici di errore, mai frasi da mostrare.
- La riga di comando `talea` parla inglese, come le sue opzioni.

### 2. Atomicità

- Ogni funzione del prodotto è un'**operazione**: un file in `crates/talea-app/src/operations/`,
  con nome, rischio, input, output e test. Le interfacce non contengono logica Git.
- Le varianti pericolose sono operazioni separate, mai un flag.
- Una funzione fa un solo lavoro. Un file oltre le 300 righe va diviso.
- Un'operazione che modifica riesce, torna allo stato precedente o resta in pausa per conflitti.
- Commit piccoli e autonomi: a ogni commit la build e i test passano.

### 3. Errori e log

- I dati esterni (`git`, HTTP, file) si convertono in tipi di dominio al confine; dopo ci si fida
  dei tipi.
- Errori tipizzati per crate con `thiserror`. Al confine diventano `AppError` con un `ErrorCode`
  stabile. `unwrap`, `expect`, `panic!` e `unsafe` sono bloccati dal lint fuori dai test.
- Zero warning: `npm run check` li tratta come errori. Un'eccezione al lint si motiva nella riga
  sopra.
- Log strutturati con `tracing`. Mai token, codici di accesso o URL con credenziali.

### 4. Sicurezza

- `git` si avvia solo da `talea-git::runner`: argomenti come lista, `--end-of-options` e `--`
  prima dei valori che arrivano dall'utente, mai una shell.
- Il servizio web ascolta solo su loopback e in HTTPS. Le difese stanno in `talea-server::guard`.
- Messaggi di commit, nomi e contenuti dei file sono dati non fidati: nella UI solo come testo.
- Dopo ogni modifica a server, credenziali o MCP si passa da `paranoid-security-auditor`; dopo ogni
  modifica agli stati di merge e rebase da `state-machine-auditor`.

## Glossario (italiano → nome nel codice)

| Dominio | Codice |
|---|---|
| operazione, livello di rischio | `Operation`, `Risk` |
| repository aperto | `OpenRepository`, `RepositoryId` |
| cartella di lavoro, cartella git | `workTree`, `gitDir` |
| testa: su un branch, staccata, senza commit | `Head`: `Branch`, `Detached`, `Unborn` |
| branch remoto seguito, avanti / indietro | `Upstream`, `ahead` / `behind` |
| file modificato: in stage, non in stage | `FileChange`: `staged`, `unstaged` |
| non tracciato, in conflitto | `untracked`, `conflicted` |
| cartelle ammesse dal servizio web | `allowedRoots` |
| codice di accesso monouso, token di sessione | `loginCode`, `sessionToken` |
| pull request / merge request | `changeRequest` |

## Struttura

```
crates/talea-core/    tipi di dominio, errori, costanti del prodotto; nessun I/O
crates/talea-git/     avvio di git e lettura del suo output
crates/talea-app/     operazioni, registro, coda per repository, log
crates/talea-server/  servizio HTTPS per il browser
crates/talea-cli/     comando `talea`
apps/desktop/         finestra Tauri
ui/                   interfaccia React, comune a desktop e browser
e2e/                  prove Playwright
docs/                 guide, misure e knowledge base
```

Le dipendenze vanno in una sola direzione: `core` ← `git` ← `app` ← `server`, `cli`, `desktop`.

## Comandi

- `npm install` — dipendenze della UI e strumenti
- `npm run check` — formato, lint e tipi (Rust e UI in parallelo)
- `npm test` — test Rust e UI in parallelo
- `npm run test:e2e` — prove Playwright sul servizio web
- `npm run test:desktop` — prove Playwright sulla finestra Tauri (Windows)
- `npm run generate` — rigenera `ui/src/generated/` dai tipi Rust
- `npm run dev` — servizio e UI con ricarica automatica
- `npm run desktop` — finestra desktop in sviluppo
- `npm run build` — eseguibile `talea` con la UI incorporata

## Project Subway knowledge base

This repo maintains a 360° project knowledge base at `docs/project-subway/`, managed by
the `project-subway` plugin. Six lines: Lessons, Reports, Features,
Roadmap, Decisions, Glossary, with typed bidirectional interchanges.

**Before investigating a problem** — the `consulting-knowledge` skill
reads `docs/project-subway/lines/lessons/index.md` and
`docs/project-subway/lines/reports/registry.md` and surfaces relevant prior art. Manual access via
`/subway-search`.

**After a non-trivial resolution / new feature / decision** — the
`recording-lesson`, `documenting-feature`, `recording-report`,
`capturing-decision`, `tracking-progress`, `defining-term` skills propose
ingest automatically. Manual via `/subway-lesson`, `/subway-feature`,
`/subway-report`, `/subway-decision`, `/subway-roadmap`.

Run `/subway-status` to regenerate `docs/project-subway/map.md`. Run `/subway-lint` for
health checks.
