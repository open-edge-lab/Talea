---
title: 0015-annulla-con-copie-esatte
date: 2026-12-26
deciders: [Andrea]
tags: [git, annulla]
status: accepted
links: { related: [decisions/0017-unioni-calcolate-prima, roadmap/2026-12-25-fase-2-modifiche-locali, decisions/0014-modifiche-come-dal-terminale-dopo-la-fiducia, decisions/0016-operazioni-in-pausa-lette-dal-repository, lessons/2026-12-26-git-risponde-zero-con-un-file-non-sostituito, lessons/2026-12-26-git-segue-le-giunzioni-eliminando-una-cartella, lessons/2026-12-26-un-hook-fallisce-dopo-che-git-ha-finito, lessons/2026-12-26-uno-stash-non-contiene-tutto, lessons/2026-12-26-un-operazione-fallita-non-e-sola, lessons/2026-12-26-le-correzioni-vanno-riviste, lessons/2026-12-26-una-rinomina-di-sole-maiuscole-e-un-file-solo, decisions/0019-un-pull-toglie-solo-cio-che-intralcia, lessons/2026-12-27-un-file-salvato-mentre-lo-si-mette-da-parte, lessons/2026-12-27-un-unione-rifiutata-cancella-dei-file, lessons/2026-12-29-annulla-toglieva-lo-stash-prima-di-tornare, lessons/2026-12-30-prima-si-aspetta-e-poi-si-toglie], enables: [features/2026-12-26-modifiche-locali-e-storia] }
---

# 0015 — Annulla torna a copie esatte, o si rifiuta

## Context

Ogni modifica deve potersi annullare con un clic. Il piano iniziale pensava a `git stash create`, ma le
prove hanno mostrato che può cambiare i fine riga, e che fallisce senza commit o con dei conflitti.

## Decision

- Prima di toccare dei file Talea ne conserva i **byte esatti** fra gli oggetti di `git`
  (`hash-object --no-filters`), e dello stage l'albero (`write-tree`).
- **Un file di lavoro si sovrascrive o si toglie solo se il suo contenuto si può riavere**: è in un commit o nello
  stage, Talea ne ha una copia esatta, o prima va nel cestino. Vale anche per rimediare a un'operazione non
  riuscita: ciò che l'utente ha salvato mentre un hook lavorava resta com'è.
- **Chi ha scritto un file lo dice il contenuto**, non il momento in cui è cambiato. Prima di scrivere un file `git` ce
  l'ha già fra i suoi oggetti, anche quando unisce due versioni; ciò che un editor ha appena salvato non lo conosce.
  Le regole stanno tutte in `talea-git/src/authorship.rs`.
- Un attimo prima di sostituire ogni file si controlla che nessuno lo abbia salvato da quando lo si è letto.
- Ogni operazione registra come tornare indietro e com'era il repository **subito dopo**. Se nel frattempo
  è cambiato qualcosa proprio lì, Annulla si rifiuta e lo dice: non sovrascrive mai lavoro nuovo. Se l'utente ha
  riportato il file all'ultimo commit non c'è nulla da perdere, e si torna indietro: purché di quel file il commit dica
  ancora ciò che diceva allora. Se intanto ne è arrivato uno che lo cambia, rimettendo quello di prima sparirebbe.
- Un passo che l'utente ha già annullato da sé, per esempio eliminando dal terminale il branch appena creato, conta come
  fatto: se si rifiutasse, bloccherebbe per sempre quelli prima. Ma nessun passo si dimentica da solo: può essere
  l'unico modo di riavere ciò che si è scartato.
- Per tornare a un commit si usa `git switch -C <branch>`, che conserva le modifiche locali e si rifiuta
  se sono d'intralcio. `git reset --keep` toglie i file dallo stage e sovrascrive quelli ignorati.
- Se un ritorno si ferma a metà, per esempio per un file aperto in un altro programma, tutto torna com'era
  e si può riprovare: un passo esce dal registro solo dopo essere riuscito. Per questo i nomi dei branch
  cambiano per ultimi, e uno stash si elimina, solo **dopo aver visto che i file sono tornati**: `git` può rispondere di
  sì anche quando non li ha sostituiti.
- Ogni passo ha un numero, e Annulla riceve quello che l'utente vede: con un doppio clic la seconda richiesta
  viene rifiutata, invece di annullare anche la modifica precedente.
- Annullare l'apertura di una cartella collegata la elimina, ma non se contiene file che nessun commit registra.
- Talea non usa mai `reset --hard`. Anche per scartare tutto toglie solo i file che ha appena copiato: uno
  comparso nel frattempo, o che `git` ha l'ordine di non guardare, resta dov'è. Lo usa però `git merge`, dalla versione
  2.38, quando non riesce: per questo le unioni si calcolano prima (decisione 0017).
- Ciò che si trova dietro una giunzione di Windows, o dentro un altro repository, non è del repository: non
  si copia e non si tocca.
- I file nuovi scartati finiscono anche nel cestino del sistema. E così la versione di un file a cui un filtro toglie
  qualcosa, come i risultati di un notebook, prima che un'operazione la sostituisca: `git` non saprebbe restituirla, e
  se il resto è già in un commit per lui il file non è nemmeno modificato (`changes/unregistered.rs`). Senza un cestino
  il file non si sostituisce.
- Il registro vive nel processo, 50 passi per repository aperto.

## Alternatives considered

- **`git stash create`**: non è fedele ai byte, e non funziona nei casi in cui serve di più. Anche gli
  stash che Talea crea da sé partono quindi dalle copie esatte (`stash/create.rs`).
- **Il solo `git reflog`**: ricorda i branch, non i file né lo stage.
- **Registro su disco**: sopravvivrebbe al riavvio, ma dopo ore il repository è cambiato e quasi ogni
  passo verrebbe rifiutato.

## Consequences

- Le copie occupano spazio finché `git` non pulisce gli oggetti che nessuno usa, dopo due settimane. Oltre
  100 MB i file nuovi vanno solo nel cestino; quelli che `git` conosce si copiano sempre.
- Un commit creato fra un commit e l'altro di un rebase non entra nel registro: si torna indietro abbandonando il
  rebase. Allora nessun branch lo contiene più: Talea lo dice, e Annulla ci torna.
- I file li riscrive `git`, che non guarda se qualcuno li sta salvando. Con pochi file è un attimo; con mille sono
  secondi, e un salvataggio proprio in quel momento e in uno di quei file si può perdere.
- Se dal terminale si torna indietro di più passi in una volta, Annulla aspetta: riprende quando il branch è di nuovo
  dov'era.
- Un filtro può dare ogni volta un risultato diverso, come una cifratura con un sale casuale: per `git` il file è sempre
  modificato. Chi lo ha scritto lo dice allora il confronto con ciò che `git` scriverebbe partendo dallo stage. Se il
  filtro cambia risultato anche in quel verso non si può sapere, e Annulla si rifiuta.
  Un'unione rifiutata può però lasciare nella cartella i file di quel tipo che portava.
- Un nome solo annunciato (`git add -N`) torna come file nuovo: `git` non sa conservarlo.
- Su macOS i file finiti nel cestino si recuperano a mano, se Talea è stata chiusa.
