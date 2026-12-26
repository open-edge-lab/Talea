---
title: I programmi di un repository possono cambiare mentre git lavora
date: 2026-12-26
categories: [software]
tags: [git, sicurezza]
status: active
links: { related: [decisions/0014-modifiche-come-dal-terminale-dopo-la-fiducia, lessons/2026-12-26-git-entra-nei-repository-annidati] }
---

# I programmi di un repository possono cambiare mentre git lavora

## Symptom

L'utente ha approvato i programmi di un repository, e tutti i controlli prima e dopo un comando sono a
posto. Eppure durante quel comando parte un hook, o un filtro, che nessuno ha mai visto.

## Root cause

Un repository può tenere gli hook fra i suoi file (`core.hooksPath=.githooks`) e includere delle impostazioni
allo stesso modo (`include.path=../shared.config`). Quei file cambiano **durante** il comando:

- un rebase passa da ogni commit: conta l'hook di uno intermedio, anche se alla fine non c'è più;
- `git stash apply` scrive i file nuovi con un secondo processo, che rilegge le impostazioni appena arrivate.
  Lo stesso vale per i passi `reword` e `squash` di un rebase, e per un'operazione cominciata con
  `--autostash`;
- `git commit` applica un `.git/MERGE_AUTOSTASH`, anche se non c'è nessuna unione in corso: basta che chi ha
  preparato l'archivio ne abbia lasciato uno;
- dalla 2.54 gli hook possono stare nella configurazione (`hook.<nome>.command`), e per spegnerli non basta
  `core.hooksPath`;
- su Windows, se `.git` è un collegamento, `../shared.config` è un file diverso secondo che `git` trovi da sé
  la cartella o la riceva in `GIT_DIR`.

## How to recognize it in the future

Con `GIT_TRACE=1` si vedono i processi che un comando lancia da sé. Per ognuno la domanda è: che cosa rilegge,
e chi può averlo scritto un attimo prima?

## Fix

- Prima di ogni comando `ChangingGit` guarda se i file da cui dipendono i programmi sono cambiati, e spegne ciò
  che l'utente non ha approvato (`talea-git/src/runner/watch.rs`). Nessuna operazione deve ricordarselo.
- Prima di scrivere dei file, `beware_of` guarda quali: se fra loro c'è un hook, non ne parte nessuno; se c'è un
  file di impostazioni e altri processi lo rileggerebbero, l'operazione si rifiuta (`settings_would_change`).
- Un controllo che riceve un elenco da `git diff-tree --stdin` deve chiudere anche l'ultima riga con un a capo:
  se no `git` la ignora senza dirlo, e un commit resta fuori dal controllo.
