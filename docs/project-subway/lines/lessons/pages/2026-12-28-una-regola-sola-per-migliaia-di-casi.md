---
title: Una regola sola, provata su migliaia di casi, trova ciò che le revisioni non vedono
date: 2026-12-28
categories: [process]
tags: [prove, perdita-di-dati]
status: active
links: { related: [decisions/0019-un-pull-toglie-solo-cio-che-intralcia, lessons/2026-12-26-le-correzioni-vanno-riviste, lessons/2026-12-28-l-eccezione-di-una-prova-nasconde-un-difetto] }
---

# Una regola sola, provata su migliaia di casi, trova ciò che le revisioni non vedono

## Symptom

Dopo cinque revisioni indipendenti e centinaia di prove scritte a mano, il pull con lavoro non ancora in un commit
perdeva ancora qualcosa: una rinomina in stage, una cartella al posto di un file, una riga salvata durante un Annulla.

## Root cause

Una prova scritta a mano controlla il risultato che chi la scrive ha già immaginato. I difetti rimasti stavano negli
incroci: un tipo di modifica, un tipo di arrivo, un tipo di storia, un guasto in un certo istante.

## How to recognize it in the future

Un'operazione con tre o più dimensioni indipendenti, e una regola che deve valere sempre, qualunque sia il risultato.

## Fix

- **Si controlla la regola, non il risultato.** Ogni parola scritta è unica, e si sa di chi è: dopo ogni passo deve
  trovarsi da qualche parte. Il risultato giusto di ogni caso non serve conoscerlo.
- **I casi si generano.** Tutte le combinazioni, sequenze casuali ripetibili da un numero, e lo stesso lavoro interrotto
  a ognuno dei suoi passi.
- **I guasti nascono dentro il prodotto** (`talea-git/src/faults.rs`), non attorno: si sa a quale passo accadono, e il
  passo dopo è un altro caso.

Tre errori da non ripetere, tutti della prova e non del prodotto:

- Un guasto può colpire le letture che fa la prova stessa: il conto dei passi deve contare solo quelli di Talea.
- Una regola troppo severa segnala come persa una riga a cui l'utente ha rinunciato scegliendo l'altra versione. Va
  scritto che cosa accetta di perdere chi sceglie, prima di guardare i risultati.
- Simulare una chiusura con un `panic` fa partire i distruttori, che una chiusura vera non fa partire: i file temporanei
  sparivano, e il caso peggiore non si vedeva.
