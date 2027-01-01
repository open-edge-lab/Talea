---
title: 0026-i-conflitti-si-compongono-dalle-versioni-nello-stage
date: 2026-12-31
deciders: [Andrea]
tags: [ui, conflitti]
status: accepted
links: { related: [roadmap/2026-12-25-fase-4-conflitti, decisions/0010-differenze-senza-editor, decisions/0016-operazioni-in-pausa-lette-dal-repository, lessons/2026-12-31-fra-un-controllo-e-il-comando-ci-sta-un-rebase, lessons/2026-12-31-un-registro-nel-repository-lo-scrive-chiunque], enables: [features/2026-12-31-editor-dei-conflitti] }
---

# 0026 — Un conflitto si compone dalle versioni nello stage, e il risultato si scrive in un campo di testo

## Context

Per tenere qualcosa di una versione e qualcosa dell'altra serviva un altro programma. Mancavano tre risposte: da dove
prendere ciò che si scontra, chi scrive il file, e con che cosa si modifica il risultato.

## Decision

- **Che cosa si scontra** lo calcola il motore dalle tre versioni nello stage. `git diff` dice dove cambiano, e le parti
  si uniscono come fa `git merge-file`. Ogni riga porta con sé il suo fine riga: rimesse insieme danno il file, byte per
  byte.
- **Chi scrive** è il motore, con lo stesso percorso di chi sceglie una versione intera: copia, sostituzione, Annulla.
  Scrive solo se versioni, file e operazione sono ancora quelli visti, riconosciuti da un'impronta.
- **File e stage cambiano insieme**, mentre `git` tiene già prenotato lo stage: prima si controlla che dal terminale
  nessuno sia andato avanti, poi si scambia il file, poi `git` riceve le voci da scrivere. Un commit che comincia
  proprio allora si rifiuta, e non registra il file a metà strada.
- **Il risultato è un campo di testo per ogni parte**, trasparente, sopra allo stesso testo colorato. Cursore,
  selezione e tastiera sono quelli del browser; Annulla riguarda scelte e testo insieme.
- **La bozza** sta nell'interfaccia finché Talea è aperta, e vale solo per quelle versioni: dopo un commit di un rebase lo
  stesso file ne ha altre, e una bozza sua. Resta anche aprendo un altro repository. Prima di concludere l'operazione, o
  di chiudersi, Talea chiede; con la finestra lo fa una domanda del sistema, che c'è anche se la pagina si è bloccata.
- **Una riga scritta va a capo come quelle vicine.** Se le due versioni vanno a capo in modo diverso, il risultato può
  averne due: Talea lo dice, e con un clic diventa uno. Accanto a due versioni che sembrano uguali c'è scritto perché si
  scontrano.

## Alternatives considered

- **Leggere i segni nel file** (`<<<<<<<`): possono far parte del testo, e l'utente può averli già toccati.
- **CodeMirror o Monaco**: portano ricerca e selezioni multiple, ma pesano più di tutta l'interfaccia. Il campo di testo
  regge 2.000 righe in un pezzo solo: un tasto costa circa 25 ms.
- **`contenteditable`**, come nel prototipo: ogni browser ci mette del suo, e l'annulla si perde a ogni ridisegno.
- **Un testo solo per tutto il risultato**: non si saprebbe più quale parte è di quale scontro.

## Consequences

- Fra due parti del risultato non si può selezionare. Con le frecce si passa dall'una all'altra.
- Il testo sotto deve essere identico a quello del campo: stesso carattere, nessuna legatura, nessun grassetto. Un
  gruppo di righe con `content-visibility` ha un livello suo: senza dare un livello anche al campo, lo copre.
- Oltre 1.500 righe si disegnano solo quelle vicine a ciò che si vede, e la ricerca del browser non trova le altre.
- Un ritorno a capo senza `\n` il campo lo cambierebbe: quelle righe si prendono da una versione, ma non si modificano.
- Limiti che restano. Un editor che tiene aperto il file, e ci scrive qualche istante dopo la fine di una scelta,
  scrive in quello di prima. E dove il disco non distingue le maiuscole due nomi come `Readme.txt` e `README.txt` sono
  un file solo: eliminandone uno dalla cartella sparisce anche l'altro, come con `git`, ma lo stage lo ha ancora.
- Riaprendo un conflitto `git` cerca le righe in comune in un modo diverso da quando unisce due commit. Se così lo
  scontro sparisce, l'editor dice a torto che il file è stato corretto a mano. È successo una volta su 900, con testi a
  caso pieni di righe uguali.
- Avviare un programma costa circa 10 ms, e gli altri intanto aspettano. Perciò un conflitto si legge con sei comandi, a
  gruppi: il confronto fra le due versioni si chiede solo se uno scontro si può dividere, e ciò che avrebbe scritto
  `git` solo se il file mostra altro.
