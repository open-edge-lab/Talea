---
title: Una prova cadeva solo con il PC occupato, e l'errore non parlava di tempo
date: 2027-01-02
categories: [process]
tags: [prove, windows, linux, concorrenza]
status: active
links: { related: [lessons/2027-01-02-due-versioni-si-misurano-a-coppie, lessons/2026-12-28-una-regola-sola-per-migliaia-di-casi] }
---

# Una prova cadeva solo con il PC occupato, e l'errore non parlava di tempo

## Symptom

In una notte di prove ne sono cadute tre, ognuna una volta sola. Una diceva `missing field stash`, come se le modifiche
messe da parte fossero sparite; un'altra che `git --exec-path` non aveva risposto in trenta secondi. Rilanciate
passavano sempre.

## Root cause

Sono cadute quasi negli stessi minuti in cui Windows cercava aggiornamenti, e sembrava la spiegazione. Misurando non lo
era: durante la ricerca una chiamata a `git` durava 100 ms invece di 50, mentre un altro progetto si compilava 1.300. A
bassa priorità, come gira la suite, se un altro programma prende tutto il processore può aspettare quaranta secondi.

La prova chiudeva Talea a metà di un rebase, e poi lasciava a `git` un secondo per finire. Se non bastava, il rebase era
ancora in corso e Talea non proponeva ancora di riprendere le modifiche: giustamente.

Lo stesso errore era in uno script che misura i tempi: dopo "Annulla" aspettava un secondo e mezzo, e poi cercava nel menu
"Unisci topic". Ma l'unione non era ancora annullata, e la voce giustamente non c'era.

## How to recognize it in the future

Un `sleep` in una prova, dopo aver lasciato solo un altro programma. L'errore arriva più avanti, e parla d'altro.

## Fix

- Che `git` abbia finito lo si chiede al sistema (`TestRepository::wait_for_git`). Windows non lascia aprire con il
  permesso di eliminarla una cartella in cui un programma sta lavorando; Linux dice in `/proc/<pid>/cwd` dove si trova
  ogni programma.
- La causa si prova, non si suppone: con `git` rallentato apposta l'attesa vecchia falliva sei volte su sei con lo stesso
  errore, la nuova mai.
- Durante le prove anche la ricerca di `git` ha tre minuti di tempo, come gli altri comandi.
