---
title: Chiavi SSH
proposed_date: 2026-12-31
target_date:
done_date:
priority: high
owner: Andrea
tags: [v1]
status: planned
links: { related: [roadmap/2026-12-25-fase-3-remoti, decisions/0022-un-codice-da-confermare-e-i-token-nel-portachiavi] }
---

# Chiavi SSH

## What

Vedere le chiavi SSH di questo PC, crearne una nuova quando manca, è scaduta o il server non la accetta più, e avere la
chiave pubblica sempre a portata, pronta da caricare su GitHub, GitLab o un altro servizio.

## Why

Chiesto dall'utente il 31 dicembre 2026. Senza una chiave valida un clone con un indirizzo `git@…` non riesce, e chi non
ha mai usato `ssh-keygen` non sa da dove cominciare.

## Acceptance criteria

- [ ] Su un PC senza chiavi se ne crea una, la si carica e si clona, senza usare il terminale
- [ ] La chiave pubblica si vede e si copia con un clic, con il collegamento alla pagina giusta di ogni servizio
- [ ] Quando un server rifiuta la chiave, l'errore porta lì
- [ ] La chiave privata non esce mai dal PC: né in un messaggio, né in un log, né verso l'interfaccia

## Notes / open questions

- Viene subito dopo i conflitti e prima dei submodule. Come le altre comincia solo con il suo piano approvato.
- Una chiave SSH non scade da sé: la scadenza la decide il servizio, come GitLab, o chi firma un certificato.
- Con un account collegato la chiave si potrebbe caricare da qui. Servirebbe un permesso in più, da chiedere allora.
- Revisione obbligatoria con `paranoid-security-auditor`.
