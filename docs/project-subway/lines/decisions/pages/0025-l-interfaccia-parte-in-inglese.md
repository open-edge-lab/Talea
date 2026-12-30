---
title: 0025-l-interfaccia-parte-in-inglese
date: 2026-12-31
deciders: [Andrea]
tags: [ui]
status: accepted
links: { related: [roadmap/2026-12-25-fase-4-conflitti] }
---

# 0025 — L'interfaccia parte in inglese, e la lingua si sceglie nelle impostazioni

## Context

Talea seguiva la lingua del PC, e non c'era un posto dove cambiarla. I testi stavano già in file di traduzione, uno per
lingua e per zona.

## Decision

- Talea parte in inglese per tutti, anche su un PC in italiano.
- La lingua si sceglie nelle impostazioni, insieme al tema: inglese o italiano. Cambia subito, senza riavviare.
- La scelta è di quella finestra o di quel browser, come le altre preferenze dell'interfaccia.
- Un testo scritto fuori da `ui/src/i18n/` ferma `npm run check`: fra i tag lo trova `noJsxLiterals`, negli attributi
  `ui/untranslated-attributes.grit`.

## Alternatives considered

- **Seguire ancora la lingua del PC**, con la possibilità di cambiarla: chi segue una guida o chiede aiuto vedrebbe nomi
  diversi da quelli che legge, senza sapere perché.
- **Ricordare la scelta nel motore**, la stessa per finestra e browser: la pagina si disegnerebbe in inglese, e poi
  cambierebbe.
- **File JSON** invece che TypeScript: servirebbe una libreria per i plurali e i testi con dei valori, e una voce
  dimenticata si scoprirebbe solo aprendo la pagina.

## Consequences

- Le prove Playwright leggono testi in italiano: scelgono la lingua prima di aprire la pagina
  (`e2e/support/language.ts`).
- Il comando `talea` nel terminale parla inglese, come prima.
