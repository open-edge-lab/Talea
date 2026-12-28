---
title: Log dei comandi Git
date: 2026-12-27
deprecated_date:
removed_date:
area: [backend, frontend]
owner: Andrea
tags: [git, log, trasparenza]
status: experimental
links: { related: [features/2026-12-26-modifiche-locali-e-storia, roadmap/2026-12-25-fase-2-modifiche-locali, decisions/0008-lettura-sicura-dei-repository-non-fidati, features/2026-12-28-remoti] }
---

# Log dei comandi Git

## What it does

Un pannello sotto al grafo elenca i comandi `git` che Talea esegue sul repository aperto, mentre li esegue. Sono
raccolti per azione, con ora, durata ed esito; di un comando rifiutato si legge subito la risposta di `git` o dell'hook.

- **Modifiche** mostra solo i comandi che possono cambiare il repository, **Tutti** anche le letture.
- Si apre dal pulsante **Log** in basso a destra e si ridimensiona trascinando la presa sul bordo in alto.
- Il titolo lo riduce a una barra con l'ultimo comando, e lo riapre. Lo si riduce anche trascinando il bordo fino in
  fondo. Al riavvio si ritrova com'era.

## Why

Chiesto dall'utente il 2026-12-26: chi conosce `git` vuole sapere che cosa succede, e chi lo impara vede i comandi
dietro a ogni gesto.

## How it works

- `git` parte solo da `talea-git::runner`: lì `CommandLog` registra ogni comando quando comincia e quando finisce. Uno
  abbandonato risulta fermato.
- Chi lo ha chiesto arriva da `on_behalf_of`, con cui `App::call` avvolge ogni operazione: è lo stesso numero di
  richiesta dei log su disco.
- L'interfaccia chiede le novità con `commands.read` una volta al secondo, e solo a pannello aperto. L'operazione non
  aspetta il turno: un commit fermo su un hook si vede mentre lavora.
- Un nome di branch o di file può contenere segni che per un terminale separano due comandi. `shell-word.ts` scrive ogni
  parola in modo che un comando copiato dal log resti uno solo in bash, PowerShell e cmd.
- L'altezza la decide `LogPanel`: la griglia della schermata si adatta, e l'avviso dopo una modifica resta sopra al log.
- I nomi delle azioni stanno in `ui/src/i18n/log/`: un'operazione nuova a cui manchi non compila (`ChangingOperation`).

## Limits

- Solo in memoria: gli ultimi 500 comandi che modificano e 500 che leggono, da quando Talea è aperta.
- Negli indirizzi sono nascosti nome, password e token scritti prima di `@`, non ancora quelli fra i parametri.
- Mancano le opzioni con cui Talea protegge i comandi, e i dati che passa loro a parte: si vedono solo i nomi dei file,
  i primi venti.
- I comandi che Talea esegue in un'altra cartella, come quelle collegate, non compaiono.
