---
title: Fase 2 — Modifiche locali
proposed_date: 2026-12-25
target_date:
done_date: 2026-12-27
priority: high
owner: Andrea
tags: [v1]
status: done
links: { related: [decisions/0002-git-installato-come-motore, decisions/0014-modifiche-come-dal-terminale-dopo-la-fiducia, decisions/0015-annulla-con-copie-esatte, decisions/0016-operazioni-in-pausa-lette-dal-repository, features/2026-12-27-log-dei-comandi], implemented_by: [features/2026-12-26-modifiche-locali-e-storia] }
---

# Fase 2 — Modifiche locali

## What

Stage per file, blocco e riga, commit, branch, tag, stash, merge, rebase semplice, cherry-pick,
revert, reset, worktree, Annulla.

## Why

Rende Talea utilizzabile ogni giorno sui repository locali.

## Acceptance criteria

- [x] Prototipo delle modifiche approvato prima di scrivere la UI
- [x] Ogni operazione provata su repository veri, con Git 2.37.2 e 2.56.1
- [x] Ogni operazione riesce, torna allo stato precedente o resta in pausa per conflitti
- [x] Nei conflitti si sceglie una versione o si apre un editor esterno
- [x] Ogni modifica si può annullare, e i file tornano identici

## Notes / open questions

- Le modifiche d'intralcio le mette da parte Talea anche per merge e rebase, invece di `--autostash` come
  diceva il piano: così valgono pure per i file nuovi e per lo stage (decisione 0016).
- Operazioni nate strada facendo: `conflict.reopen`, `history.published`, `refs.relation`, `editor.list`,
  `editor.choose`, `waiting.read` e `waiting.forget`. `commands.read` serve al log dei comandi, chiesto dall'utente.
- La prima revisione di stati e sicurezza ha trovato strade per perdere file e per avviare programmi non
  mostrati: parcheggio, Annulla, pause e fiducia sono stati riscritti prima di chiudere la fase.
- La seconda revisione ha riprodotto altri quindici modi gravi di perdere lavoro o di restare a metà, quasi tutti con un
  hook lento, una pausa o uno stash di mezzo. Le successive, sulle correzioni, casi sempre più rari: ventinove,
  diciassette, quattro, cinque e, nell'ultima, quattro minori. Sono diventati prove permanenti: quelle di `talea-app`
  sono passate da 180 a oltre 370.
- Nel grafo un'unione in pausa non ha ancora la linea verso il branch che si sta unendo.
- Nei cloni parziali gli oggetti mancanti non si scaricano fino alla Fase 3.
