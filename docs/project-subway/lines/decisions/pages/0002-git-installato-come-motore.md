---
title: 0002-git-installato-come-motore
date: 2026-12-25
deciders: [Andrea]
tags: [git, prestazioni, windows]
status: accepted
links: { related: [roadmap/2026-12-25-fase-0-fondamenta, roadmap/2026-12-25-fase-2-modifiche-locali, decisions/0008-lettura-sicura-dei-repository-non-fidati, decisions/0009-storia-letta-una-volta-e-tenuta-in-memoria, decisions/0014-modifiche-come-dal-terminale-dopo-la-fiducia, decisions/0018-la-rete-ha-un-turno-suo], enables: [features/2026-12-25-stato-del-repository-su-desktop-e-browser] }
---

# 0002 — Il `git` installato come motore

## Context

Serve un motore che copra commit, merge, rebase, hook, firme, LFS e credenziali, rispettando la
configurazione che l'utente ha già.

## Decision

Talea chiama il `git` installato, versione minima 2.37. Nessuna libreria Git incorporata.

Misure sul PC di sviluppo (Windows 11, Git 2.37.2):

| Operazione | Tempo mediano |
|---|---|
| Avvio tramite wrapper `cmd\git.exe` | 47 ms |
| Avvio diretto di `mingw64\bin\git.exe` | 30 ms |
| Log completo di 13.600 commit | 362 ms |
| Lettura di un oggetto con `cat-file --batch` persistente | 0,07 ms |

Su Windows si avvia direttamente l'eseguibile reale **completando il PATH** con `mingw64\bin` e
`usr\bin`. Senza, `git` risponde `cannot spawn sh` e smettono di funzionare hook e helper.

## Alternatives considered

- **`gix` (gitoxide) 0.91**: velocissimo in lettura, ma senza push, rebase, stash, hook e firme.
- **`git2` (libgit2)**: non esegue gli hook e gestisce credenziali e LFS in modo diverso da `git`.
- **Misto `gix` in lettura e `git` in scrittura**: due comportamenti da tenere allineati per un
  guadagno che le misure non giustificano. Si può riaprire se il log di un repository enorme
  diventasse lento.

## Consequences

- Il comportamento è identico a quello del terminale dell'utente.
- `git` deve essere installato: Talea lo cerca, ne controlla la versione e avvisa se è esposta a
  vulnerabilità note sul clone (CVE-2024-32002).
- Ogni chiamata passa da un solo punto (`talea-git::runner`), con argomenti come lista, limiti di
  tempo e di output.
