---
title: 0008-lettura-sicura-dei-repository-non-fidati
date: 2026-12-25
deciders: [Andrea]
tags: [sicurezza, git]
status: accepted
links: { related: [roadmap/2026-12-25-fase-1-lettura, decisions/0002-git-installato-come-motore] }
---

# 0008 — Leggere un repository non avvia mai i suoi programmi

## Context

La configurazione di un repository può indicare programmi che `git` esegue anche in semplice
lettura. Un archivio scaricato con dentro una cartella `.git` preparata ad arte basta a eseguire
codice appena lo si apre. Le prove in `talea-git/tests/real_git.rs` riproducono le strade note:
`core.fsmonitor`, i filtri `clean` e `process`, le estensioni di Git LFS, il download automatico
degli oggetti di un clone parziale, i submodule.

## Decision

In lettura Talea:

- disattiva `core.fsmonitor` e tutti i filtri, compresi quelli installati dall'utente;
- non permette alcun protocollo di rete, quindi nessun download automatico;
- confronta dei submodule solo il commit registrato, senza entrarci;
- indica a `git` le cartelle verificate all'apertura (`GIT_DIR`, `GIT_COMMON_DIR`,
  `GIT_WORK_TREE`), così non può finire su altri dati se `.git` viene sostituito.

## Alternatives considered

- **Chiedere fiducia all'apertura e poi eseguire tutto**: comodo, ma la prima lettura avverrebbe
  comunque prima della risposta. La domanda si può aggiungere sopra questa protezione.
- **Lasciare attivi i filtri dell'utente**: Git LFS, che Git for Windows installa per tutti, avvia le
  estensioni (`lfs.extension.*`) indicate nella configurazione del repository.
- **`git -c filter.<nome>.clean=`**: aggirabile con un nome che contiene `=`. Le impostazioni
  passano quindi da `GIT_CONFIG_KEY_<n>` e `GIT_CONFIG_VALUE_<n>`.

## Consequences

- Nei repository che usano filtri (Git LFS, git-crypt) un file toccato ma identico può risultare
  modificato, finché non si potrà dichiarare fidato il repository (Fase 1).
- Nei cloni parziali una lettura che richiede oggetti mancanti fallisce invece di scaricarli.
- Ogni lettura dello stato costa un comando in più, circa 30 ms su Windows.
