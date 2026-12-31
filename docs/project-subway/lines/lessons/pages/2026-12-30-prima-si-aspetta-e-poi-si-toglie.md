---
title: Prima si aspetta, poi si tolgono i file
date: 2026-12-30
categories: [software]
tags: [git, hook, concorrenza, perdita-di-dati]
status: active
links: { related: [lessons/2026-12-29-una-copia-dello-stage-non-vede-un-file-appena-salvato, lessons/2026-12-27-un-file-salvato-mentre-lo-si-mette-da-parte, decisions/0015-annulla-con-copie-esatte, lessons/2026-12-31-fra-un-controllo-e-il-comando-ci-sta-un-rebase] }
---

# Prima si aspetta, poi si tolgono i file

## Symptom

Dal terminale parte `git commit --all`, con un hook che lavora per qualche secondo. Intanto in Talea si mettono da parte
le modifiche. Talea si ferma, com'è giusto, perché lo stage è occupato. Ma nel commit un file risulta eliminato, anche
se nella cartella c'è.

## Root cause

Talea spostava via i file e solo dopo scriveva lo stage. Trovandolo occupato aspettava qualche secondo, poi si arrendeva
e li rimetteva. In quei secondi i file non c'erano: l'hook che guardava la cartella non li trovava, e con `git add
--update` registrava che erano stati eliminati.

La correzione di prima aveva peggiorato le cose. Per non coprire il commit in corso, Talea aspettava che finisse prima
di rimettere a posto qualcosa: fino a mezzo minuto, con i file ancora via.

## How to recognize it in the future

Un'attesa in mezzo a due passi, quando il primo si vede già da fuori. La domanda da farsi è: se qualcuno guarda adesso,
che cosa vede?

Le prove non se ne accorgevano perché l'hook di prova aspettava e basta. Ora guarda di continuo se nella cartella manca
un file, e alla fine registra ciò che vede, come fa chi sistema i file prima di un commit.

## Fix

- Lo stage si aspetta prima di togliere il primo file (`talea-git/src/clearing.rs`, `talea-app/src/changes/discard.rs`).
- Se qualcuno lo occupa proprio dopo, prima si rimettono i file e poi si aspetta
  (`talea-app/src/changes/local_work/back.rs`).
- Le prove sono in `operations/tests/exact_moments/pending_commits.rs`.
