---
title: Fase 5 — Submodule
proposed_date: 2026-12-30
target_date:
done_date:
priority: high
owner: Andrea
tags: [v1]
status: planned
links: { related: [decisions/0008-lettura-sicura-dei-repository-non-fidati, decisions/0021-un-clone-a-passi-propri, decisions/0024-i-branch-di-un-remoto-hanno-il-nome-che-dice-lui, lessons/2026-12-26-git-entra-nei-repository-annidati] }
---

# Fase 5 — Submodule

## What

Scaricare i submodule di un progetto, tenerli al commit che il progetto usa, lavorarci dentro e inviarli insieme.

## Why

Chiesto dall'utente il 30 dicembre 2026. Era fra le cose rimandate a dopo la v1. Oggi Talea li riconosce e non tocca mai
i loro file, ma dopo un clone le loro cartelle restano vuote e nessuno lo dice.

## Acceptance criteria

- [ ] Prototipo e piano approvati prima di scrivere l'interfaccia
- [ ] Dopo un clone si vede che cosa manca, da quali server arriverebbe, e si scarica con un clic
- [ ] Un submodule in cui non si è cambiato nulla segue il progetto da solo. Gli altri restano dove sono, e si dice
  quali
- [ ] Un commit fatto lì dentro senza un branch non si abbandona mai in silenzio
- [ ] Non si invia un progetto che usa un commit che nessun altro può scaricare, se non lo si vuole
- [ ] Un submodule ha la sua fiducia: approvare il progetto non approva i suoi programmi

## Notes / open questions

Provato il 30 dicembre 2026, uguale con Git 2.37.2 e 2.56.1:

- `git submodule update` risponde 0 e abbandona i commit fatti senza un branch: non sono più in nessun posto che si
  veda.
- Se un file modificato verrebbe coperto si rifiuta, e non perde nulla.
- Passando a un branch che non ha il submodule la sua cartella resta, e risulta un file nuovo: metterla in stage
  aggiungerebbe un repository dentro il repository.
- Se il commit che il progetto usa non è mai stato inviato, chi lo riceve legge `not our ref`.

`git submodule` è uno script, lento su Windows: tre secondi per spostarne uno. Un submodule è un repository come gli
altri: Talea può scaricarlo e spostarlo con le operazioni che ha già, e con le stesse protezioni. Provato il 31
dicembre: con la cartella git in `.git/modules/<nome>`, il file `.git` e `core.worktree` con percorsi relativi, `git` lo
tratta come uno suo. Funziona dopo aver spostato il progetto, dopo `deinit` e `update` senza rete, e con `switch
--recurse-submodules`.

Gli indirizzi li sceglie chi prepara il progetto. Un percorso di rete su Windows basterebbe a far arrivare le
credenziali dell'utente a un altro computer: di un submodule si accettano solo HTTPS e SSH.

Un indirizzo relativo si calcola da quello del progetto, e se sale troppo `git` ne ottiene uno che porta altrove:
`../../../../evil.example/lib.git` diventa `https:/evil.example/lib.git`. Chi esce dal server di partenza si rifiuta.

Anche i nomi li sceglie chi prepara il progetto, e diventano cartelle dentro `.git/modules`. Uno dentro l'altro, come
`lib` e `lib/hooks`, metterebbe i file di un submodule al posto degli hook dell'altro.
