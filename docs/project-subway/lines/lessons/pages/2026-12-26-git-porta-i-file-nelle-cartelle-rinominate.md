---
title: Seguendo una cartella rinominata git copre un file ignorato
date: 2026-12-26
categories: [software]
tags: [git, perdita-di-dati]
status: active
links: { related: [decisions/0017-unioni-calcolate-prima, decisions/0016-operazioni-in-pausa-lette-dal-repository, lessons/2026-12-26-git-sovrascrive-i-file-ignorati] }
---

# Seguendo una cartella rinominata git copre un file ignorato

## Symptom

Dopo un merge, un rebase o un cherry-pick è cambiato un file ignorato che **nessuno dei due branch contiene**.
Confrontare i nomi dei commit non basta quindi a prevederlo.

## Root cause

Se un branch rinomina `old/` in `new/` e l'altro aggiunge `old/secret.env`, `git` deduce che il file nuovo vada
in `new/secret.env`, e lo scrive lì (`merge.directoryRenames`, attivo di norma). Se c'era già un file con quel
nome, ignorato, è perso.

## How to recognize it in the future

`CONFLICT (file location)` nell'output, o un file nuovo comparso in una cartella diversa da quella del commit.

## Fix

`talea-git/src/moved_folders.rs` guarda sul disco ogni posto in cui un file potrebbe arrivare: una cartella
qualsiasi fra quelle in gioco, seguita dalla parte finale del nome. Se ne trova uno occupato da un file che
`git` non conosce, l'operazione parte con `merge.directoryRenames=false`.
