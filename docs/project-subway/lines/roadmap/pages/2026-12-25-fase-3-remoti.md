---
title: Fase 3 — Remoti
proposed_date: 2026-12-25
target_date:
done_date:
priority: high
owner: Andrea
tags: [v1]
status: in-progress
links: { related: [decisions/0018-la-rete-ha-un-turno-suo, decisions/0019-un-pull-toglie-solo-cio-che-intralcia, decisions/0020-un-push-non-forza-mai-da-solo, decisions/0021-un-clone-a-passi-propri, features/2026-12-28-remoti, decisions/0022-un-codice-da-confermare-e-i-token-nel-portachiavi, decisions/0023-una-richiesta-vale-per-cio-che-si-e-visto, roadmap/2026-12-31-chiavi-ssh], implemented_by: [features/2026-12-28-remoti, features/2026-12-29-account-e-pull-request] }
---

# Fase 3 — Remoti

## What

Clone, fetch, pull e push con avanzamento, login GitHub e GitLab, pull request e merge request.

Dal 27 dicembre 2026 è divisa in due, su approvazione dell'utente:

1. **Clone, fetch, pull e push**, con le credenziali che `git` usa già. È la versione 0.3.0.
2. **Login, pull request e merge request, immagini profilo.** Ha un piano proprio, approvato il 29 dicembre 2026, e
   servono due app OAuth. È la versione 0.4.0. Comprende due cose rimaste dalla prima parte: un pull più veloce quando
   tocca le modifiche dell'utente, e il cestino per ciò che un filtro toglie dai file.

Immagini profilo degli account, chieste dall'utente il 2026-12-25: accanto all'autore di un commit, di
una pull request o merge request e per l'account collegato.

## Why

Collega Talea ai servizi su cui stanno i repository.

## Acceptance criteria

- [ ] Ciclo completo su un progetto di prova GitHub e uno GitLab
- [x] Token solo nel portachiavi di sistema, mai in URL, argomenti o log
- [x] Clone, fetch, pull e push funzionano nella finestra e nel browser, senza registrare nessuna app
- [x] Una password non finisce mai in un indirizzo registrato, in un argomento o nel log
- [x] Un pull con lavoro non ancora in un commit non perde mai una riga, né dell'utente né dei colleghi. Va provato in
      modo esteso: tutte le combinazioni, colleghi simulati, interruzioni a ogni passo (chiesto il 2026-12-27). Come è
      andata è in [un resoconto](../../reports/pages/2026-12-28-prove-del-pull.md)
- [x] Chi ha un'immagine profilo sull'account collegato si riconosce da quella; gli altri dalle iniziali

## Notes / open questions

Prima di iniziare servono due app OAuth registrate dall'utente, una su GitHub e una su GitLab. Dal
5 gennaio 2027 le nuove app OAuth di GitHub avranno solo token a scadenza.

Prima di offrire il clone va aggiornato l'elenco delle versioni di Git sicure per farlo: a luglio 2025
sono state corrette altre vulnerabilità (CVE-2025-48384, 48385 e 48386), dalla 2.43.7 alla 2.50.1
secondo il ramo.

Prove dal terminale del 27 dicembre 2026, con Git 2.37.2 e 2.56.1, sul lavoro non committato durante un pull:

- `git pull` sovrascrive in silenzio un file ignorato, se ne arriva uno con lo stesso nome.
- `git stash`, `git pull`, `git stash pop` dimentica la versione in stage di un file che ne ha anche una più recente.
  Lo stesso fa `git pull --autostash`, che con dei conflitti sulle modifiche messe da parte risponde comunque 0.
- Se la storia del branch remoto è stata riscritta, l'unione riporta i commit che erano stati tolti.
- Un server che cade a metà non cambia né i riferimenti né i file. Un clone interrotto da fuori lascia invece la
  cartella con dentro `.git`: va tolta da chi lo ha avviato.

A novembre 2026 Git ha corretto altre sei vulnerabilità, due nel clone (CVE-2026-111760 e CVE-2026-113408). Le
versioni sicure sono 2.50.2, 2.51.3, 2.52.1, 2.53.1, 2.54.1, 2.55.1 e 2.56.1.

Con clone, fetch e push entrano nel log dei comandi gli indirizzi dei remoti e le risposte dei loro server: va rivisto
che cosa nasconde `talea-git/src/runner/readable.rs`, per esempio i token fra i parametri di un indirizzo.

Immagini profilo:

- Le scarica il motore, non la pagina: la CSP ammette solo immagini del servizio stesso.
- Solo dai server degli account collegati, con una copia su disco per non richiederle ogni volta.
- Quale account ha scritto un commit lo dice il servizio collegato. Niente servizi terzi come
  Gravatar, che riceverebbero un'impronta degli indirizzi email.
