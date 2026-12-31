---
title: Un registro tenuto nel repository lo può scrivere chiunque
date: 2026-12-31
severity: critical
status: active
areas: [sicurezza, git]
tags: [repository-non-fidati, hook, chiusura-improvvisa]
links: { related: [decisions/0008-lettura-sicura-dei-repository-non-fidati, decisions/0026-i-conflitti-si-compongono-dalle-versioni-nello-stage] }
---

# Un registro tenuto nel repository lo può scrivere chiunque

## Symptom

Dopo un `git clone` non c'era nulla fuori posto. Bastava aprire il repository in Talea, senza dire di fidarsi, perché
comparisse `.git/hooks/pre-commit`: partiva al primo `git commit` dal terminale.

## Root cause

Per rimettere a posto i file se Talea si chiude mentre li sostituisce, il registro stava accanto a loro, in una cartella
`.talea-moved-…` cercata per nome fra i dati di git **e nel progetto**. Riaprendo il repository Talea faceva ciò che il
registro diceva. Ma una cartella con quel nome può essere un file come gli altri di un clone, o arrivare con un branch.

Tre cose lo rendevano peggiore:

- `RepositoryPath` garantisce che un percorso resti nel repository, e `.git/hooks/pre-commit` ci resta.
- Un clone può contenere una cartella che per `git` è un repository, con `core.worktree` puntato più in alto: allora
  anche "fra i dati di git" scrive chi lo ha preparato, e la cartella di lavoro può essere quella personale di chi apre.
- Su Windows `WorkFile::find` divideva i percorsi solo sulle `/`: con una `\\` si passava attraverso un collegamento.

Il commento nel codice diceva "fra i dati di git poteva già mettere ciò che voleva". Era un'ipotesi, e nessuno l'aveva
provata.

## Fix

- Il registro sta fra i dati di Talea (`talea_git::Journal`), dove un repository non può scrivere. Nel progetto non si
  cerca più nulla per nome.
- `RepositoryPath::is_in_git_folder` riconosce `.git` in ogni forma in cui lo riconosce il disco, e `WorkFile::find`
  risponde `Obstructed`: vale per ogni scrittura.
- Un repository la cui cartella di lavoro non riporta a lui, perché non ha un `.git`, non si apre.

La revisione della correzione ha trovato altre due strade per lo stesso posto, questa volta passando da `git switch`: i
dati di git tenuti fra i file del progetto con un altro nome, e il nome breve di Windows quando `GIT~1` è già di un altro
file. Quei repository non si aprono, e un collegamento al posto di un file che git scrive si mostra prima di ogni
modifica.

E la correzione aveva un difetto suo. I registri di tutti i repository stanno insieme, e chi ne cominciava uno ripuliva
anche quelli degli altri: lavorando in un progetto, dopo due settimane, spariva il testo che un altro aspettava ancora.
Ora ogni repository si occupa solo dei suoi, quando lo si apre.

## How it was found

Lo ha trovato la terza revisione dei conflitti, cercando come ingannare la correzione di un altro difetto. Era su `main`
dal 28 dicembre, e quattro revisioni ci erano passate accanto: guardavano che cosa fa Talea quando l'utente le chiede
qualcosa, non che cosa fa da sola.

## Lesson

**Ciò che Talea fa senza che nessuno lo chieda può dipendere solo da ciò che ha scritto lei, in un posto dove nessun
altro scrive.** Un nome riservato non basta: chi prepara un repository lo conosce, perché il codice è pubblico.
