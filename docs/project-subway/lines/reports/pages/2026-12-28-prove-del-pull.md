---
title: Le prove contro la perdita di lavoro nel pull
opened_date: 2026-12-27
closed_date: 2026-12-28
area: backend
tag: [pull, prove, perdita-di-dati]
status: risolta
segnalata_da: Andrea
links: { related: [decisions/0019-un-pull-toglie-solo-cio-che-intralcia, decisions/0016-operazioni-in-pausa-lette-dal-repository, features/2026-12-28-remoti, lessons/2026-12-28-una-regola-sola-per-migliaia-di-casi, lessons/2026-12-28-l-eccezione-di-una-prova-nasconde-un-difetto, lessons/2026-12-26-le-correzioni-vanno-riviste] }
---

# Le prove contro la perdita di lavoro nel pull

L'utente ha chiesto prove estese sul caso più frequente in un team: più persone sullo stesso branch, e del lavoro non
ancora in un commit quando arriva il momento del pull. Questo è il resoconto: quante sono, quante sono fallite, che cosa
è stato corretto.

## La regola

Dopo ogni operazione ogni riga scritta da qualcuno si ritrova nella cartella, in stage, in un commit o in uno stash che
Talea mostra. E fra le modifiche dell'utente non compare mai qualcosa che toglie il lavoro di un collega. Ogni riga
scritta nelle prove è unica: se una sparisce si sa quale, e una prova che fallisce si ripete identica.

<!-- NUMERI -->
