---
title: 0010-differenze-senza-editor
date: 2026-12-25
deciders: [Andrea]
tags: [ui, prestazioni]
status: accepted
links: { related: [roadmap/2026-12-25-fase-1-lettura, roadmap/2026-12-25-fase-4-conflitti, decisions/0008-lettura-sicura-dei-repository-non-fidati, decisions/0026-i-conflitti-si-compongono-dalle-versioni-nello-stage], enables: [features/2026-12-25-storia-riferimenti-e-differenze] }
---

# 0010 — Le differenze si mostrano senza un editor

## Context

Il piano di base prevedeva CodeMirror per differenze e conflitti. Per leggere una differenza però un
editor non serve, e il suo nucleo pesa 79 KB compressi contro gli 8 del solo colorante.

## Decision

- Le differenze le calcola `git`, chiedendo il file intero invece di poche righe attorno: costa
  quasi lo stesso (77 ms contro 72). Le parti uguali restano ripiegate e si aprono senza nuove
  richieste.
- L'interfaccia aggiunge le parole cambiate e i colori del linguaggio, con gli analizzatori Lezer
  scaricati uno per linguaggio, solo quando servono.
- Il testo compare subito, i colori seguono. Li calcola un altro thread, che dopo cinque secondi
  rinuncia: un file di 40 KB preparato apposta bloccava la pagina per dieci secondi.
- CodeMirror passa alla Fase 4, per risolvere i conflitti.

## Alternatives considered

- **CodeMirror da subito**: dieci volte il peso per funzioni che in lettura non si usano.
- **Calcolare le differenze in Rust**: risultati diversi da quelli di `git` nel terminale.
- **Colorare nel motore**: l'eseguibile crescerebbe per ogni linguaggio, anche se mai usato.

## Consequences

- Una differenza oltre 4 MB non viene mostrata. Oltre 600.000 caratteri mancano i colori.
- Per C# non esiste un analizzatore Lezer autonomo: quello usato porta con sé parti di un editor,
  119 KB compressi che arrivano solo aprendo un file C#.
- I linguaggi senza analizzatore, come shell, SQL e Ruby, restano senza colori.
