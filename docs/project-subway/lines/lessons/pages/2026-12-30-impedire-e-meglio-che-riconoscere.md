---
title: Un commit nato per sbaglio è meglio impedirlo che riconoscerlo
date: 2026-12-30
categories: [process]
tags: [git, perdita-di-dati, concorrenza, revisione]
status: active
links: { related: [decisions/0016-operazioni-in-pausa-lette-dal-repository, lessons/2026-12-26-le-correzioni-vanno-riviste, lessons/2026-12-28-abbandonando-git-riscrive-cio-che-si-salva] }
---

# Un commit nato per sbaglio è meglio impedirlo che riconoscerlo

## Symptom

L'utente salta un commit di un rebase, e proprio in quell'istante dal terminale mette in stage un file. `git rebase
--continue` trova qualcosa in stage e ne fa un commit, con il titolo e l'autore di quello saltato. Premendo Annulla il
file spariva. Lo ha trovato una serie di 4.500 casi, una volta sola.

## Root cause

La prima correzione riconosceva quel commit dopo che era nato: stesso autore, stessa data, stesso titolo. Una revisione
ha trovato i titoli che cambiano. La seconda correzione cercava il suo gemello fra i commit che mancavano: Annulla
spariva quando l'elenco non si capiva. La terza confrontava i file: se quello dell'utente era fra i file del commit
seguente, si perdeva di nuovo. Ogni regola chiudeva un caso e ne apriva un altro, perché tutte dovevano indovinare che
cosa aveva fatto `git`.

## How to recognize it in the future

Una regola che cerca le tracce di qualcosa che non doveva succedere, e che a ogni revisione ha bisogno di un'eccezione.
La domanda da farsi è: chi lo ha fatto può rifiutarsi di farlo?

Qui sì. A `git rebase --continue` serve il file con il messaggio, `rebase-merge/message`: se manca e nello stage non c'è
nulla va avanti, se c'è qualcosa si ferma e non tocca niente. Vale dalla 2.37 alla 2.56.

## Fix

- Quando non c'è nulla da registrare Talea sposta quel file, e lo rimette se `git` non è andato avanti
  (`talea-git/src/going_past.rs`). Le tre regole di prima non ci sono più.
- Cercando la stessa cosa altrove se n'è trovata una peggiore: `git cherry-pick --skip` toglie dalla cartella ciò che
  trova in stage. Ora di una copia si dimentica il commit, senza toccare i file.
- Le prove sono in `operations/tests/exact_moments/skips.rs`.

**Quando impedirlo non si può**, il dubbio va dalla parte di chi non perde nulla. Dal terminale si può concludere
un'unione un attimo prima di Talea: quel commit è proprio l'unione, e nessuno può rifiutarsi. Lì Talea offre Annulla
solo se `git` ha detto di averlo fatto lui, o se il messaggio è per intero quello che proponeva. Confrontare solo il
titolo non bastava: la spiegazione di un'unione si scrive sotto.
