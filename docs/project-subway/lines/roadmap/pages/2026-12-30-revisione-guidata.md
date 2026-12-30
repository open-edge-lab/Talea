---
title: Fase 7 — Revisione guidata delle pull request
proposed_date: 2026-12-30
target_date:
done_date:
priority: high
owner: Andrea
tags: [v1]
status: planned
links: { related: [decisions/0006-mcp-via-stdio-con-livelli-di-accesso, decisions/0023-una-richiesta-vale-per-cio-che-si-e-visto, roadmap/2026-12-25-fase-5-mcp, roadmap/2026-12-30-ricerca] }
---

# Fase 7 — Revisione guidata delle pull request

## What

Un LLM esterno, scelto dall'utente, legge una pull request e la divide in capitoli: che cosa cambia, perché, che cosa
controllare. L'utente li scorre uno alla volta, chiede ciò che non capisce, e alla fine Talea prepara la revisione.

## Why

Chiesto dall'utente il 30 dicembre 2026: le pull request grosse si leggono male un file dopo l'altro, e ognuno le
controlla in modo diverso.

## Acceptance criteria

- [ ] Prototipo e piano approvati prima di scrivere la UI
- [ ] Ogni riga cambiata sta in un capitolo: ciò che l'LLM dimentica si vede, non sparisce
- [ ] Un'osservazione indica sempre una riga che esiste, nei commit che si sono visti
- [ ] I criteri sono gli stessi per ogni pull request, più le regole scritte nel progetto
- [ ] Se arrivano altri commit Talea lo dice, e si rifà solo ciò che è cambiato
- [ ] Un testo ostile dentro la pull request non fa eseguire, approvare o inviare nulla

## Notes / open questions

- **Quale LLM**, deciso dall'utente il 30 dicembre 2026: Claude, OpenRouter, OpenAI e qualsiasi servizio con le stesse
  API, compresi i modelli sul PC. L'assistente dell'utente arriva con la fase MCP.
- **Quando**: dopo l'editor dei conflitti, i submodule e la ricerca, che le servirà. Deciso dall'utente il 31 dicembre.
- Il codice esce dal PC: si dice prima a chi va, quanto è e quanto costa, e si chiede per ogni progetto.
- Le regole del progetto si leggono dal branch di destinazione: quelle della pull request le scrive chi la propone.
- I commenti sulle singole righe oggi si scrivono sul sito: qui servono, quindi fanno parte di questo lavoro.
