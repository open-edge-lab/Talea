---
title: 0006-mcp-via-stdio-con-livelli-di-accesso
date: 2026-12-25
deciders: [Andrea]
tags: [mcp, sicurezza, llm]
status: accepted
links: { related: [roadmap/2026-12-25-fase-5-mcp, decisions/0022-un-codice-da-confermare-e-i-token-nel-portachiavi, roadmap/2026-12-30-revisione-guidata] }
---

# 0006 — Server MCP via stdio con livelli di accesso

## Context

L'utente vuole gestire i repository anche da LLM esterni. Messaggi di commit, diff e pull request
sono testo scritto da altri e possono contenere istruzioni ostili per il modello.

## Decision

- `talea mcp` parla MCP via stdio ed è avviato dal client LLM installato sul PC. Si usa l'SDK
  ufficiale `rmcp`, specifica 2026-07-28.
- L'utente sceglie i repository ammessi e il livello: `read` (default), `write`, `full`. Gli
  strumenti fuori livello non compaiono nell'elenco.
- Le operazioni `destructive` chiedono sempre conferma all'utente tramite il client. Se il client
  non può chiederla, vengono rifiutate.

## Alternatives considered

- **MCP su HTTPS nel servizio**: i client basati su Node rifiutano il certificato locale. Si può
  aggiungere in seguito.
- **Fidarsi delle conferme del client**: la specifica le raccomanda ma non le impone.

## Consequences

- I servizi LLM che si collegano da Internet non raggiungono Talea, coerentemente con 0004.
- È una protezione per i client che usano solo MCP: un agente con accesso alla shell può comunque
  lanciare `git` da sé. La guida deve dirlo.
