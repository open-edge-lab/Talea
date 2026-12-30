---
title: Quindici correzioni provate una per una hanno creato sette problemi nuovi
date: 2026-12-26
categories: [process]
tags: [revisione, prove]
status: active
links: { related: [decisions/0015-annulla-con-copie-esatte, lessons/2026-12-26-un-operazione-fallita-non-e-sola, lessons/2026-12-26-una-rinomina-di-sole-maiuscole-e-un-file-solo, lessons/2026-12-27-riprendendo-uno-stash-git-riscrive-auto-merge, lessons/2026-12-28-una-regola-sola-per-migliaia-di-casi, reports/2026-12-28-prove-del-pull, lessons/2026-12-29-una-copia-dello-stage-non-vede-un-file-appena-salvato, lessons/2026-12-30-impedire-e-meglio-che-riconoscere] }
---

# Quindici correzioni provate una per una hanno creato sette problemi nuovi

## Symptom

La revisione della Fase 2 trova quindici modi di perdere lavoro. Si correggono tutti, ognuno con la sua prova, e oltre
500 prove passano con due versioni di `git`. La revisione delle correzioni ne trova altri ventinove: sette funzionavano
prima di correggere. Corretti anche quelli, un terzo giro ne trova diciassette, dieci dei quali nuovi; un quarto ne
trova quattro, e il più grave nasce da una comodità aggiunta per un difetto minore. Il quinto ne trova cinque, uno solo
dei quali nuovo: un limite di venti file messo per prudenza. Il sesto quattro, tutti minori.

Il 28 dicembre 2026 è successo di nuovo. Chiusi i quattordici difetti di una revisione sulle operazioni in pausa, il
giro dopo ne trova altri sette, cinque dei quali fanno perdere del lavoro: uno lo ha creato una riga aggiunta per un
caso minore, e tre erano difetti chiusi a metà. Lo stesso per la rete: la correzione più importante, mostrare dove si
invia, si poteva aggirare scrivendo l'indirizzo in un altro modo.

E il giorno dopo, con del codice reso solo più veloce. Passava tutte le prove con due versioni di `git`, e con i fine
riga di Windows faceva sembrare cambiato ogni file intero. Le prove non potevano vederlo: il banco su cui girano li ha
spenti (`core.autocrlf=false`), perché disturbavano.

## Root cause

1. Ogni correzione era stata provata sul caso da cui nasceva, non su ciò che dava per scontato. "È in stage, quindi lo
   ha messo git" chiudeva un caso e ne apriva altri tre.
2. La stessa domanda, chi ha scritto questo file, aveva una risposta diversa in cinque punti del codice.
3. Chi corregge scrive anche le prove, e ripete nelle prove le stesse supposizioni.
4. Ciò che il banco delle prove spegne per non essere disturbato non lo prova nessuno.
5. Le regole generose, come "non c'è nulla da perdere" o "questo passo non serve più", sbagliavano dove la fonte tace:
   file nascosti a `git`, submodule, filtri che non si ripetono, due antenati comuni.

## How to recognize it in the future

Una correzione che introduce un criterio nuovo, o un commento che comincia con "se è così, allora è stato…". Una regola
che permette di togliere, sovrascrivere o dimenticare qualcosa.

## Fix

- Le correzioni estese si fanno rivedere come codice nuovo, da chi non le ha scritte e può inventare i propri casi.
- Un criterio vive in un posto solo, con un nome, e lì si discute.
- Per ogni impostazione che il banco spegne c'è almeno una prova che la riaccende.
- I casi della revisione diventano prove permanenti con l'esito esatto, e non un generico "non si perde nulla".
- Per una regola generosa si elenca prima che cosa la fonte non dice. Se il dubbio resta, si rifiuta.
- Un comando fallito si ripara nell'ordine inverso a quello in cui si è lavorato, e mai con un secondo tentativo sopra a
  un primo rimasto a metà.
- Un difetto minore non vale una regola che può far perdere qualcosa: si scrive fra i limiti.
- Si ripete il giro finché la revisione non trova più nulla di grave, e ogni volta solo su ciò che è cambiato.
