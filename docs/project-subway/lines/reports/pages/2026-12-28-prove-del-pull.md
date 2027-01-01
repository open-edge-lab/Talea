---
title: Le prove contro la perdita di lavoro nel pull
opened_date: 2026-12-27
closed_date: 2026-12-29
area: backend
tag: [pull, prove, perdita-di-dati]
status: risolta
segnalata_da: Andrea
links: { related: [decisions/0019-un-pull-toglie-solo-cio-che-intralcia, decisions/0016-operazioni-in-pausa-lette-dal-repository, features/2026-12-28-remoti, lessons/2026-12-28-una-regola-sola-per-migliaia-di-casi, lessons/2026-12-28-l-eccezione-di-una-prova-nasconde-un-difetto, lessons/2026-12-26-le-correzioni-vanno-riviste] }
---

# Le prove contro la perdita di lavoro nel pull

L'utente ha chiesto prove estese sul caso più frequente in un team: più persone sullo stesso branch, e del lavoro non
ancora in un commit quando arriva il momento del pull. Questo è il resoconto: quante sono, quante sono fallite, che cosa
è stato corretto.

## La regola

Dopo ogni operazione ogni riga scritta da qualcuno si ritrova nella cartella, in stage, in un commit o in uno stash che
Talea mostra. E fra le modifiche dell'utente non compare mai qualcosa che toglie il lavoro di un collega. Ogni riga
scritta nelle prove è unica: se una sparisce si sa quale, e una prova che fallisce si ripete identica.

## Che cosa fanno i due colleghi simulati

Scrivono, mettono in stage, registrano, ricevono, inviano, mettono da parte e annullano, in un ordine a caso che si può
ripetere identico. Nelle storie più larghe fanno anche ciò che succede meno spesso:

- correggono commit già inviati, e copiano quelli del collega prima di riceverli;
- spostano file, con o senza registrarlo;
- lavorano in un branch proprio, e poi lo uniscono o ci ripartono sopra;
- tengono più stash insieme, o ne riprendono uno tenendone la copia;
- cominciano un pull o annullano un commit dal terminale;
- chiudono Talea mentre c'è un conflitto da risolvere.

Alla fine si scambiano tutto: devono avere gli stessi file, con le righe di entrambi.

## Quante sono

| Prove | Casi alla fine | Con un problema alla fine | Trovati e corretti lungo la strada |
|---|---:|---:|---|
| Tutte le combinazioni fra lavoro locale e modifiche in arrivo | 1.638 | 0 | 4 |
| Due colleghi simulati, storie casuali di 40 passi | 120 | 0 | 1 |
| Qualcosa va storto a ogni passo | 3.562 | 0 | 126 casi, da una decina di cause |
| Unioni vere di un progetto pubblico | 790 | 0 | nessuno in Talea, uno nella prova |
| Rete, strumenti di un team, invio e clone | 57 | 0 | |
| Dall'interfaccia, nel browser e nella finestra | 43 | 0 | 2 |

In tutto 6.210. Una parte delle serie lunghe ha girato prima delle ultime correzioni, che riguardano casi rari di uno
stash ripreso. La suite di ogni giorno e le prove dell'interfaccia sono state ripetute per intero dopo.

La suite di ogni giorno passa su Windows con Git 2.37.2 e 2.56.1 (966 prove in Rust), e su Linux con la 2.39.2 (868,
senza il servizio e la finestra). Dell'interfaccia ce ne sono altre 244. macOS manca: servono i computer di GitHub,
fermi per la fatturazione.

## Che cosa è stato corretto

**Nel pull.**

- Un file in stage e poi rinominato, un file solo annunciato (`git add -N`), una cartella al posto di un file in stage:
  si perdeva la versione in stage, o l'unione non partiva.
- In un file che il team fa unire a un programma suo la modifica non registrata spariva, e il pull rispondeva "fatto".
  Capita con `merge=ours`, che si usa per i file di lock e di configurazione. Lo fa `git`, anche dal terminale.
- Due modifiche che differiscono solo per i fine riga lasciavano uno stash di troppo.
- Rinunciando a un pull, un commit creato intanto dal terminale restava fuori dal branch.
- "Fatto" eliminava lo stash anche se dal terminale si era ricominciato da capo. È stato il più tenace: quattro strade
  diverse, trovate in tre revisioni.

**Nelle operazioni in pausa**, che un pull usa.

- Una riga salvata proprio mentre si abbandonava un'unione, si saltava un commit o si annullava, spariva. Git torna
  indietro riscrivendo tutto: adesso i file li toglie Talea, dopo aver guardato che cosa contengono.
