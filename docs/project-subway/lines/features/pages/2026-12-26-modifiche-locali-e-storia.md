---
title: Modifiche locali, branch e storia
date: 2026-12-26
deprecated_date:
removed_date:
area: [backend, frontend]
owner: Andrea
tags: [git, commit, branch, merge, rebase, annulla]
status: experimental
links: { implements: [roadmap/2026-12-25-fase-2-modifiche-locali], decided_by: [decisions/0014-modifiche-come-dal-terminale-dopo-la-fiducia, decisions/0015-annulla-con-copie-esatte, decisions/0016-operazioni-in-pausa-lette-dal-repository], related: [features/2026-12-25-storia-riferimenti-e-differenze, features/2026-12-27-log-dei-comandi, features/2026-12-28-remoti, features/2026-12-31-editor-dei-conflitti] }
---

# Modifiche locali, branch e storia

## What it does

- **Stage** di file, blocchi e singole righe; scarto, con i file nuovi nel cestino.
- **Commit**, anche di tutto con un gesto o modificando l'ultimo. Un hook in corso si può interrompere, e se
  rifiuta si legge perché.
- **Branch e tag**: creare, rinominare, eliminare, passare dall'uno all'altro. Un branch con commit che non
  sono altrove si elimina solo dopo averlo saputo.
- **Stash** e **cartelle di lavoro** collegate, per avere due branch aperti insieme.
- **Merge, rebase, cherry-pick, revert e reset**, dal menu o trascinando un branch su un altro. Il menu
  propone solo ciò che cambierebbe qualcosa.
- **Conflitti**: per ogni file una delle due versioni, o l'editor esterno. Una striscia dice che cosa manca.
- **Annulla** per ognuna di queste modifiche, un passo per volta.
- **Avvisi** quando qualcosa resta indietro: modifiche finite in uno stash, commit rimasti senza branch.
- **Fiducia**: prima della prima modifica, i programmi e le impostazioni con cui il repository può avviarne.
- **Modifiche rimaste indietro**: se Talea si è chiusa a metà, propone di riprenderle.

## Where it lives

| Aspect | Location |
|---|---|
| Operazioni | `crates/talea-app/src/operations/` (`stage.*`, `discard.*`, `commit.*`, `branch.*`, `tag.*`, `stash.*`, `worktree.*`, `merge.*`, `rebase.*`, `paused.*`, `waiting.*`, `conflict.*`, `undo.*`) |
| Ciò che hanno in comune | `crates/talea-app/src/changes/`, `crates/talea-app/src/undo/` |
| Righe scelte | `crates/talea-core/src/selection.rs` |
| Comandi di `git` che modificano | `crates/talea-git/src/runner/changing.rs` |
| Che cosa può partire | `crates/talea-git/src/settings/`, `crates/talea-git/src/programs/`, `crates/talea-app/src/changes/turn.rs` |
| Interfaccia | `ui/src/` (`changes/`, `menus/`, `questions/`, `paused/`) |
| Tests | `crates/talea-app/src/operations/tests/`, `crates/talea-git/tests/real_git/`, `e2e/tests/shared-{changes,branches,history}.spec.ts` |

## How to use

- Tasto destro su un commit, un branch, uno stash o un tag. Accanto a ogni voce c'è il nome che usa `git`.
- Doppio clic su un branch per passarci. `Ctrl Z` annulla, `Ctrl Invio` crea il commit.
- Nella differenza un clic sceglie una riga, con Maiusc un intervallo.

## Constraints / limits

- Annulla vale finché Talea resta aperta.
- Uno stash contiene i file come li registra `git`. Se un filtro toglie qualcosa, come i risultati di un notebook,
  riprendendolo dopo aver riaperto Talea non torna: la versione intera è nel cestino.
- Mettere da parte e riprendere le modifiche richiede circa dieci secondi ogni mille file.
- Chiudendo Talea si aspetta fino a 30 secondi la modifica in corso; poi ciò che era da parte viene proposto alla
  prossima apertura.
- Rebase interattivo e contenuto dei submodule: dopo la v1. Un `rebase -i` iniziato dal terminale si può
  comunque continuare o abbandonare da qui.
- L'editor dei conflitti integrato è la Fase 4.
- Provata su Windows 11 con Git 2.37.2 e 2.56.1. Le prove del motore passano anche su Debian, con Git
  2.39.2; macOS non è mai stato provato.
