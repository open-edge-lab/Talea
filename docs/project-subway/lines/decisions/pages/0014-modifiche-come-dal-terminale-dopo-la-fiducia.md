---
title: 0014-modifiche-come-dal-terminale-dopo-la-fiducia
date: 2026-12-26
deciders: [Andrea]
tags: [sicurezza, git]
status: accepted
links: { related: [roadmap/2026-12-25-fase-2-modifiche-locali, decisions/0002-git-installato-come-motore, decisions/0008-lettura-sicura-dei-repository-non-fidati, decisions/0015-annulla-con-copie-esatte, decisions/0016-operazioni-in-pausa-lette-dal-repository], enables: [features/2026-12-26-modifiche-locali-e-storia] }
---

# 0014 — Le modifiche si comportano come dal terminale, dopo la fiducia

## Context

Le letture non avviano mai i programmi di un repository (decisione 0008). Un commit invece deve far
partire gli hook, i filtri di Git LFS e la firma: senza, un commit fatto con Talea sarebbe diverso da
quello fatto dal terminale.

## Decision

- I comandi che modificano passano da un avvio diverso, `ChangingGit`: `PATH` completo, hook, filtri e
  firme attivi, nessuna variabile `GIT_DIR` che passerebbe agli hook.
- Prima della prima modifica Talea elenca **tutti** i programmi che il repository può avviare, hook
  compresi, e chiede se ci si fida. Se non ne ha non chiede nulla. Il sì vale per quei programmi: se
  cambiano, si torna a chiedere.
- `repo.filters` è diventata `repo.programs`.
- Un comando partito va fino in fondo anche se la finestra si chiude. Si può interrompere solo quando
  crea un commit solo: mentre lavora un hook non è ancora cambiato nulla.
- Quando `git` ha finito non si aspetta chi ha ereditato il suo output: un hook può lasciare acceso un
  programma.
- Le risposte si riconoscono dal testo, in inglese (`LANGUAGE=en`), perché i codici di uscita cambiano da
  una versione all'altra e a volte mentono.

## Alternatives considered

- **Hook spenti**: più sicuro, ma un commit salterebbe controlli su cui il gruppo conta.
- **Chiedere la fiducia sempre, anche senza programmi**: una domanda in più in quasi ogni repository.
- **Fidarsi dei codici di uscita**: con Git 2.37.2 su Windows `git switch` risponde 0 anche se non è
  riuscito a sostituire un file.

## Consequences

- Ogni modifica costa un comando in più, circa 35 ms, per controllare che i programmi siano ancora quelli
  approvati.
- L'editor per i conflitti è quello scelto dall'utente in `git`, mai quello indicato dal repository. Fra
  gli altri si sceglie solo tra quelli trovati sul PC: un comando qualsiasi permetterebbe a chi usa
  un'interfaccia di avviare ciò che vuole.
