---
title: 0022-un-codice-da-confermare-e-i-token-nel-portachiavi
date: 2026-12-29
deciders: [Andrea]
tags: [github, gitlab, credenziali, sicurezza]
status: accepted
links: { related: [decisions/0004-servizio-solo-locale-in-https, decisions/0006-mcp-via-stdio-con-livelli-di-accesso, decisions/0018-la-rete-ha-un-turno-suo, roadmap/2026-12-25-fase-3-remoti, decisions/0023-una-richiesta-vale-per-cio-che-si-e-visto, lessons/2026-12-29-git-non-tiene-un-account-in-una-cartella, roadmap/2026-12-31-chiavi-ssh], enables: [features/2026-12-29-account-e-pull-request] }
---

# 0022 — Un codice da confermare sul sito, e i token solo nel portachiavi

## Context

Per vedere le pull request e i progetti dell'utente serve un permesso di GitHub e di GitLab. Talea è open source e gira
su tanti computer: un segreto scritto nel programma non sarebbe un segreto. Può girare anche come servizio, senza una
finestra in cui aprire la pagina di accesso.

La decisione 0018 diceva che Talea non conserva credenziali sue. Un permesso ottenuto da Talea non lo conosce però
nessun altro: da qualche parte deve stare.

## Decision

- **Si accede con un codice** (device flow di OAuth): Talea lo mostra, l'utente lo scrive nella pagina del servizio e
  conferma. Non serve nessun segreto, nemmeno per rinnovare l'accesso.
- **Dove il codice non basta c'è un token personale**: server GitLab aziendali, dove Talea non è registrata, e
  organizzazioni di GitHub che non l'hanno approvata.
- **I token stanno solo nel portachiavi del sistema**, e si rileggono ogni volta. Se il portachiavi non c'è restano in
  memoria finché Talea è aperta, e l'utente lo legge accanto all'account. Mai in un file, in un argomento, in un
  indirizzo o in un log. Nelle preferenze c'è solo quali account ci sono.
- **Un rinnovo alla volta**, anche fra due Talea aperte insieme: quello di GitHub si può usare una volta sola, e
  chiederlo due volte farebbe perdere l'accesso.
- **Un token va solo al server per cui è stato dato**, confrontato per intero: protocollo, nome, porta e percorso. I
  rinvii a un altro indirizzo non si seguono.
- **Dove il servizio è solo una cartella di un server**, come `https://example.com/gitlab`, il token non passa da `git`:
  lo stesso server può ospitare le pagine di altri, e `git` non saprebbe distinguerle. Lì risponde l'utente, o un suo
  portachiavi. L'account serve ancora per tutto il resto.
- **Per chi usa `git` non cambia nulla**: prima risponde chi conosce già una password, poi l'account collegato, dallo
  stesso canale privato (decisione 0018). Ma dove c'è un account `git` chiede solo a Talea, ed è lei che si rivolge agli
  altri portachiavi, senza lasciar aprire loro delle finestre. Dopo un accesso riuscito `git` racconta infatti la
  password a tutti quelli che conosce: il token finirebbe nei portachiavi degli altri programmi, e uno che ricorda solo
  il nome del server lo darebbe anche a un'altra cartella dello stesso.
- **Nel portachiavi c'è un posto per ogni persona**, con il suo nome e l'indirizzo del server: cambiando account il
  token di prima non può essere scambiato per il nuovo.
- **Si parla con i due servizi da un crate a parte**, `talea-hosting`: chi scrive un'operazione non sa con quale dei due
  lavora. Certificati e proxy sono quelli del sistema.
- **Le librerie si sono scelte pesandole**: `hyper` con `rustls` e i certificati del sistema, e `keyring` nella serie 3,
  aggiungono 0,7 MB. La coppia più diffusa ne aggiungeva 2,2.
- **Un account per server**, per ora.

## Alternatives considered

- **Una pagina su `127.0.0.1` che riceve il permesso**: chiede una porta fissa, e non funziona se Talea gira su un altro
  computer. Resta la strada di riserva, se GitLab non concedesse il rinnovo con il codice.
- **Solo token personali**: ognuno dovrebbe crearne uno a mano, scegliere i permessi e ricordarsi di rinnovarlo.
- **Prendere il token da Git Credential Manager**: vale per git, non per ciò che serve qui, e l'utente non lo ha dato a
  Talea per questo.
- **Un file cifrato di Talea**: la chiave starebbe accanto al file.

- **Dare a `git` il token anche per una cartella**, con `credential.useHttpPath`, un controllo sui percorsi e un
  indirizzo fisso per Git LFS: chiude le strade che si conoscono, e ogni pezzo regge solo insieme agli altri.

## Consequences

- Servono due app registrate, una per servizio. Il loro identificativo è pubblico, e sta nel codice.
- Collegare un account è riservato all'utente: un LLM non lo può chiedere (decisione 0006).
- Scollegando si dimentica il token. Il permesso si toglie dal sito: senza un segreto, GitHub non lascia farlo a Talea.
