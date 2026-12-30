---
title: 0017-unioni-calcolate-prima
date: 2026-12-27
deciders: [Andrea]
tags: [git, conflitti, perdita-di-dati]
status: accepted
links: { related: [decisions/0015-annulla-con-copie-esatte, decisions/0016-operazioni-in-pausa-lette-dal-repository, lessons/2026-12-27-un-unione-rifiutata-cancella-dei-file, lessons/2026-12-26-git-porta-i-file-nelle-cartelle-rinominate, decisions/0019-un-pull-toglie-solo-cio-che-intralcia, lessons/2026-12-27-riprendendo-uno-stash-git-riscrive-auto-merge, lessons/2026-12-27-un-file-salvato-mentre-lo-si-mette-da-parte] }
---

# 0017 — Un'unione si calcola prima, e si applica in un passo solo

## Context

Dalla versione 2.38, quando non riesce, `git merge` torna indietro da sé: riscrive i file come nell'ultimo commit e
riprende le modifiche da uno stash. Ciò che uno stash non contiene sparisce. Basta che un altro programma tenga aperto
un file.

La prima correzione cercava prima gli ostacoli, e teneva una copia di ciò che `git` avrebbe perso. Una revisione
indipendente l'ha bocciata: restavano sette modi di perdere lavoro, e uno lo aggiungeva lei, rimettendo una copia più
vecchia di ciò che l'utente aveva appena salvato.

Una seconda revisione ha bocciato anche la prima versione di questa decisione. Un commit creato mentre Talea calcolava
veniva annullato in silenzio, e un'unione scritta a metà passava per una da risolvere: concludendola si scartava il
lavoro dell'altro branch.

Una terza ha provato a chiudere Talea, lo script o `git` mentre un'unione era in corso, e a lavorare dal terminale nello
stesso momento. Lo script moriva scrivendo a chi non c'era più, e su Windows `git` lo credeva riuscito.

La quarta ha trovato una perdita aperta dalle correzioni alla terza. Per riconoscere ciò che aveva scritto un comando
Talea guardava `AUTO_MERGE`, ma lo riscrive anche `git stash pop`: il lavoro appena ripreso sembrava dell'operazione.
Confrontare le date non bastava, e la quinta ha trovato altri tre modi di perderlo.

## Decision

- **Il risultato si calcola a parte**, con `git merge-tree --write-tree`: gli stessi file che scriverebbe `git merge`,
  conflitti e cartelle rinominate compresi, senza toccare né stage né cartella.
- **Gli ostacoli sono esatti.** Si confronta la cartella con ciò che cambierà davvero, non con ciò che potrebbe
  cambiare: un file uguale nei due branch non ferma più nulla.
- **A `git merge` lo si consegna con una strategia sua**, `talea`: uno script che scrive il risultato con
  `git read-tree -m -u`, lo stesso passo di `git switch`, che si rifiuta invece di sovrascrivere.
- **Lo script lavora con lo stage prenotato** (`index.lock`), dall'inizio alla fine: nessun altro può creare un commit o
  mettere qualcosa in stage nel frattempo. Prima di toccare un file controlla che il commit corrente sia ancora quello
  con cui l'unione è stata calcolata. Lo stage nuovo, conflitti compresi, prende il posto dell'altro in un colpo solo.
- **Se non riesce, tiene la prenotazione e dice a `git` di non farcela.** Per tornare indietro `git` avrebbe bisogno di
  quella: si ferma lì, senza cancellare nulla e senza credere che ci sia un'unione da concludere. Toglie la prenotazione
  Talea, che poi rimette a posto i file. Se Talea si è chiusa proprio allora la riconosce dal contenuto, dopo 10
  secondi.
- **Lo script finisce sempre in un modo noto**, anche se qualcuno lo ferma o se nessuno legge ciò che scrive, e lascia
  scritto a che punto è arrivato. Se Talea si chiude, la cartella con il risultato resta finché serve; se si ferma solo
  `git`, si aspetta che lo script abbia finito prima di rimediare.
- **Com'è andata lo dice la strategia**, non `git`: per lui anche un'unione mai cominciata è in conflitto, e un successo
  che lo script non ha dichiarato è un'unione che scarta ciò che doveva arrivare. Pulita è solo quella che
  `git merge-tree` dice pulita. Senza file in conflitto può esserci comunque qualcosa da guardare, come un file nuovo in
  una cartella che l'altro branch ha diviso in due.
