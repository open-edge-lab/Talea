---
title: 0024-i-branch-di-un-remoto-hanno-il-nome-che-dice-lui
date: 2026-12-30
deciders: [Andrea]
tags: [git, sicurezza, windows, macos]
status: accepted
links: { related: [decisions/0019-un-pull-toglie-solo-cio-che-intralcia, decisions/0020-un-push-non-forza-mai-da-solo, decisions/0023-una-richiesta-vale-per-cio-che-si-e-visto, lessons/2026-12-29-due-branch-che-il-disco-confonde, roadmap/2026-12-30-submodule] }
---

# 0024 — I branch di un remoto hanno il nome che dice lui

## Context

Per `git` un branch di un remoto è un file con il suo nome. Su Windows e macOS `Main` e `main` sono lo stesso file, e
una cartella resta scritta come la prima volta: `release/1.0` si può vedere come `Release/1.0`. Scaricando, `git` scrive
i nomi uno dopo l'altro. Chi può creare un branch qualsiasi, anche dove `main` e `release/*` sono protetti, potrebbe
così far arrivare i suoi commit a chi segue un branch rivisto. E con un nome che Windows non ammette, come `aux`,
fermerebbe ogni pull e ogni clone.

## Decision

- **I nomi li scrive Talea, non `git`.** Chiede al remoto che cosa ha, sceglie, scarica solo i commit e alla fine scrive
  i nomi tutti insieme, o nessuno. Se ci si ferma prima non è cambiato nulla. Per primi il branch principale e quelli
  che si seguono, per ultimi i tag.
- **Il nome è quello che elenca il remoto**, mai come lo scrive il disco. Talea lo mostra, lo segue e lo ricorda in
  `.git/talea-remote-names`, anche senza rete. Chi chiede `release/1.0` non riceve mai `Release/1.0`.
- **Fra due branch che qui sono lo stesso file serve una prova.** Valgono solo due: è il principale del remoto, o lo
  segue un branch locale. Se il nome che si segue ha una cartella può venire dal disco, e allora conta solo se Talea lo
  aveva già visto nel remoto.
- **Senza una prova non se ne scarica nessuno**, e l'utente lo legge accanto al remoto: rinominandone uno si torna a
  vederli tutti e due. Un branch non è di chi arriva prima, perché può essere proprio chi inganna.
- **Se il branch che si segue sparisce, chi gli somiglia non ne prende il posto.** Il pull dice che non c'è più, e non
  unisce l'ultimo commit che si conosceva.
- **Chi arriva non prende il nome finché il posto non è libero.** Se quello di prima non si riesce a togliere, resta lui
  con il suo nome; se non si sa chi sia, lì non si vede nessuno. Con ogni nome Talea ricorda anche il commit a cui l'ha
  visto: se poi si trova altrove, ce lo ha messo un altro programma.
- **Gli ultimi commit di chi perde il posto restano per tre mesi in `refs/talea/kept`**, fuori dalla vista: `git` tiene
  la storia di un nome finché c'è il nome, e lì nessun remoto può scrivere. Vale anche se un altro programma ci ha già
  scritto sopra. Non si tiene ciò che qui non è mai stato di nessuno, come i nomi che un editor riporta ogni volta.
- **Un branch eliminato si tocca solo con una prova che è un altro**: nel remoto ce n'è uno che per il disco è lo stesso
  e si trova proprio a quel commit, il file porta il suo nome, o è un nome che non è testo e che `git` trasforma proprio
  in quello. Allora torna dov'era. Senza una prova resta ciò che c'è, come per `git`: di solito è lui, andato avanti
  prima di essere unito ed eliminato.
- **I nomi con cui `git` lavora non li può avere nessuno**: `main.LOCK` qui è il file con cui prenota `main`, `head`
  quello che ricorda il branch principale. Nemmeno quelli che qui sarebbero troppo lunghi: non fermano gli altri. Vale
  anche per i branch locali e i tag.
- **Due remoti come `team` e `team/fork` non si usano insieme**: tengono i loro branch nella stessa cartella, e un
  `fork/main` del primo sarebbe il `main` del secondo.
