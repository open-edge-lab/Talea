---
title: Su Windows git risponde "riuscito" anche se un file è rimasto quello vecchio
date: 2026-12-26
categories: [software]
tags: [git, windows]
status: active
links: { related: [decisions/0015-annulla-con-copie-esatte, lessons/2026-12-26-un-hook-fallisce-dopo-che-git-ha-finito, lessons/2026-12-29-annulla-toglieva-lo-stash-prima-di-tornare] }
---

# Su Windows git risponde "riuscito" anche se un file è rimasto quello vecchio

## Symptom

Dopo un cambio di branch riuscito, un file risulta modificato senza che nessuno lo abbia toccato. Un commit
di tutto annullerebbe per sbaglio il lavoro dell'altro branch.

## Root cause

Tre fattori insieme:

1. Molti editor tengono aperto un file permettendo di leggerlo e scriverlo, ma non di eliminarlo.
2. `git` sostituisce un file eliminandolo e ricreandolo: Windows glielo impedisce.
3. `git switch` scrive l'errore (`unable to unlink old`) ma esce con il codice 0. Se il file va solo
   eliminato scrive un semplice avviso, e il file resta come se fosse nuovo.

Con la 2.37.2 un merge può fermarsi a metà senza `MERGE_HEAD`, e allora neppure `git merge --abort` rimedia.

## How to recognize it in the future

`unable to unlink` nell'output, qualunque sia il codice di uscita.

## Fix

Talea cerca quel testo anche dopo un codice 0 e rimette branch, stage e file com'erano prima
(`talea-app/src/changes/attempt.rs`), poi dice quale file è in uso.
