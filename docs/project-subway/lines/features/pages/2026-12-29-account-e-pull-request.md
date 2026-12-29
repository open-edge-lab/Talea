---
title: "Account, pull request e immagini profilo"
date: 2026-12-29
deprecated_date:
removed_date:
area: [backend, frontend]
owner: Andrea
tags: [github, gitlab, pull-request, account, credenziali]
status: experimental
links: { implements: [roadmap/2026-12-25-fase-3-remoti], decided_by: [decisions/0022-un-codice-da-confermare-e-i-token-nel-portachiavi, decisions/0023-una-richiesta-vale-per-cio-che-si-e-visto], related: [features/2026-12-28-remoti] }
---

# Account, pull request e immagini profilo

## What it does

- **Account** di GitHub e GitLab, con un codice da confermare sul sito o con un token personale. Git lo usa se non ha
  già una password.
- **Clone** scegliendo fra i propri progetti.
- **Pull request** e merge request aperte, con revisioni, controlli, file e differenze. Con un clic si prova il branch,
  anche se arriva da un fork.
- **Crearne una** dal branch corrente, anche come bozza; approvare, commentare, chiedere modifiche; unirla sul servizio.
  Se intanto è cambiata il pannello lo dice, e aspetta che si guardi com'è adesso.
- **Immagini profilo** accanto a chi scrive i commit, nelle richieste e per l'account collegato. Chi non ne ha una resta
  con le iniziali.

## Where it lives

| Aspect | Location |
|---|---|
| Operazioni | `crates/talea-app/src/operations/` (`account.*`, `project.list`, `change_request.*`, `picture.*`, `page.open`) |
| Servizi | `crates/talea-hosting/src/`: `github/` e `gitlab/`, con le domande in GraphQL accanto |
| Accesso, portachiavi, rinnovo, immagini | `crates/talea-app/src/accounts/` |
| Richieste viste da un repository | `crates/talea-app/src/requests/` |
| Interfaccia | `ui/src/accounts/`, `ui/src/requests/`, `ui/src/cloning/` |
| Servizi finti | `crates/talea-testkit/src/hosting/`; come programma a sé `cargo run -p talea-testkit --example services` |
| Tests | `crates/talea-hosting/tests/services/`, `crates/talea-app/src/operations/tests/{accounts,requests,pictures}*`, `e2e/tests/shared-requests.spec.ts` |

## How to use

- Il pulsante in alto a destra collega un account. Le richieste stanno sopra i branch, nel pannello a sinistra.
- Prototipo: `docs/prototypes/accounts/index.html`.
- Per provare Talea contro i servizi finti: `TALEA_TEST_SERVICES="<indirizzo github>,<indirizzo gitlab>"`, che vale solo
  per i programmi di prova. Allora portachiavi e browser sono finti anche loro.

## Constraints / limits

- Un account per server.
- Commenti alle singole righe, etichette, e chiudere una richiesta senza unirla: sul sito.
- GitHub Enterprise su un server proprio: dopo la v1.
- Il portachiavi di macOS non è ancora stato provato.
