---
title: Stato di un repository su desktop e browser
date: 2026-12-25
deprecated_date:
removed_date:
area: [backend, frontend]
owner: Andrea
tags: [git, https, tauri]
status: experimental
links: { implements: [roadmap/2026-12-25-fase-0-fondamenta], decided_by: [decisions/0001-motore-rust-unico-con-piu-interfacce, decisions/0002-git-installato-come-motore, decisions/0003-ogni-funzione-e-una-operazione, decisions/0004-servizio-solo-locale-in-https, decisions/0005-accesso-con-link-monouso-senza-cookie, decisions/0008-lettura-sicura-dei-repository-non-fidati] }
---

# Stato di un repository su desktop e browser

## What it does

Si sceglie una cartella e Talea mostra il branch corrente, la distanza dal branch remoto seguito e i
file modificati, divisi fra in conflitto, in stage, non in stage e non tracciati. La schermata è la
stessa nella finestra desktop e nel browser.

## Where it lives

| Aspect | Location |
|---|---|
| Operazioni | `crates/talea-app/src/operations/` (`app.info`, `repo.open`, `repo.status`) |
| Lettura di `git` | `crates/talea-git/src/` |
| Servizio web | `crates/talea-server/src/` |
| Comando `talea` | `crates/talea-cli/src/` |
| Finestra | `apps/desktop/` |
| Interfaccia | `ui/src/` |
| Tests | `cargo test`, `ui/src/**/*.test.tsx`, `e2e/tests/` |

## How to use

- Browser: `talea serve`, poi `talea open` ogni volta che serve un nuovo link di accesso.
- Desktop: `npm run desktop` in sviluppo.
- Variabili: `TALEA_HOME` sposta i dati, `TALEA_GIT` indica quale `git` usare, `TALEA_LOG` cambia il
  dettaglio dei log.

## Constraints / limits

- Richiede `git` 2.37 o successivo.
- Dal browser si aprono solo le cartelle ammesse con `talea serve --root`.
- Lo stato si aggiorna a richiesta: l'aggiornamento in tempo reale arriva con la Fase 1.
- Provato su Windows 11. Per Linux e macOS è stata verificata solo la compilazione di motore, app e
  gestione dei certificati.
- `talea cert trust` su Linux richiede `certutil` di NSS.
