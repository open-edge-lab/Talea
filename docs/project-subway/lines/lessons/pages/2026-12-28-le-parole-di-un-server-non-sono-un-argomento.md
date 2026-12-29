---
title: Un valore vuoto non spegne sempre un programma, e le parole di un server non sono un argomento
date: 2026-12-28
categories: [software]
tags: [git, sicurezza, rete]
status: active
links: { related: [decisions/0008-lettura-sicura-dei-repository-non-fidati, decisions/0018-la-rete-ha-un-turno-suo, decisions/0020-un-push-non-forza-mai-da-solo, lessons/2026-12-28-nascondendo-la-password-si-nasconde-il-server, lessons/2026-12-29-git-non-tiene-un-account-in-una-cartella] }
---

# Un valore vuoto non spegne sempre un programma, e le parole di un server non sono un argomento

## Symptom

Nessuno: lo ha trovato una revisione. Clonare o scaricare da un repository preparato apposta avviava un programma senza
che comparisse nella domanda sulla fiducia. E un server ostile, rispondendo a un push, faceva svuotare un file.

## Root cause

Due scorciatoie che sembravano ovvie:

- **"Se è vuota è spenta".** Vale per `credential.helper` e per i filtri. Ma con `remote.origin.uploadpack` vuoto `git`
  esegue l'indirizzo stesso, che lo sceglie chi ha preparato il repository.
- **"Lo ha scritto `git`".** Con `--porcelain` un push racconta quali commit sono avanzati, e Talea passava quel testo a
  `git rev-list` per contarli. Una parte di quella riga però la scrive il server: bastava che cominciasse con
  `--output=`.

## How to recognize it in the future

Un valore che si considera innocuo senza averlo provato, o un pezzo dell'output di un comando in rete che finisce fra
gli argomenti di un altro.

## Fix

- Che un valore vuoto spenga un'impostazione lo dice un elenco corto, provato uno per uno. Tutte le altre si mostrano.
- Dall'output di un comando in rete escono solo tipi già controllati: due identificatori di commit, o niente. Le righe
  che cominciano con `remote:` non contano mai come parole di `git` (`Answer::git_says`).
- La prova è un repository, o un server, che ci prova davvero (`untrusted_repository`, `Mischief`): non un controllo sul
  testo.
