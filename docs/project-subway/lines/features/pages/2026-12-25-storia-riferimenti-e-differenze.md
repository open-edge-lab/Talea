---
title: Storia, riferimenti e differenze di un repository
date: 2026-12-25
deprecated_date:
removed_date:
area: [backend, frontend]
owner: Andrea
tags: [git, grafo, diff, tempo-reale]
status: experimental
links: { implements: [roadmap/2026-12-25-fase-1-lettura], decided_by: [decisions/0008-lettura-sicura-dei-repository-non-fidati, decisions/0009-storia-letta-una-volta-e-tenuta-in-memoria, decisions/0010-differenze-senza-editor, decisions/0011-tempo-reale-solo-mentre-si-guarda], related: [features/2026-12-26-modifiche-locali-e-storia, roadmap/2026-12-30-ricerca] }
---

# Storia, riferimenti e differenze di un repository

## What it does

La schermata principale, uguale nella finestra e nel browser:

- **Grafo** dei commit con etichette per branch e tag. La storia del branch corrente è sempre la linea
  dritta a sinistra, l'unica verde. La prima riga è delle modifiche locali e c'è anche quando non ce ne
  sono: così le altre non si spostano mentre si scopre quante sono.
- **Riferimenti**: branch locali e remoti in cartelle, worktree, stash, tag, distanza dal remoto. Ogni
  branch si può nascondere o vedere da solo.
- **Dettaglio**: messaggio, autore, genitori e file di un commit, oppure le modifiche locali.
- **Differenze** di un file, unificate o affiancate, con le parole cambiate e i colori del linguaggio.
- **Ricerca** per testo, autore, SHA, periodo e percorso: i risultati si evidenziano o restano da
  soli. "Storia del file" mostra i commit che hanno cambiato un file.
- **Tempo reale**: commit e file cambiati da altri programmi compaiono da soli.
- **Repository recenti** e **repository fidati**: per chi usa Git LFS o altri filtri, Talea mostra i
  comandi che partirebbero e chiede prima di avviarli.

## Where it lives

| Aspect | Location |
|---|---|
| Operazioni | `crates/talea-app/src/operations/` (`history.*`, `refs.*`, `commit.*`, `diff.*`, `repo.*`) |
| Ordine e corsie del grafo | `crates/talea-core/src/history/` |
| Storia in memoria e viste | `crates/talea-app/src/history/` |
| Osservazione dei file | `crates/talea-app/src/watch/`, `crates/talea-server/src/routes/watch.rs`, `apps/desktop/src/watching.rs` |
| Preferenze e fiducia | `crates/talea-app/src/settings.rs`, `crates/talea-app/src/settings/` |
| Lettura di `git` | `crates/talea-git/src/` |
| Colori del codice, in un altro thread | `ui/src/diff/coloring.ts` |
| Interfaccia | `ui/src/` (`graph/`, `references/`, `details/`, `diff/`, `search/`, `workspace/`) |
| Tests | `cargo test`, `ui/src/**/*.test.ts*`, `e2e/tests/shared-*.spec.ts` |

## How to use

- Tasti: frecce, Pagina su/giù, Inizio e Fine per scorrere, Invio apre il primo file, Esc torna
  indietro, `/` cerca, Maiusc+Invio va al risultato precedente.
- Le larghezze dei pannelli, il tema e la vista delle differenze si ricordano.

## Constraints / limits

- Le differenze di un merge sono rispetto al primo genitore. In uno stash mancano i file non
  tracciati.
- Il filtro per percorso vuole il percorso esatto di un file o di una cartella e non segue le
  rinomine.
- Provata su Windows 11, con Git 2.37.2 e 2.56.1. Su Linux passano le prove del motore e
  dell'applicazione (Debian in WSL); servizio e finestra lì non sono mai stati avviati, e macOS non è
  mai stato provato.
