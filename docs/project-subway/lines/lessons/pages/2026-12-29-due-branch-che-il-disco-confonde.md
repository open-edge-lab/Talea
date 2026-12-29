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

Lo stesso con i nomi che hanno un significato: un branch locale chiamato `origin/main` dal terminale prende il posto di
quello del remoto.

## How to recognize it in the future

Un nome che arriva da fuori e diventa un file, o una parte di un comando: branch, tag, cartelle. E la domanda "che cosa
è arrivato?" a cui si risponde rileggendo un nome, invece di chiederlo a chi lo ha scaricato.

## Fix

- Lo stesso fetch scrive il branch seguito anche in un riferimento con un nome a caso, che nessuno può prevedere e
  riscrivere. Il commit da unire è quello (`talea-git/src/fetch/followed.rs`), e se quello che si ricorda è diverso si
  corregge.
- Per provare una richiesta il nome del suo branch si usa solo se qui non ne indica un altro (`is_confusing` in
  `talea-app/src/requests/projects.rs`).
- Nelle prove il branch si aggiunge all'elenco `packed-refs` del server: come file, nemmeno lì ce ne starebbero due.