- Ciò che si era scritto a mano nei conflitti spariva abbandonando: ora finisce in uno stash.
- Un rebase lasciava fuori in silenzio un commit rimasto vuoto.
- Talea chiusa a metà di un abbandono lasciava un'unione che sembrava pronta da concludere, senza il lavoro del collega.

**Riprendendo uno stash.** Sono i difetti trovati per ultimi, e c'erano già nella 0.2.0. Git risponde che è andata bene,
e lo stash viene eliminato:

- se nel frattempo si era annullato il commit su cui era nato, sparivano le righe di quel commit;
- un file ignorato riscritto dopo, come `.env`, veniva coperto da quello vecchio;
- fuori da uno sparse checkout un file non tornava sul disco: con qualcosa in stage, con un conflitto altrove, o se un
  collega l'aveva rinominato;
- di un notebook a cui un filtro toglie i risultati tornavano quelli vecchi, e sparivano quelli nuovi;
- dove le maiuscole non si distinguono, `Local.env` copriva il `local.env` che un commit aveva registrato intanto.

Il primo lo ha trovato una sola storia su novanta dei due colleghi simulati, al terzo giro e con numeri mai usati prima.
La correzione non bastava: rileggendola è emerso il caso dei file rinominati, e una revisione indipendente ha trovato
gli altri. Da allora Talea non cerca più di prevedere che cosa farà git. Controlla dopo: se un file tolto per fare posto
non è tornato identico rimette tutto com'era, e dice quale.

Anche queste correzioni hanno avuto bisogno di una revisione. Una toglieva le righe di un collega, un'altra lasciava
nello stash le modifiche a un file che cambia solo le maiuscole: la prima l'ha vista il revisore, la seconda la suite di
ogni giorno su Windows. Il revisore le ha rilette sette volte, fino ad approvarle.

**Nell'invio.** Un repository preparato da altri poteva mandare i commit a un server diverso da quello mostrato.

## Ripetute dopo l'editor dei conflitti

Il 1 gennaio 2027, sul codice della 0.5.0: con i conflitti composti anche riga per riga, e con tutte e due le reazioni
dell'utente a ogni guasto.

| Prove, su Linux | Casi | Righe perse |
|---|---:|---:|
| Qualcosa va storto a ogni passo | 10.890 | 0 |
| Tutte le combinazioni fra lavoro locale e modifiche in arrivo | 1.638 | 0 |
| Unioni vere di un progetto pubblico | 790 | 0 |
| Due colleghi simulati, 80 storie con numeri mai usati | 190 | 0 |

In tutto 13.508. Ci sono stati quattro tipi di allarme, tutti delle prove: da una corsa all'altra il prodotto era
cambiato, e l'utente simulato no.

- Componeva sopra a un file corretto a mano, ignorando l'avviso. Ora lo unisce a mano, ma solo se Talea lo avvisa: un
  avviso che manca risulta ancora come una perdita.
- Prendeva per un residuo lo stash in cui Talea, annullando, tiene ciò che si era composto. Ora quel testo si deve
  ritrovare identico, e Talea deve dirlo.
- Chiedeva di riaprire un conflitto già finito, che l'interfaccia non offre più. Ora annulla, come farebbe chiunque. Che
  lì si possa annullare non lo diceva nessuna prova: adesso c'è.
- In 16 casi il guasto colpiva una lettura della prova stessa. Corretta, sono stati rifatti.

## Limiti noti

- Con le patch, e con `rebase.backend = apply`, a tornare indietro è `git`: un file salvato in quell'istante può ancora
  sparire.
- Con `merge=ours` un rebase tiene la versione arrivata anche al posto di ciò che è già in un commit: lo decide `git`, e
  Annulla riporta tutto com'era. Un'unione invece tiene la propria.
- Un filtro può togliere dai commit una parte di un file, come fa `nbstripout` con i risultati di un notebook. Se un
  collega ha cambiato lo stesso notebook, dopo il pull quei risultati nella cartella non ci sono più. Dalla 0.4.0 la
  versione sostituita va nel cestino, come quando si scarta un file, e un avviso lo dice.
- Riprendendo uno stash Talea difende quei risultati, ma non se `.gitattributes` manca dal disco: lì li riporta Annulla.
- Git LFS è provato solo con un filtro finto.

## Come si ripetono

`cargo test -p talea-app -- --ignored`, da dividere con `PART=0/4`: durano ore. Vedi
`crates/talea-app/src/operations/tests/pulling/many.rs`. Con `SCENE` si sceglie una scena, con `ONLY` una parte del nome
del caso, con `BOTH=1` si provano tutte e due le reazioni a un guasto.
