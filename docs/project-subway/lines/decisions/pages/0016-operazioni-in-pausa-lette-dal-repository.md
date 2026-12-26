---
title: 0016-operazioni-in-pausa-lette-dal-repository
date: 2026-12-26
deciders: [Andrea]
tags: [git, conflitti]
status: accepted
links: { related: [roadmap/2026-12-25-fase-2-modifiche-locali, roadmap/2026-12-25-fase-4-conflitti, decisions/0014-modifiche-come-dal-terminale-dopo-la-fiducia, decisions/0015-annulla-con-copie-esatte, lessons/2026-12-26-git-sovrascrive-i-file-ignorati, lessons/2026-12-26-git-porta-i-file-nelle-cartelle-rinominate, lessons/2026-12-26-una-serie-di-commit-salta-quello-bloccato], enables: [features/2026-12-26-modifiche-locali-e-storia] }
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
- **Si conclude ciò che l'utente vede.** Continuare, saltare e abbandonare ricevono la pausa mostrata: se
  nel frattempo è un'altra, non succede nulla.
- **Le modifiche d'intralcio** le mette da parte Talea in uno stash, per tutte le operazioni, file nuovi
  compresi. `.git/talea-waiting-stash` dice quale stash aspetta e quale operazione, da prima di cominciare.
  Lo stash si elimina solo quando tutto è tornato al suo posto; se andrebbe in conflitto resta lì, e la
  cartella rimane pulita.
- **Le modifiche rimaste indietro**, perché Talea si è chiusa a metà o l'operazione è finita dal terminale,
  si propongono con `waiting.read`: l'utente le riprende o le lascia nello stash.
- **Un file portato dall'operazione e poi cambiato** o tolto dallo stage resterebbe fuori dal suo commit:
  continuando, Talea lo nomina e aspetta.
- **Abbandonando** tornano il branch e i file dell'operazione. Le modifiche fatte durante la pausa restano, e
  se qualcosa è finito in uno stash o il branch ha dei commit in più, lo si dice.
- **I file ignorati** che verrebbero sovrascritti si cercano prima di partire, e l'operazione si rifiuta. Se
  uno si trova dove `git` potrebbe portare un file nuovo seguendo una cartella rinominata, quel file resta
  nella sua cartella.
- **Le due versioni** portano il nome dei branch, mai "nostro" e "loro", che in un rebase sono scambiati.
- Durante una pausa non parte nient'altro. Annulla vale solo per le scelte sui conflitti.

## Alternatives considered

- **`--autostash` di `git`**, previsto dal piano per merge e rebase: esiste solo per quelli, ignora i file
  nuovi e dimentica che cosa era in stage. Un meccanismo solo per tutte le operazioni è più semplice e più
  fedele.
- **Ricordare lo stato in memoria**: sbaglierebbe appena si usa anche il terminale.
- **`--no-overwrite-ignore`**: `git merge` lo accetta, ma lo rispetta solo quando il branch avanza e basta.
- **Rimettere a posto da soli, al riavvio, le modifiche rimaste indietro**: nel frattempo la cartella può
  essere un'altra. Decide chi guarda.

## Consequences

- Chi conclude dal terminale un'operazione iniziata con Talea vede una striscia che propone di riprendere le
  modifiche. Sono anche nell'elenco degli stash, con il nome "Talea: local changes put aside".
- Una serie di copie iniziata dal terminale (`cherry-pick a b c`) si può continuare, saltando un commit alla
  volta, ma non interrompere: fermandola resterebbe a metà.
- Un rebase con `rebase.updateRefs` sposta anche altri branch: Annulla riporta indietro anche quelli.
- Un'unione costa due letture in più, circa 70 ms, fatte insieme alle altre.
