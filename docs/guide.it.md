# Guida

[English](guide.md)

Che cosa si può fare oggi con Talea, e che cosa aspettarsi. Clone, fetch e push arrivano con la prossima
versione: per ora usa il terminale, e Talea mostra il risultato da sola.

## La prima modifica

Aprire un repository non avvia mai i suoi programmi. Prima della prima modifica Talea elenca quelli che
partirebbero, come hook, Git LFS e firme, e le impostazioni che possono avviarne altri, e chiede se ti fidi.
Se non ce ne sono non chiede nulla. Se qualcosa cambia, anche solo passando a un branch con hook diversi, lo
chiede di nuovo, e fino ad allora ciò che è nuovo resta spento.

## Commit

La prima riga del grafo sono le modifiche locali. Scegliendola, a destra trovi i file da mettere in stage e
il messaggio.

- **Stage:** passa sopra un file per vederne i comandi. Se lo stage è vuoto, il commit prende tutto.
- **Solo alcune righe:** apri il file e fai clic sulle righe, con `Maiusc` per un intervallo.
- **Hook:** se ne parte uno lento puoi interrompere il commit. Se rifiuta, leggi perché.
- **Modifica l'ultimo commit:** se lo hai già inviato, Talea ti avvisa.

## Branch e storia

Il tasto destro su un branch, un commit, uno stash o un tag mostra che cosa puoi farne, con accanto il nome
che usa `git`. Il doppio clic su un branch ci passa. Trascinando un branch su un altro scegli se unirli o fare
un rebase: uno dei due dev'essere quello su cui lavori.

Se delle modifiche locali sono d'intralcio, Talea propone di metterle da parte e le rimette al loro posto
alla fine. Se si scontrano con quelle arrivate, restano fra gli stash. Se Talea si chiude a metà, alla
prossima apertura propone di riprenderle.

Non può mettere da parte i file ignorati, né quelli di cui hai nascosto le modifiche a Git (`skip-worktree` o
`assume-unchanged`). Se un'operazione dovesse sovrascriverli non parte, e ti dice quali sono.

Se crei dei commit senza essere su un branch e poi passi altrove, nel grafo non si vedono più: Talea te lo dice,
e Annulla ti riporta lì.

## Conflitti

Quando due versioni di un file si scontrano, una striscia in alto dice che cosa manca. Per ogni file:

- tieni la versione di uno dei due branch, chiamati per nome;
- oppure aprilo nel tuo editor, salvalo e scegli "Segna come risolto".

Puoi cambiare idea premendo di nuovo la versione scelta. Alla fine completi l'operazione, oppure la abbandoni
e il branch torna com'era prima di cominciare: le altre modifiche locali restano. Funziona anche per
un'unione iniziata dal terminale.

Un rebase iniziato dal terminale può fermarsi fra un commit e l'altro, per esempio perché un controllo non
riesce. Allora correggi, crea un commit e continua. Se invece lo abbandoni, Annulla ti riporta a quel commit.

L'editor è quello che hai scelto in Git. Se è da terminale, Talea chiede quale usare fra quelli che trova.

## Annulla

`Ctrl Z`, o il pulsante in alto, torna indietro di un passo: branch, stage e file, byte per byte.

- Se nel frattempo è cambiato qualcosa proprio lì, Talea si rifiuta invece di sovrascriverlo.
- Vale finché Talea resta aperta, e solo per ciò che hai fatto con lei.
- Durante un'unione o un rebase in pausa vale per le scelte sui conflitti e per i file scartati.
- I file nuovi che scarti finiscono anche nel cestino. Se insieme superano 100 MB li ritrovi solo lì.

## Log dei comandi

Il pulsante **Log**, in basso a destra, mostra i comandi Git man mano che Talea li esegue: a quale azione servono,
quanto durano e com'è andata. Se uno viene rifiutato, sotto c'è ciò che hanno risposto Git o l'hook.

- Trascina il bordo in alto per cambiarne l'altezza. Il titolo riduce il log a una barra con l'ultimo comando, e lo
  riapre; la × lo chiude.
- **Modifiche** mostra solo i comandi che possono cambiare il repository, **Tutti** anche quelli che leggono.
- "Uscita 1" non è sempre un errore: un'unione con dei conflitti finisce così, e i comandi che leggono la usano per dire
  "no".
- "+ dati" segna i comandi a cui Talea passa altro oltre a ciò che vedi, come il messaggio di un commit.
- Le password negli indirizzi sono nascoste, e non compaiono le opzioni con cui Talea impedisce a un repository di
  avviare i suoi programmi.
- Valgono gli ultimi 500 comandi per genere, e si dimenticano chiudendo Talea.

## Tasti

| Tasto | Che cosa fa |
|---|---|
| `↑` `↓` | scorre i commit |
| `Invio` | apre il primo file del commit scelto |
| `Esc` | torna indietro |
| `/` | cerca, `Invio` e `Maiusc Invio` passano da un risultato all'altro |
| `Ctrl Invio` | crea il commit mentre scrivi il messaggio |
| `Ctrl Z` | annulla l'ultima modifica |

Su macOS usa `⌘` al posto di `Ctrl`.
