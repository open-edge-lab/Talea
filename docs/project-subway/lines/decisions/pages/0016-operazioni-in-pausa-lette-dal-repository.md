---
title: 0016-operazioni-in-pausa-lette-dal-repository
date: 2026-12-26
deciders: [Andrea]
tags: [git, conflitti]
status: accepted
links: { related: [decisions/0017-unioni-calcolate-prima, roadmap/2026-12-25-fase-2-modifiche-locali, roadmap/2026-12-25-fase-4-conflitti, decisions/0014-modifiche-come-dal-terminale-dopo-la-fiducia, decisions/0015-annulla-con-copie-esatte, lessons/2026-12-26-git-sovrascrive-i-file-ignorati, lessons/2026-12-26-git-porta-i-file-nelle-cartelle-rinominate, lessons/2026-12-26-una-serie-di-commit-salta-quello-bloccato, lessons/2026-12-26-uno-stash-non-contiene-tutto, lessons/2026-12-26-un-operazione-fallita-non-e-sola, decisions/0019-un-pull-toglie-solo-cio-che-intralcia, lessons/2026-12-27-riprendendo-uno-stash-git-riscrive-auto-merge, lessons/2026-12-27-un-unione-rifiutata-cancella-dei-file, lessons/2026-12-28-abbandonando-git-riscrive-cio-che-si-salva, lessons/2026-12-28-l-eccezione-di-una-prova-nasconde-un-difetto, reports/2026-12-28-prove-del-pull, lessons/2026-12-30-git-toglie-le-righe-con-il-cancelletto, lessons/2026-12-30-impedire-e-meglio-che-riconoscere, decisions/0026-i-conflitti-si-compongono-dalle-versioni-nello-stage], enables: [features/2026-12-26-modifiche-locali-e-storia] }
---

# 0016 — Un'operazione in pausa si legge dal repository

## Context

Merge, rebase, cherry-pick e revert possono fermarsi sui conflitti. L'utente può concluderli dal
terminale, chiudere Talea a metà, o averli cominciati altrove. Intanto le sue modifiche locali possono
essere d'intralcio.

## Decision

- **Che cosa è in pausa** si legge ogni volta dai file che `git` lascia (`MERGE_HEAD`, `rebase-merge/`,
  `CHERRY_PICK_HEAD`…). Talea non lo ricorda: vale quindi anche per ciò che è iniziato dal terminale, e si
  può annullare per intero anche quello.
- **I conflitti già risolti** si leggono dallo stage (`ls-files --resolve-undo`). Una scelta si può
  cambiare, riaprire e annullare, insieme alle correzioni fatte a mano.
- **Una versione si sceglie dove le due si scontrano**, non per tutto il file, dal 28 dicembre 2026: prima tenendo "le
  tue" sparivano anche le righe che un collega aveva cambiato altrove, e l'unione risultava fatta. Resta intera se il
  file non è testo, se una parte lo ha eliminato, o se il repository non vuole unirlo riga per riga (attributo `merge`).
  Il risultato non è nessuna delle due versioni: che sia una scelta, e non una correzione a mano, lo ricorda
  `.git/talea-chosen-versions`.
- **Si conclude ciò che l'utente vede.** Continuare, saltare e abbandonare ricevono la pausa mostrata: se
  nel frattempo è un'altra, non succede nulla.
- **Le modifiche d'intralcio** le mette da parte Talea in uno stash, per tutte le operazioni, file nuovi
  compresi. `.git/talea-waiting-stashes` dice quali stash aspettano e quale operazione, da prima di cominciare.
  Uno stash si elimina solo quando tutto è tornato al suo posto, anche ciò che era in stage; se andrebbe in
  conflitto resta lì, e la cartella rimane pulita.
- **Le modifiche rimaste indietro**, perché Talea si è chiusa a metà o l'operazione è finita dal terminale,
  si propongono con `waiting.read`: l'utente le riprende o le lascia nello stash.
- **Un file portato dall'operazione e poi cambiato** o tolto dallo stage resterebbe fuori dal suo commit:
  continuando, Talea lo nomina e aspetta.
- **Abbandonando, o saltando un commit,** tornano il branch e i file dell'operazione. Ciò che si è fatto durante la
  pausa resta, con le stesse versioni in stage. Anche in un file che l'operazione aveva unito da sé, dove restano allora
  anche le righe arrivate dall'altro branch. Che cosa ha messo in stage l'operazione, submodule compresi, lo dice il
  confronto con il risultato di `git` (`AUTO_MERGE`). Con le strategie che non lo registrano si rifà l'unione di ogni
  file, una patch compresa: contare solo i nomi portava via ciò che l'utente ci aveva aggiunto.
- **Ciò che si è scritto a mano nei file in conflitto finisce in uno stash**, dal 28 dicembre 2026, abbandonando e
  saltando: sono righe che non esistono altrove. Le versioni fra cui scegliere e i segni di `git` si riconoscono, e da
  soli non lo creano.
