---
title: Una versione più lenta sembrava uguale, perché era stata misurata in un altro momento
date: 2027-01-02
categories: [process]
tags: [prestazioni, misure, windows]
status: active
links: { related: [lessons/2027-01-02-un-attesa-fissa-non-dice-che-git-ha-finito] }
---

# Una versione più lenta sembrava uguale, perché era stata misurata in un altro momento

## Symptom

Un file passava in stage in 285 ms, contro i 253 della fase prima. Misurate una dopo l'altra, la versione vecchia e la
nuova davano tempi simili: la differenza sembrava dovuta al PC, che a tratti era occupato.

## Root cause

La differenza c'era, venti millisecondi, ma fra un momento e l'altro lo stesso comando cambiava anche del doppio. Veniva
da una cautela: prima di mettere in stage un file si consegna a `git` più di quanto stia in una pipe, e su Windows `git`
legge quei 256 KB una lettera alla volta.

## How to recognize it in the future

Un tempo peggiore di poco, e una spiegazione comoda come "il PC era occupato" che nessuno ha misurato.

## Fix

- Le due versioni si alternano nello stesso momento, scambiando ogni volta chi comincia. Si conta in quante coppie una è
  più lenta: 30 su 40, mentre le mediane da sole non lo dicevano.
- Insieme si misura qualcosa che la modifica non tocca: se anche lì una versione sembra più lenta, il confronto non vale.
- Un giro si scarta solo in base a quanto ci mette `git` da solo, mai in base al risultato di Talea: se no restano
  solo i giri fortunati.
- I KB consegnati ora sono 96, che in una pipe di Windows non stanno comunque.
