---
title: "Editor dei conflitti"
date: 2026-12-31
deprecated_date:
removed_date:
area: [backend, frontend]
owner: Andrea
tags: [conflitti, merge, rebase, editor]
status: experimental
links: { implements: [roadmap/2026-12-25-fase-4-conflitti], decided_by: [decisions/0026-i-conflitti-si-compongono-dalle-versioni-nello-stage], related: [features/2026-12-26-modifiche-locali-e-storia, features/2026-12-28-remoti] }
---

# Editor dei conflitti

## What it does

- Le due versioni affiancate, e sotto il risultato. Ciò che ha cambiato una parte sola è già unito, con il colore del
  suo branch.
- Uno scontro si prende intero o riga per riga, da una parte o da tutte e due: conta l'ordine. Nel risultato si scrive.
- Salvato un file si apre il successivo. Un file eliminato da una parte si tiene o si elimina; ciò che non è testo, è
  enorme o sta in Git LFS si sceglie intero.
- Vale per unioni, rebase, commit copiati o contrari, stash e pull. Si usa anche solo da tastiera.
- Se il file era già stato corretto a mano lo dice, e Annulla lo rimette.
- Ciò che non è ancora salvato resta finché Talea è aperta, anche cambiando file o repository. L'elenco lo segnala, e
  Talea chiede prima di concludere l'operazione o di chiudersi. Se intanto il conflitto non c'è più, il testo si può
  ancora copiare.

## Where it lives

| Aspect | Location |
|---|---|
| Operazioni | `conflict.read`, `conflict.write` in `crates/talea-app/src/operations/` |
| Parti di un file | `crates/talea-git/src/conflict_parts.rs` e la sua cartella |
| Che cosa ha scritto l'utente, e che cosa `git` | `crates/talea-git/src/{hand_written,shown_versions}.rs` |
| Scelta, scrittura, riapertura | `crates/talea-git/src/{conflict_change,conflict_writing,conflict_state,new_file}.rs`, `crates/talea-app/src/changes/{conflicts,conflict_return}.rs` |
| Interfaccia | `ui/src/conflicts/`: `draft.ts` che cosa si è deciso, `drafts.ts` annulla e bozze, `writing.ts` e `endings.ts` le righe scritte e come vanno a capo, `Panes.tsx` i due riquadri. Domanda alla chiusura: `ui/src/workspace/use-closing-question.ts`, `apps/desktop/src/closing.rs` |
| Tests | `crates/talea-git/tests/real_git/conflict_parts*`, `crates/talea-app/src/operations/tests/composed*`, `overtaken_choices.rs`, `exact_moments/pending_choices.rs`, scene "composing" in `pulling/interruptions/scenes.rs`, `e2e/tests/shared-conflicts.spec.ts` |

## How to use

- Un clic su un file nell'elenco dei conflitti. I tasti sono nella guida, sezione "Conflitti".
- Prototipo approvato: `docs/prototypes/conflicts/index.html`.
- Provare la divisione in parti su migliaia di versioni a caso, contro `git merge-file`:
  `FROM=0 cargo test -p talea-git --test real_git many_random_versions -- --ignored`.

## Constraints / limits

- Un file che non è in UTF-8 si legge e si scrive in Windows-1252: ciò che lì non esiste si segnala prima di salvare.
- Le immagini non si affiancano: dopo la v1.
- La bozza si perde chiudendo Talea, se alla domanda si risponde di sì.
