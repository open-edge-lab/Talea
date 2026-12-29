---
title: 0018-la-rete-ha-un-turno-suo
date: 2026-12-28
deciders: [Andrea]
tags: [git, rete, credenziali, sicurezza]
status: accepted
links: { related: [decisions/0002-git-installato-come-motore, decisions/0008-lettura-sicura-dei-repository-non-fidati, decisions/0014-modifiche-come-dal-terminale-dopo-la-fiducia, roadmap/2026-12-25-fase-3-remoti, decisions/0019-un-pull-toglie-solo-cio-che-intralcia, decisions/0020-un-push-non-forza-mai-da-solo, decisions/0021-un-clone-a-passi-propri, lessons/2026-12-28-le-parole-di-un-server-non-sono-un-argomento, lessons/2026-12-28-nascondendo-la-password-si-nasconde-il-server, decisions/0022-un-codice-da-confermare-e-i-token-nel-portachiavi], enables: [features/2026-12-28-remoti] }
---

# 0018 — La rete ha un turno suo, e le credenziali restano quelle di git

## Context

Scaricare può durare minuti, e un server può non rispondere mai. Fino alla Fase 2 ogni comando leggeva, e allora non
poteva collegarsi, oppure modificava, e allora teneva fermo tutto il resto.

Le password le conosce già `git`, attraverso Credential Manager, il portachiavi o l'agente SSH. Quando mancano le chiede
in un terminale, che un'interfaccia non ha.

## Decision

- **Un comando in rete non occupa il turno di chi modifica.** Mentre scarica si può mettere in stage e creare commit:
  solo l'unione aspetta. In un repository si collega uno alla volta, con l'avanzamento, e si può sempre interrompere.
- **Le credenziali sono quelle di `git`.** Talea non ne conserva di sue, tranne i permessi degli account collegati, che
  stanno nel portachiavi del sistema: si presenta come l'ultimo dei portachiavi (`credential.helper`), quindi risponde
  solo quando gli altri non sanno. Dove c'è un account collegato `git` chiede solo a lei, che si rivolge agli altri
  (decisione 0022).
- **Una password arriva a `git` da un canale privato**: una pipe con nome su Windows, un socket altrove, con un segreto
  che vale per quel comando soltanto. Non passa da argomenti, indirizzi, file o log.
- **A chi serve lo dice `git`, non una frase.** Protocollo, server e nome arrivano separati: in un testo come
  `Password for 'https://…'` un indirizzo scritto apposta potrebbe passare per un altro. Solo `ssh` parla a frasi:
  quelle si mostrano come sono, e non aprono mai un account che Talea conosce.
- **Il controllo automatico tace.** Parte solo per i remoti che in quel repository l'utente ha già usato, solo mentre
  guarda Talea, usa ciò che sa e non chiede nulla. Non parte verso un server in `http`: su un'altra rete la password
  passerebbe in chiaro, senza che nessuno lo abbia chiesto.
- **Un indirizzo è un indirizzo.** `ext::`, e ciò che comincia con `-`, si rifiutano prima di arrivare a `git`. Le
  impostazioni che possono avviare programmi verso un remoto si mostrano nella domanda sulla fiducia. Anche un remoto
  che è una cartella di questo computer: `git` ne avvia gli hook. Uno scritto in Talea lo ha già scelto l'utente.
- **Di un indirizzo si deve capire il server.** Per `ssh` e `git` `git` decodifica tutto prima di cercarlo, e cerca le
  parentesi quadre ovunque, percorso compreso: `ssh://evil.example:22%2F@github.com/app` e
  `ssh://git@github.com/team@[evil.example]/app` portano tutti e due a `evil.example`. E in altri alfabeti ci sono
  lettere uguali alle nostre. Se non è chiaro si mostra per intero, nella domanda sulla fiducia (`has_clear_server`).
- **Ciò che arriva resta da parte.** Prima di collegarsi si controlla che nessun riferimento, e nessuna cartella, porti
  dai branch dei remoti a quelli dell'utente, o al contrario: un repository preparato da altri può farli coincidere, e
  un fetch li riscriverebbe. Per lo stesso motivo una regola che scrive fra i tag si mostra prima, e ferma il controllo
  automatico.
- **Una cartella ammessa può portare altrove.** Se il servizio web è limitato ad alcune cartelle, un remoto che è una
  cartella si segue fino in fondo come fa `git`: file `.git`, `commondir`, `alternates`, e ogni collegamento fra
  riferimenti e contenuti. Le regole sono quelle di `git` alla lettera, spazi compresi; ciò che non si capisce si
  rifiuta.
- **Una password scritta in un indirizzo si toglie da lì** prima di registrarlo, e vale come una risposta data a `git`.
  Nella configurazione finirebbe in chiaro, e da lì nei log.
- **Ciò che scrive un server è solo testo.** Non diventa mai un argomento di `git`, si mostra con i caratteri nascosti
  in vista, e non può passare per una domanda di `ssh`.

## Alternatives considered

- **Una libreria di rete propria**: due modi diversi di collegarsi, e le configurazioni aziendali (proxy, certificati,
  chiavi su dispositivo) da rifare da capo.
- **Un portachiavi di Talea**: un posto in più in cui conservare le stesse password.
- **`GIT_ASKPASS` anche per https**: è una frase, vedi sopra.

## Consequences

- Funziona da subito con ciò che è già configurato. Il login a GitHub e GitLab, nella seconda parte della fase, aggiunge
  un modo per ottenere un token, non un altro modo per usarlo.
- Se il portachiavi di sistema non c'è, l'account resta in memoria finché Talea è aperta.
- Un server lento non ferma il lavoro, ma un secondo pull aspetta il primo.