- **Commit, messaggio, hook e firma restano di `git merge`.** Il commit che nasce è identico a quello del terminale.
- **Il branch torna indietro solo se lo ha mosso Talea**, qualunque sia l'operazione. Lo racconta `git reflog`: un
  commit creato dal terminale mentre un hook lavora, o durante una pausa, resta dov'è, e Annulla non lo lascia mai
  indietro. Lo stesso vale per gli altri branch: un rebase riporta indietro solo quelli che ha spostato lui. Se `git`
  non se ne ricorda lo dicono i commit: Annulla c'è solo se quello raggiunto ha proprio i genitori attesi. Dopo una
  pausa nemmeno quello basta, perché l'utente può averlo corretto con `--amend`: allora Annulla non c'è.
- **Che cosa ha portato un'operazione in pausa lo si ricalcola**, con lo stesso `git merge-tree`, quando la si salta o
  la si abbandona. Ciò che in stage è diverso resta all'utente. Con le versioni che non sanno farlo (prima della 2.38
  per le unioni, della 2.40 per il resto) ci si fida di ciò che `git` ricorda, se le date dicono che è proprio suo.
- **Un'unione che non contiene nulla dell'altro branch non si conclude da Talea.** Può non essere mai cominciata, se lo
  stage era occupato mentre Talea veniva chiusa. Chi la vuole così, con `--strategy=ours`, la conclude dal terminale.
- **Lo script si avvia dalla cartella temporanea.** Su Linux può essere montata in modo da non avviare nulla: allora sta
  fra i dati di `git`, da cui partono anche gli hook.
- Unisce `git` come sempre in tre casi: con le versioni precedenti alla 2.38, che non tornano indietro; se per quel
  branch l'utente ha scelto una strategia (`branch.<nome>.mergeOptions` con `-s` o `-X`); se lo script non può partire
  da nessuna parte. Negli ultimi due basta una modifica nascosta, ovunque si trovi, e l'unione non parte: tornando
  indietro `git` la perderebbe.

## Alternatives considered

- **Copiare prima ciò che `git` perderebbe**: è la correzione bocciata. Le copie invecchiano mentre l'utente lavora, e
  l'elenco di ciò che va copiato non finisce mai.
- **`git commit-tree`, poi avanzare**: più veloce, ma salta `pre-merge-commit`, `prepare-commit-msg` e `commit-msg`, che
  molti team usano.
- **`git merge-recursive` al posto dello script**: fino alla 2.49 unisce con un altro algoritmo, e il risultato non
  sarebbe quello del terminale.
- **Rispondere sempre 0 o 1, anche se lo script non è riuscito**: era la prima versione. `git` non torna indietro, ma
  crede che ci siano conflitti da risolvere, e se Talea si chiude lo crede anche chi apre il terminale.

## Consequences

- Ogni unione avvia una shell, come fanno già gli hook, e dura circa 0,2 secondi in più.
- Se la corrente salta mentre lo script scrive, resta `index.lock`, come per ogni altro comando di `git`. Lo stesso se
  si chiudono di forza sia Talea sia lo script.
- Resta scoperto un caso solo: la shell non parte, e il codice che risponde il sistema è maggiore di 1. Allora `git`
  torna indietro da sé.
- Il movimento del branch (`git reflog`) dice "Merge made by the 'talea' strategy".
- Un caso resta affidato alla prudenza: con le versioni precedenti alla 2.38, o copiando un commit, l'utente riprende
  uno stash proprio su un file che si sta unendo, lo mette in stage, e poi un hook rifiuta tutto. Le due parti non si
  distinguono più: il file torna com'era, e quella versione va nel cestino.
- Chi ha spento la memoria di `git` (`core.logAllRefUpdates=false`) ha una protezione in meno: se dal terminale arriva
  un commit nell'attimo in cui un branch torna indietro a un altro, Talea non se ne accorge, e quel commit resta senza
  branch.
- Nei file in conflitto c'è il nome del branch, non più il commit.
- La stessa preparazione serve al pull: sapere prima che cosa cambia permette di mettere da parte solo i file
  d'intralcio.
