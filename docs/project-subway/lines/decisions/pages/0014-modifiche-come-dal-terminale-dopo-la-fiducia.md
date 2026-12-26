---
title: 0014-modifiche-come-dal-terminale-dopo-la-fiducia
date: 2026-12-26
deciders: [Andrea]
tags: [sicurezza, git]
status: accepted
links: { related: [roadmap/2026-12-25-fase-2-modifiche-locali, decisions/0002-git-installato-come-motore, decisions/0008-lettura-sicura-dei-repository-non-fidati, decisions/0015-annulla-con-copie-esatte, decisions/0016-operazioni-in-pausa-lette-dal-repository, lessons/2026-12-26-git-entra-nei-repository-annidati], enables: [features/2026-12-26-modifiche-locali-e-storia] }
---

# 0014 — Le modifiche si comportano come dal terminale, dopo la fiducia

## Context

Le letture non avviano mai i programmi di un repository (decisione 0008). Un commit invece deve far
partire gli hook, i filtri di Git LFS e la firma: senza, un commit fatto con Talea sarebbe diverso da
quello fatto dal terminale.

## Decision

- I comandi che modificano passano da un avvio diverso, `ChangingGit`: `PATH` completo, hook, filtri e
  firme attivi, nessuna variabile `GIT_DIR` che passerebbe agli hook.
- Prima della prima modifica Talea chiede se ci si fida, mostrando che cosa il repository può avviare. Se
  non c'è nulla non chiede nulla. `repo.filters` è diventata `repo.programs`.
- Un comando partito va fino in fondo anche se la finestra si chiude, e chiudendo Talea si aspetta fino a 30
  secondi. Si può interrompere solo quando crea un commit solo: mentre lavora un hook non è ancora cambiato
  nulla.
- Quando `git` ha finito non si aspetta chi ha ereditato il suo output: un hook può lasciare acceso un
  programma.
- Com'è andata lo dice lo stato del repository, riletto alla fine. Il testo di `git`, in inglese
  (`LANGUAGE=en`), serve solo a spiegare: i codici di uscita cambiano da una versione all'altra, e un hook può
  scrivere qualsiasi frase.

### Che cosa si mostra

- **Ogni impostazione che non è sicuramente innocua**, non un elenco di quelle pericolose: quelle nuove di
  `git` compaiono da sole. Le innocue stanno in `settings/harmless.rs`.
- Anche le impostazioni dei file inclusi, comprese le condizioni (`includeIf`) che oggi non valgono.
- Gli hook, riconosciuti anche dal contenuto: se uno cambia, si torna a chiedere.
- I comandi di un'operazione in pausa (`exec`, strategie), che un archivio può contenere già pronta.

### Quanto vale il sì

- Vale per ciò che si è visto. Le approvazioni si sommano: passando da un branch all'altro non si ripete la
  stessa domanda.
- Si controlla quando arriva il turno della modifica, non quando viene chiesta: fra i due un'altra può aver
  cambiato il repository.
- Se l'operazione porta su un altro commit si controlla di nuovo. Ciò che quel branch porta con sé (hook fra
  i suoi file, impostazioni condivise) resta spento fino alla domanda successiva.

### Che cosa non parte mai

- I programmi di un **repository dentro il repository**: ha una configurazione sua, che nessuno ha visto. Le
  versioni recenti di `git` ci entrano perfino durante un'unione.
- Un programma indicato come indirizzo da cui scaricare gli oggetti mancanti.
- Un hook scritto in `.git` da un file del repository con un nome come `git~1`.

## Alternatives considered

- **Hook spenti**: più sicuro, ma un commit salterebbe controlli su cui il gruppo conta.
- **Chiedere la fiducia sempre, anche senza programmi**: una domanda in più in quasi ogni repository.
- **Fidarsi dei codici di uscita**: con Git 2.37.2 su Windows `git switch` risponde 0 anche se non è
  riuscito a sostituire un file.
- **Elencare le impostazioni pericolose**, come faceva la prima versione: la revisione ne ha trovate altre in
  un pomeriggio, e ogni versione di `git` ne aggiunge.
- **Chiedere di nuovo appena un branch porta qualcosa di diverso**, a metà dell'operazione: il cambio di
  branch è già avvenuto. Meglio finirla con tutto spento.

## Consequences

- Ogni modifica costa un comando in più, circa 35 ms, per controllare che i programmi siano ancora quelli
  approvati.
- Passando a un branch con hook propri, il primo `post-checkout` non parte.
- Un'impostazione insolita ma innocua fa comparire la domanda una volta di troppo: è il lato giusto in cui
  sbagliare.
- L'editor per i conflitti è quello scelto dall'utente in `git`, mai quello indicato dal repository. Fra
  gli altri si sceglie solo tra quelli trovati sul PC: un comando qualsiasi permetterebbe a chi usa
  un'interfaccia di avviare ciò che vuole.
