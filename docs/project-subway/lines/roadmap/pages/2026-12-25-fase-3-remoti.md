---
title: Fase 3 — Remoti
proposed_date: 2026-12-25
target_date:
done_date:
priority: high
owner: Andrea
tags: [v1]
status: planned
links: { related: [] }
---

# Fase 3 — Remoti

## What

Clone, fetch, pull e push con avanzamento, login GitHub e GitLab, pull request e merge request.

Immagini profilo degli account, chieste dall'utente il 2026-12-25: accanto all'autore di un commit, di
una pull request o merge request e per l'account collegato.

## Why

Collega Talea ai servizi su cui stanno i repository.

## Acceptance criteria

- [ ] Ciclo completo su un progetto di prova GitHub e uno GitLab
- [ ] Token solo nel portachiavi di sistema, mai in URL, argomenti o log
- [ ] Chi ha un'immagine profilo sull'account collegato si riconosce da quella; gli altri dalle iniziali

## Notes / open questions

Prima di iniziare servono due app OAuth registrate dall'utente, una su GitHub e una su GitLab. Dal
5 gennaio 2027 le nuove app OAuth di GitHub avranno solo token a scadenza.

Prima di offrire il clone va aggiornato l'elenco delle versioni di Git sicure per farlo: a luglio 2025
sono state corrette altre vulnerabilità (CVE-2025-48384, 48385 e 48386), dalla 2.43.7 alla 2.50.1
secondo il ramo.

Con clone, fetch e push entrano nel log dei comandi gli indirizzi dei remoti e le risposte dei loro server: va rivisto
che cosa nasconde `talea-git/src/runner/readable.rs`, per esempio i token fra i parametri di un indirizzo.

Immagini profilo:

- Le scarica il motore, non la pagina: la CSP ammette solo immagini del servizio stesso.
- Solo dai server degli account collegati, con una copia su disco per non richiederle ogni volta.
- Quale account ha scritto un commit lo dice il servizio collegato. Niente servizi terzi come
  Gravatar, che riceverebbero un'impronta degli indirizzi email.
