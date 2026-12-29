---
title: Git non sa tenere un account in una cartella di un server
date: 2026-12-29
categories: [software, security]
tags: [git, sicurezza, credenziali, gitlab]
status: active
links: { related: [decisions/0022-un-codice-da-confermare-e-i-token-nel-portachiavi, lessons/2026-12-28-nascondendo-la-password-si-nasconde-il-server, lessons/2026-12-28-le-parole-di-un-server-non-sono-un-argomento] }
---

# Git non sa tenere un account in una cartella di un server

## Symptom

Nessuno. Un GitLab aziendale sta in `https://example.com/gitlab`, e lo stesso server ospita le pagine dei colleghi. Chi
clona o riceve da un indirizzo qualunque di quel server può consegnare il token del proprio account alla pagina di un
altro, senza che compaia nulla.

## Root cause

A `git` si può dire di usare un portachiavi solo per `https://example.com/gitlab`. Il confine lo decide però lui, sul
testo dell'indirizzo e con regole sue:

- `?` per `git` fa parte del percorso, e i `..` si risolvono. In `/~mallory/page.php?/../../gitlab/team/app.git` vede la
  cartella `/gitlab`; il server esegue `page.php`.
- Basta che la pagina di Mallory **rinvii** a quell'indirizzo: quello scritto nel repository può essere normalissimo, e
  controllarlo non serve.
- Git LFS chiede l'account per il server intero, senza la cartella, e dove mandarlo lo dice un file del progetto,
  `.lfsconfig`.

Talea controllava protocollo e nome del server, e si fidava di `git` per la cartella.

## How to recognize it in the future

Un confine di sicurezza che è l'inizio di un percorso, e a valutarlo è un programma diverso da quello che servirà la
richiesta. Vale anche per i cookie, per le regole di un proxy e per le cartelle ammesse di un servizio.

## Fix

- Dove il servizio divide il server con altri (`ServerAddress::shares_its_host`) l'account collegato **non passa da
  `git`**: risponde un portachiavi dell'utente, o l'utente, com'era prima di Talea. Serve ancora per le merge request,
  dove l'indirizzo lo compone Talea.
- Si poteva stringere il confine, con `credential.useHttpPath`, un controllo sui percorsi e un indirizzo fisso per LFS.
  Funzionava su sedici indirizzi provati uno per uno. Ma ogni pezzo reggeva solo insieme agli altri, e ne sarebbe
  bastato uno non previsto.