- **I file dell'operazione li toglie Talea, non `git`.** `git rebase --abort` e `--skip` fanno un `reset --hard`, e
  `git merge --abort` elimina un file appena messo in stage: ciò che si salva in quel momento sparisce. Talea sposta i
  file, controlla che siano quelli che ha guardato, scrive gli altri, e solo per ultimo cambia lo stage. Dopo, al branch
  si torna con `git checkout`, che si rifiuta di sovrascrivere, e a `git` resta da dimenticare la pausa (`--quit`). Per
  saltare un commit basta togliere ciò che ha portato e continuare, dopo aver dimenticato l'unione che stava rifacendo:
  altrimenti a rebase finito resterebbe da concludere, vuota. Se un altro programma sta usando lo stage non si comincia.
- **Da un rebase si può essere già usciti**, dal terminale o perché Talea si è chiusa a metà: allora si dimentica e
  basta. `--abort` riporterebbe indietro il branch, con i commit creati da allora.
- **Se Talea si chiude mentre abbandona**, un appunto (`.git/talea-abandoning`) dice che i file di quell'operazione sono
  stati tolti, almeno in parte. Per `git` è ancora in corso e i conflitti sembrano risolti: concludendola, l'altro
  branch risulterebbe già dentro senza il suo lavoro. Si può solo abbandonarla di nuovo. L'appunto parla del file con
  cui `git` ricorda l'operazione, e di quando lo ha scritto: se se ne ricomincia una uguale non vale più.
- **Su un branch senza commit non si può creare uno stash.** Se c'è qualcosa di scritto a mano, o messo in stage
  dall'utente, abbandonando e saltando ci si ferma e lo si nomina.
- **Se Talea si chiude mentre sostituisce dei file**, quelli spostati tornano al loro posto alla riapertura: accanto c'è
  un registro che dice da dove vengono, prenotato finché Talea lavora.
- **A `git` si lasciano i casi che solo lui conosce**: le serie iniziate dal terminale, `--autostash`, le patch, un
  branch senza commit. Lì un file salvato in quell'istante può ancora sparire.
- **Annulla non si propone se nel commit è entrato altro**: mentre si conclude un'operazione l'utente può mettere in
  stage un file, e tornando indietro non saprebbe dov'è finito.
- **Se non si riesce**, per esempio perché un altro programma tiene aperto un file, tutto torna com'era. Solo dopo si
  rimettono le modifiche che aspettavano da parte.
- **Un rebase non lascia fuori un commit senza dirlo.** Tenendo solo ciò che è arrivato non resta nulla da registrare, e
  `git rebase --continue` lo salterebbe in silenzio: Talea si ferma, e chi lo ha scritto decide se saltarlo o
  abbandonare.
- I file annunciati (`git add -N`) e i submodule fermi su un altro commit non impediscono di abbandonare o di andare
  avanti: `git` si fermerebbe davanti ai primi senza dire perché.
- Se qualcosa è finito in uno stash, o dei commit sono rimasti senza branch, lo si dice. Se un ritorno coprirebbe un
  file dell'utente, Talea lo nomina e aspetta.
- **I file ignorati** che verrebbero sovrascritti si cercano prima di partire, e l'operazione si rifiuta. Se
  uno si trova dove `git` potrebbe portare un file nuovo seguendo una cartella rinominata, quel file resta
  nella sua cartella. Lo stesso vale per i file di cui l'utente ha nascosto le modifiche a `git` (`skip-worktree`,
  `assume-unchanged`): uno stash non li contiene.
- **Le due versioni** portano il nome dei branch, mai "nostro" e "loro", che in un rebase sono scambiati.
- **Fra un commit e l'altro di un rebase**, per esempio dopo un controllo (`--exec`) non riuscito, si può creare un
  commit: è l'unico modo di correggere qualcosa e andare avanti.
- Durante una pausa non parte nient'altro. Annulla vale per le scelte sui conflitti e per ciò che riguarda solo dei
  file, come uno scarto.

## Alternatives considered

- **`--autostash` di `git`**, previsto dal piano per merge e rebase: esiste solo per quelli, ignora i file
  nuovi e dimentica che cosa era in stage. Un meccanismo solo per tutte le operazioni è più semplice e più
  fedele.
- **Ricordare lo stato in memoria**: sbaglierebbe appena si usa anche il terminale.
- **`--no-overwrite-ignore`**: `git merge` lo accetta, ma lo rispetta solo quando il branch avanza e basta.
- **Rimettere a posto da soli, al riavvio, le modifiche rimaste indietro**: nel frattempo la cartella può
  essere un'altra. Decide chi guarda.

## Consequences

- Chi conclude dal terminale un'operazione iniziata con Talea vede una striscia che propone di riprendere le
  modifiche. Sono anche nell'elenco degli stash, con il nome "Talea: local changes put aside".
- Una serie di copie iniziata dal terminale (`cherry-pick a b c`) si può continuare, saltando un commit alla
  volta, ma non interrompere: fermandola resterebbe a metà. Se comprende un'unione, che git non sa copiare, va
  avanti solo saltandola.
- Un rebase con `rebase.updateRefs` sposta anche altri branch: Annulla riporta indietro anche quelli.
- Un'unione si calcola prima di cominciarla: vedi la decisione 0017.
