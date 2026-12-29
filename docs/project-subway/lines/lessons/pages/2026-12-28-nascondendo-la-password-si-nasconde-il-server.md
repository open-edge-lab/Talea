---
title: Nascondendo la password di un indirizzo si può mostrare un server che non è quello vero
date: 2026-12-28
categories: [software]
tags: [git, sicurezza, rete]
status: active
links: { related: [decisions/0018-la-rete-ha-un-turno-suo, decisions/0020-un-push-non-forza-mai-da-solo, lessons/2026-12-28-le-parole-di-un-server-non-sono-un-argomento, lessons/2026-12-29-git-non-tiene-un-account-in-una-cartella] }
---

# Nascondendo la password di un indirizzo si può mostrare un server che non è quello vero

## Symptom

Nessuno: lo ha trovato una revisione. Prima di un invio inatteso Talea chiede "Controlla dove invii", e mostrava
`ssh://***@github.com/team/app.git`. I commit andavano a un altro server.

## Root cause

Due programmi leggono lo stesso testo con regole diverse. Per `ssh` e `git` `git` decodifica prima tutto l'indirizzo
(`%2F` è una barra, e il server finisce lì), poi toglie le parentesi quadre ovunque siano, e solo allora cerca il
server. Talea cercava prima la chiocciola, credeva che ciò che la precede fosse una password e lo nascondeva: ma lì
c'era il server vero. Per `https` le regole sono altre ancora, quelle dei browser.

Lo stesso difetto si nascondeva in altri tre punti: un indirizzo vuoto, che cancella i precedenti solo da `git` 2.46;
una cartella ammessa che con un file `commondir` porta altrove; una domanda di `ssh`, che contiene il nome utente scelto
da chi ha scritto l'indirizzo.

La correzione stessa è stata aggirata due volte. Prima si guardava solo fino alla prima barra, e `git` cerca `@[` anche
nel percorso. Poi restava una domanda, "dove pubblicare", che mostrava il nome del remoto e non il suo indirizzo.

## How to recognize it in the future

Un controllo di sicurezza che interpreta un testo destinato a un altro programma: un indirizzo, un percorso, una frase.
E un testo a cui si toglie qualcosa prima di mostrarlo a chi deve decidere.

## Fix

- Le regole si copiano da chi userà il testo, funzione per funzione (`parse_connect_url`, `host_end`, `enter_repo`), e
  la prova parte da un indirizzo che lo inganna davvero.
- Se una parte non è chiara non si interpreta: si mostra intera, e si chiede (`has_clear_server`).
- Due valori si confrontano com'erano, non come si mostrano.
- Una frase si riconosce solo se è identica dall'inizio alla fine.
