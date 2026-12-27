---
title: 0017-unioni-calcolate-prima
date: 2026-12-27
deciders: [Andrea]
tags: [git, conflitti, perdita-di-dati]
status: accepted
links: { related: [decisions/0015-annulla-con-copie-esatte, decisions/0016-operazioni-in-pausa-lette-dal-repository, lessons/2026-12-27-un-unione-rifiutata-cancella-dei-file, lessons/2026-12-26-git-porta-i-file-nelle-cartelle-rinominate] }
---

# 0017 — Un'unione si calcola prima, e si applica in un passo solo

## Context

Dalla versione 2.38, quando non riesce, `git merge` torna indietro da sé: riscrive i file come nell'ultimo commit e
riprende le modifiche da uno stash. Ciò che uno stash non contiene sparisce. Basta che un altro programma tenga aperto
un file.

La prima correzione cercava prima gli ostacoli, e teneva una copia di ciò che `git` avrebbe perso. Una revisione
indipendente l'ha bocciata: restavano sette modi di perdere lavoro, e uno lo aggiungeva lei, rimettendo una copia più
vecchia di ciò che l'utente aveva appena salvato.

## Decision

- **Il risultato si calcola a parte**, con `git merge-tree --write-tree`: gli stessi file che scriverebbe `git merge`,
  conflitti e cartelle rinominate compresi, senza toccare né stage né cartella.
- **Gli ostacoli sono esatti.** Si confronta la cartella con ciò che cambierà davvero, non con ciò che potrebbe
  cambiare: un file uguale nei due branch non ferma più nulla.
- **A `git merge` lo si consegna con una strategia sua**, `talea`: uno script che scrive il risultato con
  `git read-tree -m -u`, lo stesso passo di `git switch`, che si rifiuta invece di sovrascrivere. Lo script non risponde
  mai con un codice maggiore di 1, l'unico che farebbe tornare indietro `git`.
- **Commit, messaggio, hook e firma restano di `git merge`.** Il commit che nasce è identico a quello del terminale.
- **Se si ferma a metà** i file che dovevano cambiare restano in conflitto nello stage: chi trovasse il repository così,
  perché anche Talea si è chiusa, non può concludere per sbaglio un'unione che scarterebbe il lavoro dell'altro branch.
- Con le versioni precedenti alla 2.38, che non tornano indietro, e se l'utente ha scelto delle opzioni per il branch
  (`branch.<nome>.mergeOptions`) unisce `git` come sempre. Gli ostacoli si ricavano allora dai commit in comune: tutti,
  perché se i due branch si sono già uniti fra loro ce n'è più di uno.

## Alternatives considered

- **Copiare prima ciò che `git` perderebbe**: è la correzione bocciata. Le copie invecchiano mentre l'utente lavora, e
  l'elenco di ciò che va copiato non finisce mai.
- **`git commit-tree`, poi avanzare**: più veloce, ma salta `pre-merge-commit`, `prepare-commit-msg` e `commit-msg`, che
  molti team usano.
- **`git merge-recursive` al posto dello script**: fino alla 2.49 unisce con un altro algoritmo, e il risultato non
  sarebbe quello del terminale.

## Consequences

- Ogni unione avvia una shell, come fanno già gli hook, e dura circa 0,2 secondi in più.
- Il movimento del branch (`git reflog`) dice "Merge made by the 'talea' strategy".
- Nei file in conflitto c'è il nome del branch, non più il commit.
- La stessa preparazione serve al pull: sapere prima che cosa cambia permette di mettere da parte solo i file
  d'intralcio.
