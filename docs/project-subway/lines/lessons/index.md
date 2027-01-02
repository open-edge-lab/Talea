# Lessons — Index

Categorized catalog. Each entry:
`- [Title](pages/<slug>.md) — tag1, tag2 — one-line hook`. Hook = the
*"how to recognize it"* phrase, compressed.

See [schema](../../schema.md#lessons) for inclusion criteria.

---

## software
- [Git sovrascrive in silenzio i file ignorati](pages/2026-12-26-git-sovrascrive-i-file-ignorati.md) — git, perdita-di-dati — un `.env` cambiato dopo un merge, un rebase o un `reset --keep`
- [Su Windows git risponde "riuscito" anche se un file è rimasto quello vecchio](pages/2026-12-26-git-risponde-zero-con-un-file-non-sostituito.md) — git, windows — `unable to unlink` nell'output, con codice di uscita 0
- [Eliminando una cartella di lavoro git segue le giunzioni di Windows](pages/2026-12-26-git-segue-le-giunzioni-eliminando-una-cartella.md) — git, windows, perdita-di-dati — file spariti altrove dopo `git worktree remove`
- [Git avvia i programmi dei repository che si trovano dentro un altro](pages/2026-12-26-git-entra-nei-repository-annidati.md) — git, sicurezza — un programma parte e la configurazione del repository non lo nomina
- [I programmi di un repository possono cambiare mentre git lavora](pages/2026-12-26-i-programmi-cambiano-durante-il-comando.md) — git, sicurezza — parte un hook che nessuno ha approvato, e i controlli prima e dopo sono a posto
- [Seguendo una cartella rinominata git copre un file ignorato](pages/2026-12-26-git-porta-i-file-nelle-cartelle-rinominate.md) — git, perdita-di-dati — `CONFLICT (file location)`, o un file che nessuno dei due branch contiene
- [Continuando una serie di cherry-pick git salta il commit che si era fermato](pages/2026-12-26-una-serie-di-commit-salta-quello-bloccato.md) — git, perdita-di-dati — `.git/sequencer` senza `CHERRY_PICK_HEAD`
- [Un hook che fallisce alla fine fa sembrare fallito un comando riuscito](pages/2026-12-26-un-hook-fallisce-dopo-che-git-ha-finito.md) — git, hook — un codice di errore senza messaggi di git, con il repository già a posto
- [Uno stash non contiene sempre tutto ciò che si è messo da parte](pages/2026-12-26-uno-stash-non-contiene-tutto.md) — git, perdita-di-dati — uno stash eliminato subito dopo `apply`
- [Su Windows una rinomina di sole maiuscole è un file solo con due nomi](pages/2026-12-26-una-rinomina-di-sole-maiuscole-e-un-file-solo.md) — git, windows, macos, perdita-di-dati — due nomi uguali senza le maiuscole nello stesso elenco
- [Rimediando a un'operazione fallita si perdeva ciò che l'utente aveva scritto intanto](pages/2026-12-26-un-operazione-fallita-non-e-sola.md) — git, perdita-di-dati, concorrenza — un ritorno che guarda che cosa è cambiato, e non chi lo ha cambiato
- [Con Git recente un'unione che non parte può cancellare dei file](pages/2026-12-27-un-unione-rifiutata-cancella-dei-file.md) — git, perdita-di-dati — `Merge with strategy ort failed.`, con codice di uscita 2
- [Un file salvato mentre lo si mette da parte veniva sostituito](pages/2026-12-27-un-file-salvato-mentre-lo-si-mette-da-parte.md) — git, perdita-di-dati, concorrenza — un controllo su un file, e poi un altro programma che lo riscrive
- [Riprendendo uno stash git riscrive AUTO_MERGE](pages/2026-12-27-riprendendo-uno-stash-git-riscrive-auto-merge.md) — git, perdita-di-dati, concorrenza — un file di stato di git usato come prova di chi ha fatto qualcosa
- [Abbandonando un rebase git riscrive ciò che si sta salvando](pages/2026-12-28-abbandonando-git-riscrive-cio-che-si-salva.md) — git, perdita-di-dati, concorrenza — `--abort`, `--skip` o `reset --hard` in una cartella in cui qualcuno lavora
- [Un valore vuoto non spegne sempre un programma, e le parole di un server non sono un argomento](pages/2026-12-28-le-parole-di-un-server-non-sono-un-argomento.md) — git, sicurezza, rete — un pezzo dell'output di un comando in rete fra gli argomenti di un altro
- [Nascondendo la password di un indirizzo si può mostrare un server che non è quello vero](pages/2026-12-28-nascondendo-la-password-si-nasconde-il-server.md) — git, sicurezza, rete — un testo destinato a un altro programma, interpretato con regole diverse dalle sue
- [Una copia dello stage può non accorgersi di un file appena salvato](pages/2026-12-29-una-copia-dello-stage-non-vede-un-file-appena-salvato.md) — git, perdita-di-dati, prestazioni — un `GIT_INDEX_FILE` che punta a una copia di `.git/index`
- [Prima si aspetta, poi si tolgono i file](pages/2026-12-30-prima-si-aspetta-e-poi-si-toglie.md) — git, hook, concorrenza — un'attesa in mezzo a due passi, quando il primo si vede già da fuori
- [Un registro tenuto nel repository lo può scrivere chiunque](pages/2026-12-31-un-registro-nel-repository-lo-scrive-chiunque.md) — sicurezza, git — aprendo un repository compare un file, o un hook, che nessuno ci ha messo
- [Fra un controllo e il comando che segue ci sta un rebase intero](pages/2026-12-31-fra-un-controllo-e-il-comando-ci-sta-un-rebase.md) — git, concorrenza, perdita-di-dati — un controllo, e subito dopo l'avvio del programma che fa la cosa controllata
- [Continuando dopo un conflitto git toglie le righe che cominciano con #](pages/2026-12-30-git-toglie-le-righe-con-il-cancelletto.md) — git, perdita-di-dati — un testo dell'utente che passa da un programma con una sua sintassi, e un editor finto
- [Due branch di un remoto possono essere lo stesso file](pages/2026-12-29-due-branch-che-il-disco-confonde.md) — git, sicurezza, windows, macos — un nome che arriva da fuori e diventa un file, o una parte di un comando
- [Annulla toglieva lo stash prima di sapere se era tornato indietro](pages/2026-12-29-annulla-toglieva-lo-stash-prima-di-tornare.md) — git, perdita-di-dati, windows — un elenco di passi controllato solo in fondo, con dentro uno che elimina
- [Git non sa tenere un account in una cartella di un server](pages/2026-12-29-git-non-tiene-un-account-in-una-cartella.md) — git, sicurezza, credenziali — un confine di sicurezza che è l'inizio di un percorso, valutato da un altro programma

## hardware

## process
- [Quindici correzioni provate una per una hanno creato sette problemi nuovi](pages/2026-12-26-le-correzioni-vanno-riviste.md) — revisione, prove — una correzione che introduce un criterio nuovo
- [Una regola sola, provata su migliaia di casi, trova ciò che le revisioni non vedono](pages/2026-12-28-una-regola-sola-per-migliaia-di-casi.md) — prove, perdita-di-dati — un'operazione con tre dimensioni indipendenti e una regola che vale sempre
- [L'eccezione scritta in una prova nascondeva proprio il difetto peggiore](pages/2026-12-28-l-eccezione-di-una-prova-nasconde-un-difetto.md) — prove, revisione — un `if` in una prova che toglie un controllo in un caso intero
- [Un commit nato per sbaglio è meglio impedirlo che riconoscerlo](pages/2026-12-30-impedire-e-meglio-che-riconoscere.md) — git, perdita-di-dati, revisione — una regola che cerca le tracce di qualcosa, e a ogni revisione ha bisogno di un'eccezione
- [Una versione più lenta sembrava uguale, perché era stata misurata in un altro momento](pages/2027-01-02-due-versioni-si-misurano-a-coppie.md) — prestazioni, misure, windows — un tempo peggiore di poco, e una spiegazione comoda che nessuno ha misurato
- [Una prova cadeva solo con il PC occupato, e l'errore non parlava di tempo](pages/2027-01-02-un-attesa-fissa-non-dice-che-git-ha-finito.md) — prove, windows, linux, concorrenza — un `sleep` in una prova, dopo aver lasciato solo un altro programma

## decision

## research

## other
