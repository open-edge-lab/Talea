---
title: Due branch di un remoto possono essere lo stesso file
date: 2026-12-29
categories: [software, security]
tags: [git, sicurezza, pull, windows, macos]
status: active
links: { related: [decisions/0019-un-pull-toglie-solo-cio-che-intralcia, decisions/0023-una-richiesta-vale-per-cio-che-si-e-visto, lessons/2026-12-26-una-rinomina-di-sole-maiuscole-e-un-file-solo, decisions/0024-i-branch-di-un-remoto-hanno-il-nome-che-dice-lui] }
---

# Due branch di un remoto possono essere lo stesso file

## Symptom

Su Windows un collega crea nel remoto il branch `Main`, accanto a `main`. Chi segue `main` fa un pull e riceve i commit
di `Main`. Nessun messaggio lo dice. Se `main` è protetto e gli altri branch no, chiunque può inviare può far arrivare
così dei commit che nessuno ha rivisto.

## Root cause

Per il server sono due branch. Qui `git` ricorda ognuno in un file con il suo nome, `refs/remotes/origin/main`, e dove
il disco non distingue le maiuscole i file sono uno solo: vale l'ultimo scritto. Succede su Windows e su macOS.

Dal fetch successivo `git` si rifiuta di aggiornare quel branch, perché legge i nomi da un elenco e il contenuto dal
file, e non li trova d'accordo: `cannot lock ref`. La 2.56 se ne accorge subito, lo dice, e risponde 1 anche se tutto il
resto è arrivato.

Lo stesso con i nomi che hanno un significato: un branch locale chiamato `origin/main` dal terminale prende il posto di
quello del remoto.

## How to recognize it in the future

Un nome che arriva da fuori e diventa un file, o una parte di un comando: branch, tag, cartelle. E la domanda "che cosa
è arrivato?" a cui si risponde rileggendo un nome, invece di chiederlo a chi lo ha scaricato.

Ci sono volute nove revisioni, e ogni volta la correzione di prima lasciava una strada:

1. leggere il commit da unire da un riferimento proprio salva il pull, ma Talea scarica anche da sé, ogni cinque minuti,
   e da lì in poi `origin/main` restava sul commit sbagliato;
2. tenere il branch "che c'era già" premia chi arriva per primo, che può essere proprio lo sconosciuto;
3. il nome che si segue veniva letto dal disco. Basta un branch innocuo, `Release/note`, perché la cartella resti
   scritta così: `release/1.0` si vede come `Release/1.0`, e chi lo apre segue un branch che nel remoto non c'è. Lo
   sconosciuto poi lo crea;
4. guardare che cosa ha scritto `git` e rimetterlo a posto arriva sempre dopo. Se ci si ferma in quel momento resta
   sbagliato, un tag dell'utente è già sparito, e un nome strano, di cui `git` parla a modo suo, faceva scartare tutti
   gli altri;
5. scrivendo i nomi da sé, Talea ricordava quello nuovo anche quando non era riuscita a togliere quello vecchio. Basta
   un branch chiamato `Release/2.0.LOCK`: per il disco è il file con cui `git` prenota quel posto, e da lì in poi non si
   toglie e non si scrive più nulla. Il commit dello sconosciuto restava lì, con il nome del team;
6. a scrivere i nomi non c'è solo Talea. Un editor che scarica da sé ne porta di quelli che lei non ha mai visto, o
   scrive sopra a un branch eliminato: togliendo il suo, Talea ne buttava anche la storia, e con quella gli ultimi
   commit;
7. chi difende da uno sconosciuto può dare fastidio a un team onesto. Con `Fix` e `fix` tutti e due veri, ogni invio
   lasciava nell'elenco un nome in più;
8. per non perdere gli ultimi commit di un branch, Talea scriveva accanto agli altri un nome come `topic-1a2b3c4`. Lo si
   poteva prevedere, bloccare, coprire e spostare, e ogni correzione ne chiedeva altre due;
9. diffidando di ogni branch eliminato che si era spostato, Talea lo riportava dove lo aveva visto lei. Ma chi lavora
   dal terminale sposta branch tutto il giorno: i suoi tornavano al mattino, senza gli ultimi invii.