- **Un rebase toglie dei commit da solo solo se Talea li aveva visti in quel branch.** La storia che tiene `git` può
  essere mescolata con quella di un altro: se è l'unica a dirlo, Talea chiede.
- **Un tag che c'è già non si tocca mai**, e si invia indicando l'oggetto.
- **Un pull scarica solo il branch che si segue**, con il suo nome esatto. Il resto arriva subito dopo, senza far
  aspettare nessuno; se non ci riesce, l'utente lo legge accanto all'esito.
- **Un branch che si riscrive al suo posto tiene la sua storia** (`git reflog`): da lì il pull capisce quali commit
  sono stati tolti, e `git` la eliminerebbe insieme al nome.
- **Le regole insolite si mostrano.** Una come `+refs/pull/6/head:refs/remotes/origin/main` fa passare una pull request
  per `main`: chi riceve un repository preparato da altri la legge prima di fidarsi. Se l'approva, la segue `git`.

Su Linux il disco distingue ogni nome: lì fa tutto `git`, con un collegamento solo.

## Alternatives considered

- **Lasciar scrivere `git`, e rimettere a posto dopo**: era così, e ogni revisione trovava un altro caso. Bisogna
  indovinare che cosa ha scritto da ciò che dice, e fra lo scaricamento e la riparazione ci si può fermare.
- **Tenere quello che c'era già**: lo decide chi crea il branch per primo.
- **Chiedere all'utente quale tenere**: nemmeno lui lo può sapere guardando due nomi quasi uguali, e il problema resta
  per tutti i suoi colleghi. Rinominarne uno lo risolve.
- **Il formato `reftable` di git**, in cui i nomi non sono file: risolve alla radice, ma dal 2024, e tanti programmi non
  sanno ancora leggerlo.
- **Un nome diverso per ogni branch, sotto `refs/talea`**: il terminale e gli editor non li troverebbero più.
- **Diffidare di ogni branch eliminato che si è spostato da quando Talea lo aveva visto**: Talea scarica solo mentre la
  si usa, e in una giornata passata nel terminale si spostano tutti. Tornavano a uno stato vecchio che sembrava giusto.
- **Un nome fra gli altri, come `topic-1a2b3c4`, per gli ultimi commit di un branch**: era così. Chi può creare dei
  branch lo poteva prevedere, bloccare o spostare, e a un team con due nomi simili riempiva l'elenco.

## Consequences

- Su Windows e macOS uno scaricamento completo che porta novità usa un collegamento in più. Quasi tutti partono da soli,
  e non aspetta nessuno.
- In un team in cui esistono davvero `Fix` e `fix`, su Windows e macOS non se ne vede nessuno finché uno non cambia
  nome.
- I tag in una cartella si vedono come la scrive il disco: `releases/2.0` può comparire come `Releases/2.0`. Il commit è
  sempre quello giusto.
- I tag di commit che qui non ci sono si cercano una volta sola, e per pochi secondi: se sono migliaia, uno nuovo può
  arrivare qualche controllo dopo.
- Queste difese dipendono dal sistema, non dal disco: Talea per Linux non le ha su un disco di Windows, come `/mnt/c`, o
  su una chiavetta. E su macOS non riconosce due nomi scritti con accenti composti in modo diverso: uno dei due non si
  scrive, e la spiegazione non dice perché.
- Ciò che si scarica dal terminale lo scrive `git`: Talea rimette a posto alla prima occasione.
- Di un branch che nel remoto non c'è più Talea mostra ciò che trova. Se lo ha portato un editor, fra due controlli, uno
  che cambia solo nella cartella, come `Release/2.0`, si vede con il nome del team: `release/2.0`, anche se il team non
  lo aveva più, o non lo aveva mai avuto. Lo stesso per un nome che non è testo. Non lo sa nemmeno `git`.
- Un nome che torna nel remoto dopo essere stato eliminato è lo stesso branch, come per `git`: ciò a cui portava prima
  resta solo nella sua storia (`git reflog`), per qualche settimana.
