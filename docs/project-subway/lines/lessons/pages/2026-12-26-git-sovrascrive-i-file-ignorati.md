---
title: Git sovrascrive in silenzio i file ignorati
date: 2026-12-26
categories: [software]
tags: [git, perdita-di-dati]
status: active
links: { related: [decisions/0016-operazioni-in-pausa-lette-dal-repository, lessons/2026-12-26-git-porta-i-file-nelle-cartelle-rinominate, lessons/2026-12-27-un-unione-rifiutata-cancella-dei-file] }
---

# Git sovrascrive in silenzio i file ignorati

## Symptom

Dopo un merge, un rebase, un cherry-pick, un revert o un `git reset --keep` un file ignorato, come `.env`
con le password, ha un contenuto diverso. Nessun avviso, codice di uscita 0.

## Root cause

`git` protegge i file **nuovi**, ma considera sacrificabili quelli **ignorati**. Se un commit in arrivo
contiene un file con lo stesso nome, per esempio perché un tempo era registrato, lo scrive sopra.

- `git merge --no-overwrite-ignore` esiste, ma vale solo quando il branch avanza e basta. In un merge vero
  l'opzione è accettata e ignorata, con la 2.37.2 e con la 2.56.1.
- Un rebase può farlo anche se né il branch di partenza né quello di arrivo contengono il file: basta che
  un commit intermedio lo aggiunga e uno successivo lo tolga.
- `git switch --no-overwrite-ignore` invece funziona.

## How to recognize it in the future

Il file compare in `git log --diff-filter=A -- <file>` di uno dei branch coinvolti, e in `.gitignore` di
quello corrente.

## Fix

Prima di partire Talea confronta i file in arrivo con ciò che c'è sul disco
(`talea-git/src/overwriting.rs`) e si rifiuta. Per tornare indietro usa `git switch -C`, non
`git reset --keep`.
