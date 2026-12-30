---
title: Continuando dopo un conflitto git toglie le righe che cominciano con #
date: 2026-12-30
categories: [software]
tags: [git, perdita-di-dati]
status: active
links: { related: [decisions/0016-operazioni-in-pausa-lette-dal-repository, lessons/2026-12-26-una-serie-di-commit-salta-quello-bloccato] }
---

# Continuando dopo un conflitto git toglie le righe che cominciano con #

## Symptom

Un commit intitolato `#42 Correggi il login` va in conflitto durante un rebase. Risolto il conflitto e premuto Continua,
il titolo non c'è più: al suo posto c'è la prima riga del testo. Se il messaggio è solo quel titolo non si va avanti:
`Aborting commit due to empty commit message.` Non lo dice nessuno, e tutto il resto del rebase riesce.

## Root cause

Dopo un conflitto `git rebase --continue` e `git cherry-pick --continue` fanno rileggere il messaggio in un editor, e
poi tolgono le righe che cominciano con `#`, dove git scrive i suoi promemoria. Talea al posto dell'editor mette un
comando che non fa nulla (`GIT_EDITOR=:`), quindi non se ne accorge nessuno. Dal terminale succede lo stesso a chi salva
senza guardare.

Chiedere a git di non togliere nulla (`commit.cleanup=whitespace`) non basta: `cherry-pick` lo ignora, e con le versioni
recenti in un rebase resta nel messaggio l'elenco dei conflitti.

## How to recognize it in the future

Un testo dell'utente che passa da un programma con una sua sintassi, anche solo per rileggerlo. E un editor finto: tutto
ciò che il programma si aspetta da chi legge non lo fa nessuno.

Le prove usavano messaggi come `Main` e `Topic`. Un numero di segnalazione in testa al titolo, che in tanti progetti è
la regola, non c'era in nessuna.

## Fix

- Se il messaggio ha righe così, il commit lo registra Talea con le parole dell'utente, e poi git va avanti
  (`talea-git/src/own_message.rs`). In tutti gli altri casi fa git, come prima.
- Le prove sono in `operations/tests/messages_kept.rs`: rebase, copie e serie, con entrambe le versioni di git.
