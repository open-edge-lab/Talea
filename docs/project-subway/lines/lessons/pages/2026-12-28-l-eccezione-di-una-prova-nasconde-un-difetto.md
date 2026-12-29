---
title: L'eccezione scritta in una prova nascondeva proprio il difetto peggiore
date: 2026-12-28
categories: [process]
tags: [prove, revisione, perdita-di-dati]
status: active
links: { related: [lessons/2026-12-28-una-regola-sola-per-migliaia-di-casi, decisions/0016-operazioni-in-pausa-lette-dal-repository, reports/2026-12-28-prove-del-pull] }
---

# L'eccezione scritta in una prova nascondeva proprio il difetto peggiore

## Symptom

Migliaia di casi generati passavano tutti. Una revisione indipendente, leggendo il codice, ha trovato una perdita di
lavoro senza nessun guasto e sul percorso più comune: scegliendo "le tue" in un conflitto, dallo stesso file spariva
anche una riga che un collega aveva cambiato altrove.

## Root cause

La regola era "ogni riga scritta si ritrova". Ma chi sceglie una versione rinuncia all'altra, quindi quando si sceglieva
la prova saltava il controllo. L'eccezione era giusta per le righe che si scontrano, ed era scritta per tutto il file:
copriva esattamente ciò che il codice sbagliava.

## How to recognize it in the future

Un `if` in una prova che toglie un controllo in un caso intero, invece di dire che cosa ci si aspetta in quel caso.

## Fix

- L'eccezione è diventata una regola più stretta: le righe che nessun altro ha toccato hanno un nome loro
  (`MINE-APART`, `THEIRS-APART`), e devono restare qualunque versione si scelga.
- Dopo una serie di prove senza problemi conviene rileggere che cosa **non** controllano. Una revisione da parte di chi
  non ha scritto né il codice né le prove è servita proprio a questo.
