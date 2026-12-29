---
title: Su Windows una rinomina di sole maiuscole è un file solo con due nomi
date: 2026-12-26
categories: [software]
tags: [git, windows, macos, perdita-di-dati]
status: active
links: { related: [decisions/0015-annulla-con-copie-esatte, lessons/2026-12-26-le-correzioni-vanno-riviste, lessons/2026-12-29-due-branch-che-il-disco-confonde] }
---

# Su Windows una rinomina di sole maiuscole è un file solo con due nomi

## Symptom

`README.md` diventa `readme.md`. Annullando, il file appena rimesso sparisce; oppure Talea si rifiuta perché "è stato
salvato nel frattempo", e un'unione in pausa non si può abbandonare.

## Root cause

1. Per `git` sono due file: uno eliminato e uno aggiunto.
2. Il sistema, con uno qualsiasi dei due nomi, trova lo stesso file.
3. Copiarli, confrontarne la data o toglierne uno agisce quindi anche sull'altro.

## How to recognize it in the future

Un elenco di file da toccare che contiene due nomi uguali senza le maiuscole.

## Fix

- Nelle copie esatte conta il nome che il file ha davvero sul disco: con l'altro, il file manca (`find_all` in
  `talea-git/src/saved_files.rs`).
- Prima si tolgono i file, poi si scrivono. Un file che ora manca non è "cambiato": non c'è nulla da perdere.
- Per sapere se due nomi sono lo stesso si usa `folded` di `talea-git/src/work_file.rs`.
