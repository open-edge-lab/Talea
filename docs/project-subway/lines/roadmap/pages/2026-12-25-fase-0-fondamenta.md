---
title: Fase 0 — Fondamenta
proposed_date: 2026-12-25
target_date:
done_date:
priority: high
owner: Andrea
tags: [v1]
status: in-progress
links: { related: [decisions/0001-motore-rust-unico-con-piu-interfacce, decisions/0002-git-installato-come-motore, decisions/0003-ogni-funzione-e-una-operazione, decisions/0004-servizio-solo-locale-in-https, decisions/0005-accesso-con-link-monouso-senza-cookie] }
---

# Fase 0 — Fondamenta

## What

Lo scheletro che cammina: motore minimo, servizio HTTPS, finestra desktop, CI.

## Why

Verificare subito, su una funzione piccola, tutte le parti che reggeranno le altre.

## Acceptance criteria

- [ ] Un repository aperto mostra branch e file modificati, uguali su desktop e browser
- [ ] Senza token, con Host o Origin estranei le richieste vengono rifiutate
- [ ] Peso e tempi misurati e registrati in `docs/`

## Notes / open questions

Obiettivi: servizio sotto 30 MB di memoria a riposo, eseguibile `talea` sotto 15 MB.
