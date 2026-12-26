---
title: Eliminando una cartella di lavoro git segue le giunzioni di Windows
date: 2026-12-26
categories: [software]
tags: [git, windows, perdita-di-dati]
status: active
links: { related: [decisions/0015-annulla-con-copie-esatte] }
---

# Eliminando una cartella di lavoro git segue le giunzioni di Windows

## Symptom

Dopo `git worktree remove` mancano file in una cartella che non c'entra: un pacchetto collegato, la copia
condivisa di `node_modules`. Nessun avviso.

## Root cause

Una giunzione (`mklink /J`, usata da pnpm, da `npm link` e da altri strumenti) su Windows è un punto di
rimando a un'altra cartella. Git 2.37.2 la scambia per una cartella normale, ci entra ed elimina ciò che trova
**dall'altra parte**. Se la giunzione si trova in una cartella ignorata non serve neppure `--force`.

Git 2.56.1 non ci entra più, ma si ferma lì: lascia sul disco una parte della cartella e risponde lo stesso 0.

## How to recognize it in the future

`dir /AL /S` elenca le giunzioni. Se una cartella da eliminare ne contiene, `git` 2.37 non va usato per farlo.

## Fix

Talea elimina la cartella da sé (`talea-git/src/linked_folders.rs`): controlla che non contenga modifiche, la
rinomina, la elimina senza seguire i collegamenti e solo dopo chiede a `git` di dimenticarla. La prova è
`files_behind_a_junction_survive`. Vale per ogni strumento che elimina cartelle: `std::fs::remove_dir_all` di
Rust non segue le giunzioni.
