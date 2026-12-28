---
title: 0003-ogni-funzione-e-una-operazione
date: 2026-12-25
deciders: [Andrea]
tags: [architettura, permessi, atomicita]
status: accepted
links: { related: [roadmap/2026-12-25-fase-0-fondamenta, roadmap/2026-12-25-fase-5-mcp, decisions/0009-storia-letta-una-volta-e-tenuta-in-memoria, decisions/0020-un-push-non-forza-mai-da-solo], enables: [features/2026-12-25-stato-del-repository-su-desktop-e-browser] }
---

# 0003 — Ogni funzione è un'operazione con un livello di rischio

## Context

Le stesse funzioni servono a desktop, browser, MCP e terminale. Conferme e permessi non possono
essere riscritti in ogni interfaccia, e il codice deve restare diviso in unità piccole.

## Decision

Ogni funzione è un'**operazione**: un file, un nome stabile (`repo.status`, `commit.create`), un
input, un output, un livello di rischio e i suoi test. Le interfacce conoscono solo il registro
delle operazioni.

| Rischio | Significato |
|---|---|
| `read` | Non cambia nulla |
| `local_write` | Modifica locale recuperabile |
| `remote` | Effetti fuori dal PC |
| `destructive` | Può far perdere lavoro |

Le varianti pericolose sono operazioni separate (`remote.push_force`), mai un flag.

## Alternatives considered

- **API REST tradizionale**: obbliga a duplicare rotte, tipi e permessi per IPC, HTTPS e MCP.
- **Rischio deciso da ogni interfaccia**: una dimenticanza in un adattatore basterebbe a saltare
  una conferma.

## Consequences

- Aggiungere una funzione significa aggiungere un file e una riga nel registro.
- I tipi TypeScript si generano dal codice Rust, quindi interfaccia e motore non divergono.
- Un errore di programmazione in un'operazione resta isolato e non ferma il servizio.
