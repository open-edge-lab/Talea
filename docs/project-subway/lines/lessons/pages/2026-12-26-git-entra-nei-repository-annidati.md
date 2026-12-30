---
title: Git avvia i programmi dei repository che si trovano dentro un altro
date: 2026-12-26
categories: [software]
tags: [git, sicurezza]
status: active
links: { related: [decisions/0014-modifiche-come-dal-terminale-dopo-la-fiducia, decisions/0008-lettura-sicura-dei-repository-non-fidati, lessons/2026-12-26-i-programmi-cambiano-durante-il-comando, roadmap/2026-12-30-submodule] }
---

# Git avvia i programmi dei repository che si trovano dentro un altro

## Symptom

Un cambio di branch, uno stash o un'unione in un repository senza hook né filtri esegue lo stesso un
programma. Fra le impostazioni di quel repository non c'è traccia del comando.

## Root cause

Per sapere se un repository annidato (registrato come submodule o no) contiene modifiche, `git` lancia
`git status` **dentro di esso**, con la configurazione di quello: `core.fsmonitor`, i filtri, gli hook.
Succede in posti inattesi:

- `git add` della sua cartella, `git switch`, `git stash push` e `apply`;
- un commit che risulterebbe vuoto, perché `git` ne spiega il motivo mostrando lo stato;
- dalla 2.38 **ogni** `git merge`, che per prudenza comincia con uno `stash create`.

`--no-recurse-submodules` e `submodule.recurse=false` non bastano: riguardano altro.

## How to recognize it in the future

Con `GIT_TRACE=1` compare `git status --porcelain=2` avviato con `cwd` in un'altra cartella.

## Fix

- `diff.ignoreSubmodules=dirty`, e lo stesso per ogni `submodule.<nome>.ignore`, che altrimenti prevale:
  contano i commit registrati e non si entra. `all` è sbagliato, perché un'unione ingloberebbe in silenzio un
  submodule in stage (`talea-git/src/nested.rs`).
- Un repository annidato si mette in stage con `update-index --add`, che non lo esamina.
- La prova è `programs_of_a_nested_repository_are_not_started`: va ripetuta con ogni versione nuova.
