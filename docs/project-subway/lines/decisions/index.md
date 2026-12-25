# Decisions — Index

ADR-style. Numerazione progressiva `NNNN`. Ogni entry:
`- [NNNN — Titolo](pages/NNNN-<slug>.md) — status — one-line summary`.

---

## Accepted

- [0001 — Un solo motore in Rust con più interfacce](pages/0001-motore-rust-unico-con-piu-interfacce.md) — accepted — Tauri per il desktop, HTTPS per il browser, `talea` per MCP e terminale
- [0002 — Il `git` installato come motore](pages/0002-git-installato-come-motore.md) — accepted — nessuna libreria Git: le misure bastano e il comportamento è quello del terminale
- [0003 — Ogni funzione è un'operazione con un livello di rischio](pages/0003-ogni-funzione-e-una-operazione.md) — accepted — un file per funzione, permessi e conferme decisi in un solo punto
- [0004 — Servizio solo locale, in HTTPS di default](pages/0004-servizio-solo-locale-in-https.md) — accepted — certificato proprio per `localhost`, nessuna CA locale
- [0005 — Accesso con link monouso, senza cookie](pages/0005-accesso-con-link-monouso-senza-cookie.md) — accepted — token nella scheda, mai condiviso con altre porte
- [0006 — Server MCP via stdio con livelli di accesso](pages/0006-mcp-via-stdio-con-livelli-di-accesso.md) — accepted — lettura di default, conferma sempre per le operazioni distruttive
- [0007 — Il prodotto si chiama Talea](pages/0007-nome-talea.md) — accepted — "Git" nel nome richiede un permesso
- [0008 — Leggere un repository non avvia mai i suoi programmi](pages/0008-lettura-sicura-dei-repository-non-fidati.md) — accepted — filtri, fsmonitor, rete e submodule neutralizzati in lettura

## Proposed

## Superseded / deprecated
