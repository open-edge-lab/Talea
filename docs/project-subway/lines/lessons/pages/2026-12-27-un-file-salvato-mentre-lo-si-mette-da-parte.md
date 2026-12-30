---
title: Un file salvato mentre lo si mette da parte veniva sostituito
date: 2026-12-27
categories: [software]
tags: [git, perdita-di-dati, concorrenza]
status: active
links: { related: [decisions/0015-annulla-con-copie-esatte, decisions/0017-unioni-calcolate-prima, lessons/2026-12-26-un-operazione-fallita-non-e-sola, lessons/2026-12-28-abbandonando-git-riscrive-cio-che-si-salva, lessons/2026-12-29-una-copia-dello-stage-non-vede-un-file-appena-salvato, lessons/2026-12-30-prima-si-aspetta-e-poi-si-toglie] }
---

# Un file salvato mentre lo si mette da parte veniva sostituito

## Symptom

L'editor salva un file nel mezzo secondo in cui Talea mette da parte le modifiche. L'operazione risponde che i file sono
cambiati, ma nella cartella c'è la versione di prima, e quella appena salvata non è più da nessuna parte.

Lo stesso se in quel momento, dal terminale, si mette in stage un file e il commit viene rifiutato.

## Root cause

Due errori diversi, con la stessa radice: dedurre chi ha scritto un file da un indizio che vale anche per l'utente.

- **"Git conosce questo contenuto, quindi l'ha scritto lui."** Lo conosce anche se è stato l'utente: basta un `git add`, un
  commit rifiutato, o lo stash che Talea sta creando proprio con quel file.
- **"L'ho controllato un attimo fa."** Fra il controllo e il momento in cui `git restore` riscrive il file passano decine
  di millisecondi: il tempo di avviare un processo.

## How to recognize it in the future

Un ritorno indietro che rimette dei file "noti a git", o un controllo su un file seguito da un altro programma che lo
sostituisce.

## Fix

- **Prima si sposta, poi si controlla.** I file vanno via dal loro posto in un colpo solo, fra i dati di `git`: ciò che è
  stato salvato prima si trova lì dentro e si nota, ciò che viene salvato dopo è un file nuovo. Al loro posto `git` scrive
  con `checkout-index`, che senza `--force` non tocca ciò che esiste (`talea-git/src/moved_files.rs`, `clearing.rs`).
- **Chi ha scritto un file lo dicono il nome e il contenuto insieme**: il nome deve essere fra quelli che l'operazione
  porta, e il contenuto deve essere proprio quello che porta lei, o il risultato che `git` ricorda in `AUTO_MERGE`.
- **Se non si è toccato nulla, non si rimette nulla.**
- **Togliere un file richiede sempre di dire quando lo si è guardato.** `clear_files` accettava anche "non lo so", per i
  casi in cui il controllo era appena stato fatto. Erano cinque, e in tutti un file salvato in quel momento spariva: per
  esempio annullando un'unione che gli aveva cambiato nome. Ora quel parametro è obbligatorio.

Le prove sono in `operations/tests/beside_others.rs` e `meanwhile_refused.rs`.
