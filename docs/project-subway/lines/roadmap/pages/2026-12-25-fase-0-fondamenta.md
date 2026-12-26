---
title: Fase 0 — Fondamenta
proposed_date: 2026-12-25
target_date:
done_date:
priority: high
owner: Andrea
tags: [v1]
status: in-progress
links: { related: [decisions/0001-motore-rust-unico-con-piu-interfacce, decisions/0002-git-installato-come-motore, decisions/0003-ogni-funzione-e-una-operazione, decisions/0004-servizio-solo-locale-in-https, decisions/0005-accesso-con-link-monouso-senza-cookie], implemented_by: [features/2026-12-25-stato-del-repository-su-desktop-e-browser] }
---

# Fase 0 — Fondamenta

## What

Lo scheletro che cammina: motore minimo, servizio HTTPS, finestra desktop, CI.

## Why

Verificare subito, su una funzione piccola, tutte le parti che reggeranno le altre.

## Acceptance criteria

- [x] Un repository aperto mostra branch e file modificati, uguali su desktop e browser
- [x] Senza token, con Host o Origin estranei le richieste vengono rifiutate
- [x] Peso e tempi misurati e registrati in `docs/measurements.md`
- [ ] `talea cert trust` provato a mano: `https://localhost:7420` senza avvisi in Edge e Chrome

## Notes / open questions

- Obiettivi: servizio sotto 30 MB di memoria a riposo, eseguibile `talea` sotto 15 MB.
- La pipeline `.gitlab-ci.yml` non è mai stata eseguita: dal 26 dicembre 2026 il progetto è su GitHub, che
  usa un altro formato. Portarla lì darebbe la prima prova completa su Linux e macOS.
