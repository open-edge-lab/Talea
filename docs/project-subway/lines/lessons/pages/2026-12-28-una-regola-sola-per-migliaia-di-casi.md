---
title: Una regola sola, provata su migliaia di casi, trova ciò che le revisioni non vedono
date: 2026-12-28
categories: [process]
tags: [prove, perdita-di-dati]
status: active
links: { related: [decisions/0019-un-pull-toglie-solo-cio-che-intralcia, lessons/2026-12-26-le-correzioni-vanno-riviste, lessons/2026-12-28-l-eccezione-di-una-prova-nasconde-un-difetto, lessons/2027-01-02-un-attesa-fissa-non-dice-che-git-ha-finito, reports/2026-12-28-prove-del-pull] }
---

# Una regola sola, provata su migliaia di casi, trova ciò che le revisioni non vedono

## Symptom

Dopo cinque revisioni indipendenti e centinaia di prove scritte a mano, il pull con lavoro non ancora in un commit
perdeva ancora qualcosa: una rinomina in stage, una cartella al posto di un file, una riga salvata durante un Annulla.

## Root cause

Una prova scritta a mano controlla il risultato che chi la scrive ha già immaginato. I difetti rimasti stavano negli
incroci: un tipo di modifica, un tipo di arrivo, un tipo di storia, un guasto in un certo istante.

## How to recognize it in the future

Un'operazione con tre o più dimensioni indipendenti, e una regola che deve valere sempre, qualunque sia il risultato.

## Fix

- **Si controlla la regola, non il risultato.** Ogni parola scritta è unica, e si sa di chi è: dopo ogni passo deve
  trovarsi da qualche parte. Il risultato giusto di ogni caso non serve conoscerlo.
- **I casi si generano.** Tutte le combinazioni, sequenze casuali ripetibili da un numero, e lo stesso lavoro interrotto
  a ognuno dei suoi passi.
- **I guasti nascono dentro il prodotto** (`talea-git/src/faults.rs`), non attorno: si sa a quale passo accadono, e il
  passo dopo è un altro caso.

**Ripetere gli stessi numeri non basta.** Le sequenze casuali erano passate tutte, due volte. Al terzo giro, con numeri
mai usati, una su novanta ha perso tre righe: uno stash nato sopra a un commit, il commit annullato, lo stesso stash
ripreso. Tre revisioni avevano letto quel codice. I numeri di prima dicono se qualcosa si è rotto, quelli nuovi trovano
ciò che non andava già: a ogni giro servono tutti e due.

**Un difetto dice anche che cosa manca alle prove.** Quella correzione era incompleta: con un file rinominato dentro lo
stash le righe sparivano ancora. Le prove non potevano accorgersene, perché nessuno dei due colleghi rinominava un file
senza registrarlo. Dopo ogni difetto ci si chiede quale azione lo ha reso possibile, quali le somigliano, e si
aggiungono quelle.

**Prevedere che cosa farà un altro programma non basta: si controlla dopo.** La prima correzione elencava i casi in cui
git avrebbe riscritto un file senza perdere nulla. Ne mancava uno, e poi un altro. Adesso si guarda il risultato: se un
file tolto per fare posto non è tornato identico si rimette tutto com'era. Il codice è più corto, e copre anche i casi a
cui nessuno ha pensato.

**Un controllo vale per ciò che guarda.** I file fuori da uno sparse checkout sono sfuggiti lo stesso: Talea non li
aveva tolti, quindi non si chiedeva se fossero tornati. Per tre letture di fila il revisore ha trovato un caso in più,
finché si è guardato il posto dove ogni file deve arrivare invece di quello da cui parte.

**Chi corregge ripete tutte le prove, non quelle vicine.** Due controlli nuovi scambiavano per estranei dei file che lo
stash rimetteva: uno che cambia solo le maiuscole, uno dentro una cartella nata al posto di un file. Le trenta prove
attorno passavano tutte. Li ha trovati la suite intera, e su Windows: su Linux il primo non può succedere.

**Una dimensione provata a turno lascia dei buchi che si spostano.** Per ogni guasto l'utente a volte annullava e a
volte andava avanti, un passo sì e uno no: provarle entrambe durava il doppio. Una correzione ha aggiunto un passo, i
turni si sono scambiati, ed è uscito un difetto che c'era già da giorni: un'unione conclusa dal terminale un attimo
prima di Talea, con parole che Annulla faceva sparire. Prima di una versione si provano tutte e due (`BOTH=1`).

**Una serie che non si lancia resta indietro.** In due giorni il prodotto aveva imparato ad avvisare di un file corretto
a mano, a tenere ciò che si era composto, a rifiutare un conflitto già finito. L'utente simulato no, e alla corsa dopo
ogni novità è sembrata una perdita. Un allarme falso non si spegne con un'eccezione: si insegna all'utente simulato a
leggere ciò che Talea risponde, e si pretende che sia vero. Così la regola diventa più stretta, e trova anche l'avviso
che manca. Chi aggiunge una risposta a un'operazione lancia subito un pezzo di ogni serie.

Tre errori da non ripetere, tutti della prova e non del prodotto:

- Un guasto può colpire le letture che fa la prova stessa: il conto dei passi deve contare solo quelli di Talea.
- Una regola troppo severa segnala come persa una riga a cui l'utente ha rinunciato scegliendo l'altra versione. Va
  scritto che cosa accetta di perdere chi sceglie, prima di guardare i risultati.
- Simulare una chiusura con un `panic` fa partire i distruttori, che una chiusura vera non fa partire: i file temporanei
  sparivano, e il caso peggiore non si vedeva.
