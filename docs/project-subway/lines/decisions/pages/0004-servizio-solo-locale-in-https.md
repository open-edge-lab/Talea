---
title: 0004-servizio-solo-locale-in-https
date: 2026-12-25
deciders: [Andrea]
tags: [sicurezza, https, certificati]
status: accepted
links: { related: [roadmap/2026-12-25-fase-0-fondamenta, decisions/0005-accesso-con-link-monouso-senza-cookie, decisions/0022-un-codice-da-confermare-e-i-token-nel-portachiavi], enables: [features/2026-12-25-stato-del-repository-su-desktop-e-browser] }
---

# 0004 — Servizio solo locale, in HTTPS di default

## Context

Chi raggiunge il servizio può leggere e modificare i repository. L'utente ha scelto l'accesso dal
solo PC su cui gira, con HTTPS attivo di default e senza avvisi del browser.

## Decision

- Ascolto solo su `127.0.0.1` e `::1`, porta 7420 configurabile.
- Certificato generato sul PC, valido solo per `localhost`, **non CA**, durata 12 mesi: lo stesso
  schema del certificato di sviluppo di .NET.
- `talea cert trust` lo aggiunge all'archivio dell'utente, sempre su richiesta esplicita.
  `talea cert remove` lo toglie.
- Nessun header HSTS: su `localhost` varrebbe per tutte le porte e bloccherebbe le altre app
  locali che usano HTTP.

## Alternatives considered

- **CA locale in stile mkcert**: comoda, ma la sua chiave permetterebbe di intercettare tutto il
  traffico del PC. Il README di mkcert stesso ne sconsiglia l'uso sui computer degli utenti finali.
- **HTTP semplice**: su `127.0.0.1` è accettabile, ma l'utente vuole HTTPS e con HTTP/2 cade anche
  il limite di sei connessioni per scheda del browser.

## Consequences

- Alla scadenza il certificato si rinnova e serve una nuova conferma.
- I client MCP basati su Node non leggono l'archivio di sistema: anche per questo MCP usa stdio
  (vedi 0006).
- Per usare Talea da un altro dispositivo serve un tunnel, per esempio SSH.