**Quando un nome può mentire** ci si chiede chi decide ogni indizio che si usa. L'ordine di arrivo, le minuscole e il
modo in cui il disco scrive una cartella li decide chi crea il branch.

**Quando una riparazione ne chiede un'altra**, il difetto è in chi scrive per primo. Qui bastava non lasciar scrivere
`git`.

**Ciò che si ricorda vale solo dopo aver visto che è successo.** Un nome si dà a ciò che si trova sul disco, non a ciò
che ci si voleva mettere.

**Ciò che si vuole proteggere non si mette dove scrive chi attacca.** Per sette revisioni si è discusso di quale nome
dare a quei commit fra i branch del remoto. Bastava tenerli in un posto di Talea, dove nessun remoto scrive: sono
spariti due file di regole, e sei osservazioni su otto.

**Senza una prova non si interviene.** Un'anomalia non è una prova: prima di trattarla come un attacco ci si chiede
quante volte al giorno capita a chi lavora e basta.

**Una difesa va provata anche con chi non c'entra**: due colleghi che usano davvero due nomi simili, un editor che
scarica nello stesso momento, chi tiene le pull request fra i branch del remoto.

## Fix

- **I nomi li scrive Talea.** Chiede al remoto l'elenco, sceglie, scarica i commit indicandoli uno per uno, e scrive i
  nomi alla fine (`talea-git/src/fetch/{download,writing}.rs`). `git fetch` con degli identificatori non tocca nessun
  nome, e se i commit ci sono già non si collega nemmeno.
- **Tutti insieme o nessuno**, con `git update-ref --stdin`. Ogni cambiamento dice che cosa si aspetta di trovare: due
  nomi che il disco confonde in un modo che non si conosceva fanno fallire la scrittura, invece di coprirsi. Se uno non
  si può scrivere si dividono a metà finché non resta lui solo (`reference_changes.rs`).
- **Il nome è quello che dice il remoto.** Talea lo ricorda in `.git/talea-remote-names`: lo mostra, lo segue e lo usa
  anche senza rete. Chi cerca un branch per nome passa da `RemoteNames::find`: chiedendolo a `git` si può ricevere
  l'altro.
- **Fra due branch confusi bastano solo due prove**: uno è il principale del remoto, o un branch locale lo segue. Se no
  **non se ne scarica nessuno**, e l'utente lo legge accanto al remoto.
- **Gli ultimi commit di chi perde il posto stanno altrove** (`fetch/keeping.rs`), in `refs/talea/kept`, per tre mesi.
- **Dopo aver tolto si riguarda** (`fetch/writing.rs`): se in quel posto c'è ancora qualcosa, chi doveva arrivare
  aspetta. Con ogni nome si ricorda il commit, e così si sa se ciò che si trova è ancora lui.
- **Chi non si può scrivere si riconosce prima** (`remote_names/writable.rs`): `.lock` con qualsiasi maiuscola, `head`,
  i percorsi troppo lunghi. Se qualcuno fallisce lo stesso, la volta dopo viene dopo gli altri: tanti nomi strani non
  impediscono a `main` di arrivare.
- **Ciò che non è testo non si chiede**: `ls-remote` lo elenca byte per byte, e basta non ordinarlo.
- **Un pull chiede solo il suo branch**, con il nome esatto.
- Per provare una richiesta il nome del suo branch si usa solo se qui non vuol dire già altro
  (`talea-app/src/requests/confusing_names.rs`): `Main`, `origin/main`, `origin`, `heads/main`, un tag, l'inizio di un
  commit.
- Le prove sono gli attacchi delle revisioni, uno per uno (`operations/tests/names_on_disk/`). Una chiude Talea a ogni
  passo di uno scaricamento. Nel server di prova i branch si aggiungono all'elenco `packed-refs`: come file, nemmeno lì
  ce ne starebbero due.

Resta un limite: ciò che si scarica dal terminale lo scrive solo `git`. Talea rimette a posto alla prima occasione.
