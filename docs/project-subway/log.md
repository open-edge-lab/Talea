# Project Subway — Log

Append-only global timeline across all lines. Newest at the bottom.

Each entry uses the parseable prefix:

```
## [YYYY-MM-DD] <line>/<op> | <title>
```

Where `<line>` is one of: `lessons`, `reports`, `features`, `roadmap`,
`decisions`, `glossary`.

Where `<op>` is one of: `ingest`, `update`, `supersede`, `archive`, `migrate`,
`transition`, `register`.

The format is grep/awk-friendly. Conventions follow Karpathy's "LLM Wiki"
(https://gist.github.com/karpathy/442a6bf555914893e9891c11519de94f).

---

## [2026-12-25] decisions/ingest | 0001 — Un solo motore in Rust con più interfacce
## [2026-12-25] decisions/ingest | 0002 — Il `git` installato come motore
## [2026-12-25] decisions/ingest | 0003 — Ogni funzione è un'operazione con un livello di rischio
## [2026-12-25] decisions/ingest | 0004 — Servizio solo locale, in HTTPS di default
## [2026-12-25] decisions/ingest | 0005 — Accesso con link monouso, senza cookie
## [2026-12-25] decisions/ingest | 0006 — Server MCP via stdio con livelli di accesso
## [2026-12-25] decisions/ingest | 0007 — Il prodotto si chiama Talea
## [2026-12-25] roadmap/ingest | Dopo la v1
## [2026-12-25] roadmap/ingest | Fase 0 — Fondamenta
## [2026-12-25] roadmap/ingest | Fase 1 — Lettura
## [2026-12-25] roadmap/ingest | Fase 2 — Modifiche locali
## [2026-12-25] roadmap/ingest | Fase 3 — Remoti
## [2026-12-25] roadmap/ingest | Fase 4 — Conflitti
## [2026-12-25] roadmap/ingest | Fase 5 — MCP
## [2026-12-25] roadmap/ingest | Fase 6 — Distribuzione v1
## [2026-12-25] decisions/ingest | 0008 — Leggere un repository non avvia mai i suoi programmi
## [2026-12-25] features/ingest | Stato di un repository su desktop e browser
## [2026-12-25] decisions/update | 0008 — Leggere un repository non avvia mai i suoi programmi
## [2026-12-25] roadmap/update | Fase 0 — Fondamenta
## [2026-12-25] roadmap/update | Fase 3 — Remoti: immagini profilo degli account
## [2026-12-25] decisions/ingest | 0009 — La storia si legge una volta e resta in memoria
## [2026-12-25] decisions/ingest | 0010 — Le differenze si mostrano senza un editor
## [2026-12-25] decisions/ingest | 0011 — Tempo reale, ma solo mentre si guarda
## [2026-12-25] decisions/update | 0008 — Leggere un repository non avvia mai i suoi programmi: repository fidati
## [2026-12-25] features/ingest | Storia, riferimenti e differenze di un repository
## [2026-12-25] roadmap/update | Fase 1 — Lettura: in corso
## [2026-12-25] roadmap/update | Fase 5 — MCP: la fiducia resta fuori dagli strumenti
## [2026-12-26] decisions/update | 0008 — Leggere un repository non avvia mai i suoi programmi: revisione della Fase 1
## [2026-12-26] decisions/ingest | 0012 — Licenza Apache 2.0
## [2026-12-26] roadmap/update | Fase 6 — Distribuzione v1: licenza decisa, progetto su GitHub
## [2026-12-26] decisions/update | 0009 — La storia si legge una volta e resta in memoria: prima le righe, poi i file
## [2026-12-26] roadmap/update | Fase 1 — Lettura: completata
## [2026-12-26] decisions/ingest | 0013 — Le versioni si pubblicano da un tag
## [2026-12-26] roadmap/update | Fase 6 — Distribuzione v1: pubblicazione delle versioni anticipata
## [2026-12-26] decisions/ingest | 0014 — Le modifiche si comportano come dal terminale, dopo la fiducia
## [2026-12-26] decisions/ingest | 0015 — Annulla torna a copie esatte, o si rifiuta
## [2026-12-26] decisions/ingest | 0016 — Un'operazione in pausa si legge dal repository
## [2026-12-26] lessons/ingest | Git sovrascrive in silenzio i file ignorati
## [2026-12-26] lessons/ingest | Su Windows git risponde "riuscito" anche se un file è rimasto quello vecchio
## [2026-12-26] features/ingest | Modifiche locali, branch e storia
## [2026-12-26] roadmap/transition | Fase 2 — Modifiche locali: completata
## [2026-12-26] decisions/update | 0008 — Leggere un repository non avvia mai i suoi programmi: file dichiarati altrove
## [2026-12-26] decisions/update | 0014 — Le modifiche si comportano come dal terminale, dopo la fiducia: ciò che non è sicuramente innocuo si mostra
## [2026-12-26] decisions/update | 0015 — Annulla torna a copie esatte, o si rifiuta: mai `reset --hard`
## [2026-12-26] decisions/update | 0016 — Un'operazione in pausa si legge dal repository: modifiche rimaste indietro
## [2026-12-26] lessons/ingest | Eliminando una cartella di lavoro git segue le giunzioni di Windows
## [2026-12-26] lessons/ingest | Git avvia i programmi dei repository che si trovano dentro un altro
## [2026-12-26] lessons/ingest | Seguendo una cartella rinominata git copre un file ignorato
## [2026-12-26] lessons/ingest | Continuando una serie di cherry-pick git salta il commit che si era fermato
## [2026-12-26] features/update | Modifiche locali, branch e storia: fiducia e modifiche rimaste indietro
## [2026-12-26] decisions/update | 0014 — Le modifiche si comportano come dal terminale, dopo la fiducia: il controllo si ripete prima di ogni comando
## [2026-12-26] lessons/ingest | I programmi di un repository possono cambiare mentre git lavora
## [2026-12-26] lessons/ingest | Un hook che fallisce alla fine fa sembrare fallito un comando riuscito
## [2026-12-26] lessons/ingest | Uno stash non contiene sempre tutto ciò che si è messo da parte
## [2026-12-26] lessons/ingest | Rimediando a un'operazione fallita si perdeva ciò che l'utente aveva scritto intanto
## [2026-12-26] decisions/update | 0015 — Annulla torna a copie esatte, o si rifiuta: passi numerati, e niente si toglie se non si può riavere
## [2026-12-26] decisions/update | 0016 — Un'operazione in pausa si legge dal repository: modifiche dell'utente e commit fra due passi
## [2026-12-26] features/update | Modifiche locali, branch e storia: avvisi su ciò che resta indietro, limiti misurati
## [2026-12-26] decisions/update | 0014, 0015 e 0016: chi ha scritto un file lo dice il contenuto; che cosa resta abbandonando
## [2026-12-26] lessons/add | Quindici correzioni provate una per una hanno creato sette problemi nuovi
## [2026-12-26] lessons/add | Su Windows una rinomina di sole maiuscole è un file solo con due nomi
## [2026-12-27] features/ingest | Log dei comandi Git
## [2026-12-27] lessons/add | Con Git recente un'unione che non parte può cancellare dei file
## [2026-12-27] decisions/update | 0015 e 0016: un'unione non si avvia se git si rifiuterebbe; file nascosti a git
## [2026-12-27] decisions/capture | 0017: un'unione si calcola prima, e si applica in un passo solo
## [2026-12-27] lessons/update | Con Git recente un'unione che non parte può cancellare dei file: la prima correzione non bastava
## [2026-12-27] decisions/update | 0017: lo script finisce sempre in un modo noto; Annulla solo se nessun altro ha mosso il branch
## [2026-12-27] lessons/add | Un file salvato mentre lo si mette da parte veniva sostituito
## [2026-12-27] lessons/update | Con Git recente un'unione che non parte può cancellare dei file: un programma fermato da un segnale
## [2026-12-27] decisions/update | 0017: un'unione vuota non si conclude; senza la storia degli spostamenti contano i genitori
## [2026-12-27] lessons/add | Riprendendo uno stash git riscrive AUTO_MERGE
## [2026-12-27] decisions/update | 0017: ciò che ha portato un'operazione in pausa si ricalcola
## [2026-12-27] lessons/update | Un'operazione fallita non è sola: lo stash di Talea eliminato per sbaglio
## [2026-12-28] decisions/capture | 0018: la rete ha un turno suo, che non ferma chi modifica
## [2026-12-28] decisions/capture | 0019: un pull toglie solo ciò che intralcia, e finisce quando le modifiche sono tornate
## [2026-12-28] decisions/capture | 0020: un push non forza mai da solo
## [2026-12-28] decisions/capture | 0021: un clone a passi propri
## [2026-12-28] features/ingest | Remoti: clone, fetch, pull e push
## [2026-12-28] lessons/ingest | Una regola sola, provata su migliaia di casi, trova ciò che le revisioni non vedono
## [2026-12-28] lessons/ingest | Abbandonando un rebase git riscrive ciò che si sta salvando
## [2026-12-28] decisions/update | 0016: rinunciando e saltando resta ciò che è scritto a mano; scegliendo una versione resta il resto dell'altra
## [2026-12-28] lessons/ingest | Un valore vuoto non spegne sempre un programma, e le parole di un server non sono un argomento
## [2026-12-28] lessons/ingest | L'eccezione scritta in una prova nascondeva proprio il difetto peggiore
## [2026-12-28] decisions/update | 0018 e 0020: chi risponde al posto di un server; dove si invia, detto prima di farlo
## [2026-12-28] roadmap/update | Fase 3 — Remoti: divisa in due parti, la prima è la versione 0.3.0
## [2026-12-28] lessons/ingest | Nascondendo la password di un indirizzo si può mostrare un server che non è quello vero
## [2026-12-28] lessons/update | Quindici correzioni provate una per una hanno creato sette problemi nuovi: è successo di nuovo
## [2026-12-28] decisions/update | 0016, 0018, 0019 e 0020: abbandono a metà, server chiaro, stash ancora utile, prima volta con più remoti
## [2026-12-29] decisions/update | 0019: le modifiche locali si uniscono sempre riga per riga, anche dove il repository usa un programma suo
## [2026-12-29] lessons/update | Una regola sola, provata su migliaia di casi: numeri nuovi a ogni giro, e il risultato si controlla dopo
## [2026-12-29] reports/ingest | Il pull può perdere del lavoro non ancora in un commit?
## [2026-12-29] roadmap/update | Fase 3 — Remoti: la prima parte è completa
## [2026-12-29] decisions/ingest | 0022: un codice da confermare sul sito, e i token solo nel portachiavi
## [2026-12-29] decisions/ingest | 0023: una pull request vale per ciò che si è visto
## [2026-12-29] decisions/update | 0018: gli account collegati sono l'eccezione, e stanno nel portachiavi del sistema
## [2026-12-29] features/ingest | Account, pull request e immagini profilo
## [2026-12-29] lessons/ingest | Una copia dello stage può non accorgersi di un file appena salvato
## [2026-12-29] lessons/ingest | Due branch di un remoto possono essere lo stesso file
## [2026-12-29] lessons/update | Una copia dello stage può non accorgersi di un file appena salvato: anche la voce di prima serve a git
## [2026-12-29] lessons/update | Quindici correzioni provate una per una: ciò che il banco delle prove spegne non lo prova nessuno
## [2026-12-29] decisions/update | 0018 e 0022: dove c'è un account collegato git chiede solo a Talea
## [2026-12-29] decisions/update | 0019: il commit arrivato ha un riferimento suo; ciò che uno stash non contiene va nel cestino
## [2026-12-29] decisions/update | 0023: ciò che si guarda non cambia da solo; in quale branch si prova una richiesta
## [2026-12-29] lessons/update | Due branch di un remoto possono essere lo stesso file: anche quando Talea scarica da sé
## [2026-12-29] lessons/ingest | Annulla toglieva lo stash prima di sapere se era tornato indietro
## [2026-12-29] lessons/ingest | Git non sa tenere un account in una cartella di un server
## [2026-12-29] decisions/update | 0015: uno stash si elimina solo dopo aver visto che i file sono tornati
## [2026-12-29] decisions/update | 0019: di due branch uguali per il disco se ne scarica uno; che cosa è nel cestino si sa anche riaprendo Talea
## [2026-12-29] decisions/update | 0022: il token non passa da git dove il servizio è solo una cartella di un server
## [2026-12-29] decisions/update | 0023: approvare vale anche per il branch in cui va; quali nomi non si usano
## [2026-12-30] decisions/ingest | 0024: i branch di un remoto hanno il nome che dice lui, e i nomi li scrive Talea
## [2026-12-30] lessons/update | Due branch di un remoto possono essere lo stesso file: cinque revisioni, chi scrive per primo, e che cosa si ricorda
## [2026-12-30] decisions/update | 0019: se il branch seguito non c'è più il pull lo dice, e non unisce nulla
## [2026-12-30] decisions/update | 0017: senza la memoria di git un commit arrivato all'ultimo può restare senza branch
## [2026-12-30] lessons/ingest | Prima si aspetta, poi si tolgono i file
## [2026-12-30] lessons/update | Due branch di un remoto possono essere lo stesso file: nove revisioni, dove si mette ciò che si vuole proteggere, e quando non si interviene
## [2026-12-30] decisions/update | 0024: gli ultimi commit di un branch restano in un posto di Talea; un branch eliminato si tocca solo con una prova; due remoti nella stessa cartella
## [2026-12-30] roadmap/ingest | Revisione guidata delle pull request, chiesta dall'utente
## [2026-12-30] roadmap/transition | Revisione guidata: è la Fase 5, dopo i conflitti; MCP e distribuzione scalano di una
## [2026-12-30] lessons/ingest | Continuando dopo un conflitto git toglie le righe che cominciano con #
## [2026-12-30] lessons/ingest | Un commit nato per sbaglio è meglio impedirlo che riconoscerlo
## [2026-12-30] roadmap/ingest | Submodule: entra nella v1, chiesto dall'utente
## [2026-12-30] roadmap/ingest | Ricerca di base e avanzata: entra nella v1, chiesta dall'utente
## [2026-12-31] lessons/update | Una dimensione provata a turno lascia dei buchi, e il dubbio va dalla parte di chi non perde nulla
## [2026-12-31] roadmap/transition | L'ordine deciso dall'utente: 4 conflitti, 5 submodule, 6 ricerca, 7 revisione guidata, 8 MCP, 9 distribuzione
## [2026-12-31] roadmap/transition | Fase 4: piano approvato, in corso
## [2026-12-31] decisions/ingest | 0025: l'interfaccia parte in inglese, e la lingua si sceglie nelle impostazioni
## [2026-12-31] decisions/ingest | 0026: un conflitto si compone dalle versioni nello stage, e il risultato si scrive in un campo di testo
## [2026-12-31] features/ingest | Editor dei conflitti
## [2026-12-31] lessons/ingest | Fra un controllo e il comando che segue ci sta un rebase intero
## [2026-12-31] decisions/update | 0026: file e stage di un conflitto cambiano insieme, mentre lo stage è prenotato
## [2026-12-31] roadmap/ingest | Chiavi SSH, chieste dall'utente: subito dopo i conflitti
## [2026-12-31] lessons/ingest | Un registro tenuto nel repository lo può scrivere chiunque
## [2026-12-31] decisions/update | 0008: ciò che Talea fa da sola dipende solo da ciò che ha scritto lei, fra i suoi dati
## [2026-12-31] decisions/update | 0007: anche la cartella del progetto si chiama talea
## [2027-01-01] reports/update | Le prove del pull ripetute dopo l'editor dei conflitti: 13.508 casi, nessuna riga persa
## [2027-01-01] lessons/update | Una regola sola: una serie che non si lancia resta indietro, e un allarme falso non si spegne con un'eccezione
## [2027-01-01] roadmap/update | Fase 4: raggiunti quattro criteri su cinque, manca la misura di un conflitto di 2.000 righe
## [2027-01-01] decisions/update | 0026: un conflitto si legge con sei comandi a gruppi; riaprendolo git può non vedere più lo scontro
## [2027-01-02] lessons/ingest | Una versione più lenta sembrava uguale, perché era stata misurata in un altro momento
## [2027-01-02] lessons/ingest | Una prova cadeva solo con il PC occupato, e l'errore non parlava di tempo
## [2027-01-02] roadmap/update | Fase 4: raggiunto anche l'ultimo criterio, un conflitto di 2.000 righe si apre in 164-191 ms
