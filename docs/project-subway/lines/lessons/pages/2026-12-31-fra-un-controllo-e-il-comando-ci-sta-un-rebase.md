---
title: Fra un controllo e il comando che segue ci sta un rebase intero
date: 2026-12-31
categories: [software]
tags: [git, concorrenza, perdita-di-dati, conflitti]
status: active
links: { related: [lessons/2026-12-30-prima-si-aspetta-e-poi-si-toglie, lessons/2026-12-26-un-operazione-fallita-non-e-sola, decisions/0026-i-conflitti-si-compongono-dalle-versioni-nello-stage] }
---

# Fra un controllo e il comando che segue ci sta un rebase intero

## Symptom

Un rebase è fermo su un conflitto già risolto. In Talea si cambia idea sulla versione, e nello stesso momento dal
terminale parte `git rebase --continue`, che si ferma sul commit dopo, nello stesso file. Il conflitto nuovo sparisce
dallo stage. Continuando, quel commit sembra già contenuto e va perso: dieci volte su venti.

Se dal terminale parte invece `git commit --all`, nel commit il file risulta eliminato: undici volte su ventiquattro.

## Root cause

- **Un rifiuto rimetteva tutto com'era prima**, anche se Talea non aveva ancora toccato nulla e il terminale era già
  andato avanti: nello stage tornava il conflitto vecchio.
- **Il file restava fuori dalla cartella** mentre si cambiava lo stage: tre decimi di secondo, di più se era occupato.
- **Nessun controllo fatto prima poteva bastare.** Fra l'ultimo controllo e il momento in cui `git update-index` si
  prenota lo stage passano decine di millisecondi, il tempo di avviare un programma.

## How to recognize it in the future

- Un controllo, e subito dopo l'avvio del programma che fa la cosa controllata.
- Un ritorno indietro che parte anche quando il lavoro non era cominciato.

## Fix

- `git update-index --index-info` prenota lo stage appena parte, e solo dopo legge che cosa fare. Talea lo avvia,
  controlla mentre aspetta, sostituisce il file e solo allora consegna le voci
  (`talea-git/src/runner/changing/guarded.rs`). Se qualcosa non torna il testo finisce lì, e `git` non cambia nulla.
- Vedere che `index.lock` esiste non basta: può essere di un altro programma, che finisce proprio allora. Perciò a `git`
  si mandano subito delle voci innocue, più di quante ne stiano in una pipe. Quando sono arrivate tutte sta leggendo,
  quindi ha già tentato di prenotare: se non c'è riuscito non cambierà nulla in ogni caso.
- Lo stage così è al sicuro, il file nella cartella no: se la prenotazione è di un `git commit --all`, un suo hook lo
  registra. Perciò un attimo prima di sostituirlo si guarda di nuovo che sia ancora la stessa, e vuota: quella di
  `update-index` lo resta fino alla fine.
- `git add` è più sincero: se lo stage è occupato muore subito. Riceve i file scelti, e poi un nome che non esiste, più
  lungo di una pipe (`x/./././…`). Solo quando lo sta leggendo si controlla, e con `../<primo file>` il nome diventa
  quello di un file vero. Se Talea rinuncia, o viene chiusa, il nome resta inventato e `git` non mette in stage nulla.
- Il file nuovo si prepara prima (`talea-git/src/new_file.rs`), così prende il posto dell'altro in un istante.
- Se la prenotazione risulta di un altro il file di prima torna subito, e solo dopo si aspetta. Aspettando con quello
  nuovo al suo posto, un `git commit --all` partito nel frattempo lo registrava.
- Quando lo stage è cambiato il registro dei file spostati lo dice: se Talea si chiude in quell'istante, il testo di prima
  non deve tornare su un conflitto già risolto. Va nel cestino, e lì lo si ritrova.
- Se qualcosa non riesce si torna indietro per la stessa strada, quindi solo se nessun altro è andato avanti
  (`talea-app/src/changes/conflict_return.rs`). Vale anche per Annulla. Se il testo di prima non può più tornare va nel
  cestino, e l'errore lo dice: può averlo scritto l'utente.

## What the tests found

In `operations/tests/overtaken_choices.rs` il terminale va avanti a ogni passo di Talea, uno alla volta. Il risultato
deve essere quello di uno dei due ordini possibili: prima uno e poi l'altro. Così non serve sapere che cosa può andare
storto, e sono venuti fuori tre errori nella correzione stessa:

- un rifiuto lasciava `git` in attesa per sempre, con lo stage prenotato: nessuno gli diceva che il testo era finito;
- con `git add --all` un elenco vuoto vuol dire tutto: chiudendo l'ingresso finiva in stage l'intera cartella;
- segnando un file come risolto i segni si cercavano prima di leggere lo stato, e nel mezzo poteva cominciare un altro
  conflitto: sarebbero finiti nel commit.

Fermarsi a ogni passo non basta, perché i passi li decide chi scrive la prova: mentre un comando parte non ce ne sono.
Le altre due sorprese, il file registrato da un hook e il conflitto messo in stage appena arrivato, le ha trovate il
motore vero contro `git` vero, centinaia di volte in momenti a caso.
