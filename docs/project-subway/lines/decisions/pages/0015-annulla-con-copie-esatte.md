---
title: 0015-annulla-con-copie-esatte
date: 2026-12-26
deciders: [Andrea]
tags: [git, annulla]
status: accepted
links: { related: [roadmap/2026-12-25-fase-2-modifiche-locali, decisions/0014-modifiche-come-dal-terminale-dopo-la-fiducia, decisions/0016-operazioni-in-pausa-lette-dal-repository, lessons/2026-12-26-git-risponde-zero-con-un-file-non-sostituito, lessons/2026-12-26-git-segue-le-giunzioni-eliminando-una-cartella], enables: [features/2026-12-26-modifiche-locali-e-storia] }
---

# 0015 — Annulla torna a copie esatte, o si rifiuta

## Context

Ogni modifica deve potersi annullare con un clic. Il piano iniziale pensava a `git stash create`, ma le
prove hanno mostrato che può cambiare i fine riga, e che fallisce senza commit o con dei conflitti.

## Decision

- Prima di toccare dei file Talea ne conserva i **byte esatti** fra gli oggetti di `git`
  (`hash-object --no-filters`), e dello stage l'albero (`write-tree`).
- Ogni operazione registra come tornare indietro e com'era il repository **subito dopo**. Se nel frattempo
  è cambiato qualcosa proprio lì, Annulla si rifiuta e lo dice: non sovrascrive mai lavoro nuovo.
- Per tornare a un commit si usa `git switch -C <branch>`, che conserva le modifiche locali e si rifiuta
  se sono d'intralcio. `git reset --keep` toglie i file dallo stage e sovrascrive quelli ignorati.
- Se un ritorno si ferma a metà, per esempio per un file aperto in un altro programma, tutto torna com'era
  e si può riprovare: un passo esce dal registro solo dopo essere riuscito.
- Talea non usa mai `reset --hard`. Anche per scartare tutto toglie solo i file che ha appena copiato: uno
  comparso nel frattempo, o che `git` ha l'ordine di non guardare, resta dov'è.
- Ciò che si trova dietro una giunzione di Windows, o dentro un altro repository, non è del repository: non
  si copia e non si tocca.
- I file nuovi scartati finiscono anche nel cestino del sistema.
- Il registro vive nel processo, 50 passi per repository aperto.

## Alternatives considered

- **`git stash create`**: non è fedele ai byte, e non funziona nei casi in cui serve di più. Anche gli
  stash che Talea crea da sé partono quindi dalle copie esatte (`stash/create.rs`).
- **Il solo `git reflog`**: ricorda i branch, non i file né lo stage.
- **Registro su disco**: sopravvivrebbe al riavvio, ma dopo ore il repository è cambiato e quasi ogni
  passo verrebbe rifiutato.

## Consequences

- Le copie occupano spazio finché `git` non pulisce gli oggetti che nessuno usa, dopo due settimane. Oltre
  100 MB di file nuovi si usa solo il cestino.
- Un nome solo annunciato (`git add -N`) torna come file nuovo: `git` non sa conservarlo.
- Su macOS i file finiti nel cestino si recuperano a mano, se Talea è stata chiusa.
