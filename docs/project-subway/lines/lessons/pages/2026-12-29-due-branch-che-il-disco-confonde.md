---
title: Due branch di un remoto possono essere lo stesso file
date: 2026-12-29
categories: [software, security]
tags: [git, sicurezza, pull, windows, macos]
status: active
links: { related: [decisions/0019-un-pull-toglie-solo-cio-che-intralcia, decisions/0023-una-richiesta-vale-per-cio-che-si-e-visto, lessons/2026-12-26-una-rinomina-di-sole-maiuscole-e-un-file-solo] }
---

# Due branch di un remoto possono essere lo stesso file

## Symptom

Su Windows un collega crea nel remoto il branch `Main`, accanto a `main`. Chi segue `main` fa un pull e riceve i commit
di `Main`. Nessun messaggio lo dice. Se `main` è protetto e gli altri branch no, chiunque può inviare può far arrivare
così dei commit che nessuno ha rivisto.

## Root cause

Per il server sono due branch. Qui `git` ricorda ognuno in un file con il suo nome, `refs/remotes/origin/main`, e dove
il disco non distingue le maiuscole i file sono uno solo: vale l'ultimo scritto. Succede su Windows e su macOS.

Dal fetch successivo `git` si rifiuta di aggiornare quel branch, perché legge i nomi da un elenco e il contenuto dal
file, e non li trova d'accordo: `cannot lock ref`. La 2.56 se ne accorge subito, lo dice, e risponde 1 anche se tutto il
resto è arrivato.

Lo stesso con i nomi che hanno un significato: un branch locale chiamato `origin/main` dal terminale prende il posto di
quello del remoto.

## How to recognize it in the future

Un nome che arriva da fuori e diventa un file, o una parte di un comando: branch, tag, cartelle. E la domanda "che cosa
è arrivato?" a cui si risponde rileggendo un nome, invece di chiederlo a chi lo ha scaricato.

La prima correzione riguardava solo il pull. Talea però scarica anche da sé, ogni cinque minuti, e da lì in poi
`origin/main` restava sul commit sbagliato: l'ha trovato la seconda revisione. Quando un nome può mentire, vanno cercati
tutti i posti in cui qualcuno lo scrive e tutti quelli in cui qualcuno lo legge.

## Fix

- Di due branch così **se ne scarica uno solo**: quello che l'utente segue, o il principale, o quello che c'era già.
  L'altro resta fuori con una regola negativa, `^refs/heads/Main`, che vale solo per quel comando. Il file conteso si
  libera, e il branch tenuto torna dov'era (`talea-git/src/fetch/namesakes.rs`).
- La prima volta in ogni sessione si chiede al remoto l'elenco dei nomi, prima di scaricare. Poi basta leggere quali
  nomi ha appena scritto `git`: chiedere ogni volta costerebbe un collegamento in più.
- Lo stesso fetch scrive il branch seguito anche in un riferimento con un nome a caso, che nessuno può prevedere e
  riscrivere. Il commit da unire è quello (`fetch/followed.rs`), anche se `git` ha risposto 1.
- Chi unisce, elimina o fa nascere un branch da `origin/main` lo cerca nell'elenco, con il nome che vede l'utente
  (`NamedReference::read_listed`). `rev-parse` darebbe ciò che trova nel file.
- Per provare una richiesta il nome del suo branch si usa solo se qui non vuol dire già altro
  (`talea-app/src/requests/confusing_names.rs`): `Main`, `origin/main`, `origin`, `heads/main`, un tag, l'inizio di un
  commit.
- Nelle prove il branch si aggiunge all'elenco `packed-refs` del server: come file, nemmeno lì ce ne starebbero due.
