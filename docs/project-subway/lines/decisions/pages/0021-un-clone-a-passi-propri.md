---
title: 0021-un-clone-a-passi-propri
date: 2026-12-28
deciders: [Andrea]
tags: [git, clone, sicurezza]
status: accepted
links: { related: [decisions/0008-lettura-sicura-dei-repository-non-fidati, decisions/0014-modifiche-come-dal-terminale-dopo-la-fiducia, decisions/0018-la-rete-ha-un-turno-suo, roadmap/2026-12-25-fase-3-remoti, roadmap/2026-12-30-submodule], enables: [features/2026-12-28-remoti] }
---

# 0021 — Un clone fatto a passi, invece di `git clone`

## Context

`git clone` crea la cartella, scarica e scrive i file in un comando solo. Se lo si interrompe la cartella resta; se un
filtro non riesce si perde anche ciò che si è scaricato; e gli hook appena arrivati possono partire prima che qualcuno
li veda.

## Decision

Talea fa gli stessi passi uno alla volta: `git init`, il remoto, lo scaricamento, il branch da cui cominciare, e per
ultimi i file, con `git switch`.

- **Finché scarica, interrompere non lascia nulla.** Si toglie solo ciò che ha scritto Talea: una cartella che c'era
  già, e doveva essere vuota, resta.
- **Una volta arrivata la storia, il repository resta**, anche se i file non si possono scrivere tutti: disco pieno, un
  nome che Windows non accetta, il server di Git LFS che non risponde. Quelli mancanti risultano eliminati, e scartando
  quelle modifiche si riprova. Il motivo si legge subito.
- **Gli hook che arrivano restano spenti** finché l'utente non li vede: può essercene uno se l'utente ha impostato
  `core.hooksPath` su una cartella del repository. Quelli del suo modello (`init.templateDir`) sono già suoi, e non si
  chiede.
- **Si scarica tutto**, tag compresi. Talea non propone cloni parziali o con poca storia, ma usa quelli che trova.
- **Prima di cominciare si controlla la versione di `git`**: con una che ha falle note nel clone Talea avvisa, e poi
  decide l'utente. Con le distribuzioni che correggono senza cambiare numero può essere un falso allarme.
- **Un clone alla volta**, da seguire anche tornando alla schermata iniziale.

## Alternatives considered

- **`git clone` e poi rimediare**: per togliere la cartella bisognerebbe indovinare che cosa c'era prima.
- **`git clone --no-checkout`**: risolve i filtri, non l'interruzione né la cartella che esisteva già.

## Consequences

- `git ls-remote` non dice con che branch comincia un remoto ancora vuoto, `git clone` sì: solo in quel caso se ne fa
  uno piccolo a parte.
- Un'opzione nuova di `git clone` non arriva da sola.
