# Decisions — Index

ADR-style. Numerazione progressiva `NNNN`. Ogni entry:
`- [NNNN — Titolo](pages/NNNN-<slug>.md) — status — one-line summary`.

---

## Accepted

- [0001 — Un solo motore in Rust con più interfacce](pages/0001-motore-rust-unico-con-piu-interfacce.md) — accepted — Tauri per il desktop, HTTPS per il browser, `talea` per MCP e terminale
- [0002 — Il `git` installato come motore](pages/0002-git-installato-come-motore.md) — accepted — nessuna libreria Git: le misure bastano e il comportamento è quello del terminale
- [0003 — Ogni funzione è un'operazione con un livello di rischio](pages/0003-ogni-funzione-e-una-operazione.md) — accepted — un file per funzione, permessi e conferme decisi in un solo punto
- [0004 — Servizio solo locale, in HTTPS di default](pages/0004-servizio-solo-locale-in-https.md) — accepted — certificato proprio per `localhost`, nessuna CA locale
- [0005 — Accesso con link monouso, senza cookie](pages/0005-accesso-con-link-monouso-senza-cookie.md) — accepted — token nella scheda, mai condiviso con altre porte
- [0006 — Server MCP via stdio con livelli di accesso](pages/0006-mcp-via-stdio-con-livelli-di-accesso.md) — accepted — lettura di default, conferma sempre per le operazioni distruttive
- [0007 — Il prodotto si chiama Talea](pages/0007-nome-talea.md) — accepted — "Git" nel nome richiede un permesso
- [0008 — Leggere un repository non avvia mai i suoi programmi](pages/0008-lettura-sicura-dei-repository-non-fidati.md) — accepted — filtri, fsmonitor, rete e submodule neutralizzati in lettura; filtri attivi solo per chi si fida
- [0009 — La storia si legge una volta e resta in memoria](pages/0009-storia-letta-una-volta-e-tenuta-in-memoria.md) — accepted — prime righe mentre il resto arriva, poi solo i commit nuovi
- [0010 — Le differenze si mostrano senza un editor](pages/0010-differenze-senza-editor.md) — accepted — le calcola `git`, i colori arrivano un linguaggio alla volta
- [0011 — Tempo reale, ma solo mentre si guarda](pages/0011-tempo-reale-solo-mentre-si-guarda.md) — accepted — avvisi raggruppati, nessuna osservazione a pagina nascosta
- [0012 — Licenza Apache 2.0](pages/0012-licenza-apache-2-0.md) — accepted — libera, con brevetti e contributi già regolati
- [0013 — Le versioni si pubblicano da un tag](pages/0013-versioni-preparate-da-github.md) — accepted — GitHub prepara i pacchetti per i tre sistemi, con licenze e impronte
- [0014 — Le modifiche si comportano come dal terminale, dopo la fiducia](pages/0014-modifiche-come-dal-terminale-dopo-la-fiducia.md) — accepted — hook, filtri e firme attivi, solo dopo aver mostrato i programmi del repository
- [0015 — Annulla torna a copie esatte, o si rifiuta](pages/0015-annulla-con-copie-esatte.md) — accepted — byte dei file fra gli oggetti di `git`, mai sopra a lavoro nuovo
- [0016 — Un'operazione in pausa si legge dal repository](pages/0016-operazioni-in-pausa-lette-dal-repository.md) — accepted — vale anche per ciò che è iniziato dal terminale; le modifiche d'intralcio le mette da parte Talea
- [0017 — Un'unione si calcola prima, e si applica in un passo solo](pages/0017-unioni-calcolate-prima.md) — accepted — `git merge` non torna più indietro da sé, cancellando ciò che uno stash non contiene
- [0018 — La rete ha un turno suo, e le credenziali restano quelle di git](pages/0018-la-rete-ha-un-turno-suo.md) — accepted — si lavora mentre si scarica; una password arriva a `git` da un canale privato
- [0019 — Un pull toglie solo ciò che intralcia](pages/0019-un-pull-toglie-solo-cio-che-intralcia.md) — accepted — finisce quando le modifiche locali sono di nuovo al loro posto
- [0020 — Un push non forza mai da solo](pages/0020-un-push-non-forza-mai-da-solo.md) — accepted — sovrascrivere è un'operazione a parte, che dice quale commit si aspetta di trovare
- [0021 — Un clone fatto a passi, invece di `git clone`](pages/0021-un-clone-a-passi-propri.md) — accepted — interrompendolo non resta nulla, e i file che mancano non costano lo scaricamento
- [0022 — Un codice da confermare sul sito, e i token solo nel portachiavi](pages/0022-un-codice-da-confermare-e-i-token-nel-portachiavi.md) — accepted — nessun segreto nel programma, un rinnovo alla volta, un token va solo al suo server
- [0023 — Una pull request vale per ciò che si è visto](pages/0023-una-richiesta-vale-per-cio-che-si-e-visto.md) — accepted — approvare e unire portano con sé quel commit; ciò che arriva non avvia nulla
- [0024 — I branch di un remoto hanno il nome che dice lui](pages/0024-i-branch-di-un-remoto-hanno-il-nome-che-dice-lui.md) — accepted — fra due branch che il disco confonde serve una prova, se no non se ne scarica nessuno
- [0025 — L'interfaccia parte in inglese](pages/0025-l-interfaccia-parte-in-inglese.md) — accepted — la lingua si sceglie nelle impostazioni, e un testo scritto fuori dai file di traduzione ferma il controllo
- [0026 — Un conflitto si compone dalle versioni nello stage](pages/0026-i-conflitti-si-compongono-dalle-versioni-nello-stage.md) — accepted — non dai segni nel file; il risultato si scrive in un campo di testo, senza librerie

## Proposed

## Superseded / deprecated
