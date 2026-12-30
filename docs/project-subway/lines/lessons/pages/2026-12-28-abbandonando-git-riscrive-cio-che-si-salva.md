---
title: Abbandonando un rebase git riscrive ciò che si sta salvando
date: 2026-12-28
categories: [software]
tags: [git, perdita-di-dati, concorrenza]
status: active
links: { related: [decisions/0016-operazioni-in-pausa-lette-dal-repository, lessons/2026-12-27-un-file-salvato-mentre-lo-si-mette-da-parte, lessons/2026-12-27-un-unione-rifiutata-cancella-dei-file, lessons/2026-12-30-impedire-e-meglio-che-riconoscere] }
---

# Abbandonando un rebase git riscrive ciò che si sta salvando

## Symptom

Si abbandona un'operazione in pausa, o si salta un commit, e nello stesso istante l'editor salva un file. L'operazione
riesce, e quella riga non è più da nessuna parte. Lo stesso con un file nuovo messo in stage dal terminale in quel
momento: sparisce anche dal disco.

## Root cause

`git rebase --abort` e `git rebase --skip` fanno un `reset --hard`: riscrivono ogni file diverso dal commit di arrivo,
senza chiedersi da quanto lo sia. `git merge --abort` è più prudente con i file modificati, ma toglie dal disco tutto
ciò che è in stage e che il commit non contiene.

Controllare prima non basta: fra il controllo e il comando passano decine di millisecondi, il tempo di avviare un
processo.

## How to recognize it in the future

Un comando di `git` che "torna indietro" (`--abort`, `--skip`, `reset --hard`) avviato su una cartella in cui qualcuno
sta lavorando. Le prove lo trovano solo scrivendo un file proprio mentre parte il comando.

## Fix

- I file dell'operazione li toglie Talea (`talea-git/src/taking_back.rs`): li sposta, controlla che siano quelli che ha
  guardato, scrive le versioni di prima, e cambia lo stage per ultimo. Se uno è appena stato salvato si ferma, e tutto
  resta com'era.
- Al branch si torna con `git checkout`, che non sovrascrive, e la pausa si dimentica con `--quit`, che non tocca i
  file. `git switch` durante un rebase si rifiuta, `git checkout` no.
- Per saltare un commit: si toglie ciò che ha portato, e poi `git rebase --continue`. Con lo stage pulito `git` lo
  lascia fuori.

**Attenzione all'ultimo punto**: vale anche quando non lo si vuole. Se risolvendo i conflitti si tiene solo ciò che è
arrivato, `--continue` fa sparire il proprio commit senza dirlo. Ora Talea si ferma e lo chiede.

**Se Talea si chiude fra lo spostamento e la riscrittura** quei file sembrano eliminati, e chi li mette in stage li
toglie davvero dal branch. Accanto ai file spostati c'è un registro di dove stavano: alla riapertura tornano al loro
posto (`talea-git/src/moved_files/record.rs`).

Le prove sono in `operations/tests/abandoning_*.rs` e `operations/tests/pulling/interruptions.rs`.
