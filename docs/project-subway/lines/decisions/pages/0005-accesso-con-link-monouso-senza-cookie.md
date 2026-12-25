---
title: 0005-accesso-con-link-monouso-senza-cookie
date: 2026-12-25
deciders: [Andrea]
tags: [sicurezza, autenticazione]
status: accepted
links: { related: [roadmap/2026-12-25-fase-0-fondamenta, decisions/0004-servizio-solo-locale-in-https, decisions/0011-tempo-reale-solo-mentre-si-guarda], enables: [features/2026-12-25-stato-del-repository-su-desktop-e-browser] }
---

# 0005 — Accesso con link monouso, senza cookie

## Context

Anche in ascolto solo locale, qualsiasi pagina aperta nel browser può provare a chiamare
`localhost` (DNS rebinding, CSRF). I cookie inoltre non distinguono le porte: quelli di
`localhost:7420` arriverebbero anche a un'altra app su `localhost:3000`.

## Decision

- `talea open` genera un codice monouso, ne salva l'impronta nella cartella privata dell'utente e
  apre `https://localhost:7420/#code=…`. Il codice sta nel frammento, che il browser non invia mai
  al server e che non finisce nei log.
- La pagina scambia il codice con un token di sessione, tenuto nella scheda e inviato
  nell'header `Authorization`.
- Prima dell'accesso valgono i controlli su `Host`, `Origin` e `Sec-Fetch-Site`, gli stessi già
  usati in Open2Bill.

## Alternatives considered

- **Cookie di sessione**: condivisi fra tutte le porte di `localhost`.
- **Password**: un segreto in più da gestire per un servizio usato da una sola persona.
- **Nessun accesso, solo controllo dell'Host**: ogni programma del PC potrebbe usare il servizio.

## Consequences

- La fiducia si basa sulla cartella privata dell'utente, la stessa che protegge la chiave del
  certificato.
- Chiudendo la scheda il token si perde: si rientra con `talea open`.
