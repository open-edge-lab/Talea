---
title: 0020-un-push-non-forza-mai-da-solo
date: 2026-12-28
deciders: [Andrea]
tags: [git, push, perdita-di-dati]
status: accepted
links: { related: [decisions/0003-ogni-funzione-e-una-operazione, decisions/0018-la-rete-ha-un-turno-suo, decisions/0019-un-pull-toglie-solo-cio-che-intralcia, roadmap/2026-12-25-fase-3-remoti, lessons/2026-12-28-le-parole-di-un-server-non-sono-un-argomento, lessons/2026-12-28-nascondendo-la-password-si-nasconde-il-server, decisions/0023-una-richiesta-vale-per-cio-che-si-e-visto, decisions/0024-i-branch-di-un-remoto-hanno-il-nome-che-dice-lui], enables: [features/2026-12-28-remoti] }
---

# 0020 — Un push non forza mai da solo

## Context

È l'unica modifica che Annulla non può riprendere: un attimo dopo i commit possono essere sul computer di altri. E
sovrascrivere un branch remoto toglie il lavoro degli altri, non il proprio.

## Decision

- **`push.branch` aggiunge e basta.** Se nel remoto c'è qualcosa che qui manca non invia nulla, scarica quel branch e
  mostra quei commit. L'interfaccia propone "Pull, poi Push".
- **Sovrascrivere è un'altra operazione** (`push.overwrite`), distruttiva. Mostra i commit che sparirebbero, e porta con
  sé quello che l'utente ha visto (`--force-with-lease=<branch>:<commit>`): se intanto ne è arrivato un altro si ferma.
  Lo stesso vale per eliminare un branch o un tag. `--force` non compare in nessun punto del codice.
- **Chi ha solo corretto i propri commit si riconosce**: quelli che mancano li ha scritti tutti l'utente, e il branch li
  ha già contenuti. Solo allora Talea propone di sovrascrivere, al posto del pull.
- **La destinazione non è mai una sorpresa.** Vale quella configurata, o il branch seguito se ha lo stesso nome.
  Altrimenti si chiede, e si ricorda la risposta. Chi ha preparato il repository può aver aggiunto un secondo indirizzo
  (`url`, `pushurl`), o fatto seguire al branch un altro remoto, che magari si chiama quasi come quello vero. Quando gli
  indirizzi sono diversi, e la prima volta se i remoti sono più di uno, Talea li mostra tutti prima di collegarsi e
  aspetta (`remote.confirm`), anche se l'utente ha appena scelto dove pubblicare: lì si vedono solo dei nomi, e quello
  proposto lo dice la configurazione. Averne ricevuto qualcosa, o averne eliminato un branch, non vuol dire sapere dove
  si invia: conta un invio riuscito. Che due indirizzi
  siano uguali lo dicono quelli veri, non come si mostrano senza password.
- **Com'è andata lo dicono i segni di `--porcelain`**, non il testo, che cambia con la lingua e può contenere ciò che
  scrive il server. Un hook che rifiuta qui e un server che rifiuta là sono due risposte diverse.
- **I tag partono solo se lo si chiede**, e un tag già presente nel remoto con lo stesso nome non si sostituisce.

## Alternatives considered

- **`--force-with-lease` senza dire quale commit**: si fida dell'ultimo scaricamento, che il controllo automatico rifà
  ogni 5 minuti. Coprirebbe commit che nessuno ha guardato.
- **`push.default` di `git` senza chiedere**: con un branch seguito che ha un altro nome invia altrove, o si rifiuta con
  una frase che non aiuta.

## Consequences

- Dopo un `commit --amend` già inviato servono due gesti invece di uno.
- Interrompendo un push non si può sapere se il server ha già accettato: Talea lo dice.
