---
title: 0023-una-richiesta-vale-per-cio-che-si-e-visto
date: 2026-12-29
deciders: [Andrea]
tags: [github, gitlab, pull-request, sicurezza]
status: accepted
links: { related: [decisions/0008-lettura-sicura-dei-repository-non-fidati, decisions/0014-modifiche-come-dal-terminale-dopo-la-fiducia, decisions/0020-un-push-non-forza-mai-da-solo, decisions/0022-un-codice-da-confermare-e-i-token-nel-portachiavi, roadmap/2026-12-25-fase-3-remoti], enables: [features/2026-12-29-account-e-pull-request] }
---

# 0023 — Una pull request vale per ciò che si è visto

## Context

Una pull request cambia mentre la si guarda: chi l'ha aperta può aggiungere un commit un attimo prima di un clic su
"Unisci". Titoli, descrizioni, nomi e codice li può scrivere chiunque, anche uno sconosciuto da un fork. E ciò che si
decide qui vale per tutti, e non si annulla.

## Decision

- **Approvare e unire portano con sé il commit che l'utente ha visto.** Se nel frattempo ce n'è un altro il servizio si
  rifiuta, e Talea mostra com'è adesso.
- **Si scaricano proprio quei commit**, chiesti per nome: i file che si leggono sono quelli della richiesta, non quelli
  di un branch che intanto è andato avanti. Nessun branch dell'utente cambia.
- **Provarla è un cambio di branch come gli altri**: le modifiche d'intralcio si mettono da parte, Annulla torna
  indietro, e hook, filtri e impostazioni che arrivano con lei non partono prima del sì dell'utente. Se viene da un
  fork il branch si chiama `pr/12` o `mr/12`. I commit dell'utente su quel branch restano sempre.
- **Unire è distruttivo**: una conferma, e mai un'opzione di un'altra operazione. Il branch remoto si elimina solo se è
  ancora al commit che è stato unito.
- **Creandola si inviano prima i commit che mancano**, con le stesse regole di un push. Se qualcosa non riesce, ciò che
  l'utente ha scritto resta nel modulo.
- **I testi del servizio sono solo testo.** Le pagine del sito si aprono con un indirizzo composto da Talea, da server,
  progetto e numero: mai con uno ricevuto.
- **Si legge in GraphQL e si scrive in REST.** Una domanda sola basta a mostrare un elenco; per scrivere, gli errori di
  REST dicono con precisione che cosa è successo: se è cambiata, se manca il permesso, se il progetto non lo consente.
- **Le immagini le scarica il motore**, dai server dell'account e con un peso massimo. L'interfaccia le chiede per
  impronta, e non può indicare un indirizzo. Restano su disco un mese. Niente Gravatar.

## Alternatives considered

- **Aprire il sito per tutto**: è ciò che si faceva già, e per provare una modifica bisognava tornare al terminale.
- **`refs/pull/12/head`**: c'è solo su GitHub, e può essere già un altro commit.
- **Un solo linguaggio per leggere e scrivere**: in GraphQL gli errori di GitHub e di GitLab sono frasi, che possono
  cambiare.

## Consequences

- Commenti alle singole righe, etichette, e chiudere una richiesta senza unirla restano per ora sul sito.
- Su GitLab un permesso che manca somiglia a un token scaduto: prima di dirlo si prova a leggere qualcosa.
