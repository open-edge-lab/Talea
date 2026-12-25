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
codice appena lo si apre. Le prove in `talea-git/tests/real_git.rs` riproducono quattro strade:
`core.fsmonitor`, i filtri `clean` e `process`, il download automatico degli oggetti di un clone
parziale, i submodule.

## Decision

In lettura Talea:

- disattiva `core.fsmonitor` e i filtri definiti nella configurazione del repository; quelli della
  configurazione personale dell'utente, come Git LFS, restano attivi;
- non permette alcun protocollo di rete, quindi nessun download automatico;
- confronta dei submodule solo il commit registrato, senza entrarci.

## Alternatives considered

- **Chiedere fiducia all'apertura e poi eseguire tutto**: comodo, ma la prima lettura avverrebbe
  comunque prima della risposta. La domanda si può aggiungere sopra questa protezione.
- **`git -c filter.<nome>.clean=`**: aggirabile con un nome che contiene `=`. Le impostazioni
  passano quindi da `GIT_CONFIG_KEY_<n>` e `GIT_CONFIG_VALUE_<n>`.

## Consequences

- Nei repository con filtri locali (git-crypt, LFS installato con `--local`) un file toccato ma
  identico può risultare modificato, finché non si potrà dichiarare fidato il repository.
- Nei cloni parziali una lettura che richiede oggetti mancanti fallisce invece di scaricarli.
- Ogni lettura dello stato costa un comando in più, circa 30 ms su Windows.
