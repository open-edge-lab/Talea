---
title: Con Git recente un'unione che non parte può cancellare dei file
date: 2026-12-27
categories: [software]
tags: [git, perdita-di-dati]
status: active
links: { related: [decisions/0015-annulla-con-copie-esatte, decisions/0016-operazioni-in-pausa-lette-dal-repository, decisions/0017-unioni-calcolate-prima, lessons/2026-12-26-uno-stash-non-contiene-tutto, lessons/2026-12-26-git-sovrascrive-i-file-ignorati, lessons/2026-12-28-abbandonando-git-riscrive-cio-che-si-salva] }
---

# Con Git recente un'unione che non parte può cancellare dei file

## Symptom

`git merge` si rifiuta ("Your local changes would be overwritten"), o si ferma per un file in uso, e il branch resta
dov'era. Ma del lavoro è sparito:

- i file nuovi in una cartella che ha preso il posto di un file registrato, o un altro repository nello stesso posto;
- le modifiche a un file nascosto con `git update-index --assume-unchanged`, o ciò che lo ha sostituito;
- ciò che si è salvato mentre `git` scriveva.

Provato con la 2.56.1. Con la 2.37.2 non succede.

## Root cause

Le versioni recenti salvano le modifiche con `git stash create` prima di provare, e se l'unione non riesce tornano
indietro con `read-tree --reset -u` e riprendono lo stash. Ciò che uno stash non contiene non torna.

`git merge --ff-only`, `rebase`, `cherry-pick`, `revert`, `switch` e `reset --keep` si rifiutano senza toccare nulla.

## How to recognize it in the future

Il codice di uscita di `git merge` è 2, e fra gli errori c'è `Merge with strategy ort failed.`. Un rifiuto innocuo
risponde 128, oppure 1.

## Fix

Il primo tentativo cercava prima gli ostacoli e teneva una copia di ciò che `git` avrebbe perso. Le sue dieci prove
passavano, ma una revisione indipendente ha trovato altri sette casi: due branch già uniti fra loro, un altro repository
al posto di un file, una cartella collegata, un file salvato durante la firma. Uno lo aveva introdotto la correzione
stessa. **Inseguire uno a uno i casi in cui un programma distrugge qualcosa non basta: bisogna non metterlo in
condizione di farlo.**

Ora l'unione si calcola a parte e si applica con una strategia che non lascia tornare indietro `git`
([decisione 0017](../../decisions/pages/0017-unioni-calcolate-prima.md)). Ogni caso trovato è una prova:
`operations/tests/refused_merges.rs`, `merge_losses.rs`, `merge_stops.rs`, `merges_interfered.rs` e `merges_unusual.rs`.

Calcolare prima ha aperto un'altra falla: **fra il calcolo e la scrittura passa del tempo, e intanto qualcuno può creare
un commit.** Un risultato calcolato vale solo per il commit di partenza, e va controllato di nuovo quando nessun altro può
più cambiarlo, cioè con lo stage già prenotato.

**Una strategia fermata da un segnale, su Windows, per `git` è riuscita**: guarda solo gli ultimi 8 bit del codice di
uscita, e lì ci sono zeri. Registra allora un'unione che scarta tutto ciò che arrivava. Un programma avviato da `git` deve
quindi ignorare la chiusura di chi lo ascolta (`trap '' PIPE`) e lasciare scritto da qualche parte di aver finito.

Un file nascosto a `git` non si può mettere da parte: se un'operazione dovrebbe cambiarlo, Talea lo nomina e si ferma.
