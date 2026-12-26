---
title: 0016-operazioni-in-pausa-lette-dal-repository
date: 2026-12-26
deciders: [Andrea]
tags: [git, conflitti]
status: accepted
links: { related: [roadmap/2026-12-25-fase-2-modifiche-locali, roadmap/2026-12-25-fase-4-conflitti, decisions/0014-modifiche-come-dal-terminale-dopo-la-fiducia, decisions/0015-annulla-con-copie-esatte, lessons/2026-12-26-git-sovrascrive-i-file-ignorati], enables: [features/2026-12-26-modifiche-locali-e-storia] }
---

# 0016 — Un'operazione in pausa si legge dal repository

## Context

Merge, rebase, cherry-pick e revert possono fermarsi sui conflitti. L'utente può concluderli dal
terminale, chiudere Talea a metà, o averli cominciati altrove. Intanto le sue modifiche locali possono
essere d'intralcio.

## Decision

- **Che cosa è in pausa** si legge ogni volta dai file che `git` lascia (`MERGE_HEAD`, `rebase-merge/`,
  `CHERRY_PICK_HEAD`…). Talea non lo ricorda: vale quindi anche per ciò che è iniziato dal terminale, e si
  può annullare per intero anche quello.
- **I conflitti già risolti** si leggono dallo stage (`ls-files --resolve-undo`). Una scelta si può
  cambiare, riaprire e annullare, insieme alle correzioni fatte a mano.
- **Le modifiche d'intralcio** le mette da parte Talea in uno stash, per tutte le operazioni, file nuovi
  compresi. Se l'operazione si ferma, `.git/talea-waiting-stash` dice quale stash aspetta: tornano alla
  fine anche dopo un riavvio. Se andrebbero in conflitto restano nello stash e la cartella rimane pulita.
- **I file ignorati** che verrebbero sovrascritti si cercano prima di partire, e l'operazione si rifiuta.
- **Le due versioni** portano il nome dei branch, mai "nostro" e "loro", che in un rebase sono scambiati.
- Durante una pausa non parte nient'altro. Annulla vale solo per le scelte sui conflitti.

## Alternatives considered

- **`--autostash` di `git`**, previsto dal piano per merge e rebase: esiste solo per quelli, ignora i file
  nuovi e dimentica che cosa era in stage. Un meccanismo solo per tutte le operazioni è più semplice e più
  fedele.
- **Ricordare lo stato in memoria**: sbaglierebbe appena si usa anche il terminale.
- **`--no-overwrite-ignore`**: `git merge` lo accetta, ma lo rispetta solo quando il branch avanza e basta.

## Consequences

- Chi conclude dal terminale un'operazione iniziata con Talea ritrova le modifiche messe da parte
  nell'elenco degli stash, con il nome "Talea: local changes put aside".
- Un rebase con `rebase.updateRefs` sposta anche altri branch: Annulla riporta indietro anche quelli.
- Un'unione costa due letture in più, circa 70 ms, fatte insieme alle altre.
