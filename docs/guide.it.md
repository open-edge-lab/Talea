# Guida

[English](guide.md)

Che cosa si può fare oggi con Talea, e che cosa aspettarsi.

## Clonare

**Clona un repository…** è nella schermata iniziale, e nel menu che si apre dal nome del repository. Servono un
indirizzo (`https://…`, `git@…` o una cartella del PC) e la cartella in cui metterlo. Con un account collegato
trovi i tuoi progetti, dal più recente, e li cerchi per nome. Se interrompi mentre scarica, sul disco non resta
nulla.

Può arrivare tutta la storia e mancare qualche file, per esempio se il server di Git LFS non risponde. Il
repository resta: i file che mancano sembrano eliminati, e scartando quelle modifiche si riprova.

Se il tuo Git ha falle note nel clone, Talea ti avvisa. Dalla versione 2.56.1 sono corrette.

## Account di GitHub e GitLab

Il pulsante in alto a destra collega un account. Talea mostra un codice e apre la pagina del servizio: scrivilo e
conferma lì. La tua password non la vede mai. Riceve un permesso e lo tiene nel portachiavi del computer. Scollegando
l'account Talea lo dimentica: per togliere il permesso del tutto c'è la pagina del sito, che Talea ti apre.

Con un account collegato:

- cloni scegliendo fra i tuoi progetti;
- Git lo usa per ricevere e inviare, se non conosce già una tua password;
- vedi le [pull request](#pull-request), e chi scrive i commit ha la foto del suo account. Chi non ne ha una resta con
  le iniziali. Le foto arrivano solo dal server dell'account.

Conferma solo un codice che Talea ti ha appena mostrato: se te lo manda qualcun altro, ignoralo.

Per un server GitLab aziendale, o se la tua organizzazione su GitHub non ha approvato Talea, collegati con un token
personale. Se quel GitLab è solo una cartella di un server, come `https://example.com/gitlab`, l'account serve per le
merge request ma non per Git, che potrebbe consegnarlo anche alle pagine di altri: lì continua a chiederti la password.

Per ora c'è posto per un account su ogni server.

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

## Ricevere

**Pull** scarica i commit nuovi del branch che segui e li unisce al tuo. Gli altri branch e i tag arrivano subito dopo:
se il server non risponde, o chiede ogni volta una password, Talea te lo dice. Se fare un'unione o un rebase lo dice la
configurazione di Git, altrimenti è un'unione; la freccia accanto permette di scegliere, o di scaricare soltanto. Mentre
scarica puoi continuare a lavorare, o interrompere.

**Le modifiche che non hai ancora in un commit** non richiedono nulla prima. Talea:

1. guarda quali dei tuoi file sono d'intralcio, e mette da parte solo quelli;
2. unisce i commit arrivati;
3. rimette le tue modifiche al loro posto, in stage e fuori.

Se tu e un collega avete cambiato le stesse righe, una striscia in alto elenca i file: tieni le tue
modifiche, quelle arrivate, o uniscile riga per riga. Le tue restano anche in uno stash finché non premi
"Fatto". "Annulla il pull" riporta tutto a prima, e così `Ctrl Z` dopo un pull riuscito: ciò che avevi scritto
per unirle lo ritrovi in Stash.

- Se arriva un file che hai fra gli ignorati, come `.env`, il pull non parte e ti dice quale spostare.
- Se qualcuno ha riscritto il branch remoto, Talea lo dice prima di unire: altrimenti tornerebbero i commit
  che erano stati tolti.
- Alcuni filtri tolgono dai commit una parte dei file: `nbstripout`, per esempio, i risultati di un notebook. Quando
  uno di quei file viene sostituito la versione di prima va nel cestino, perché Git non saprebbe restituirla. Vale per
  ogni operazione, non solo per il pull.
- Finché la guardi, Talea controlla ogni 5 minuti se c'è qualcosa di nuovo. Comincia dopo la prima volta che
  usi il remoto in quel repository, e si spegne dal menu accanto a Pull.

## Inviare

**Push** invia i tuoi commit. La prima volta chiede dove pubblicare il branch, e con che nome.

- Se nel remoto ci sono commit che non hai, non invia nulla: te li mostra, e propone "Pull, poi Push".
- Se il repository è configurato per inviare altrove, o a più indirizzi insieme, prima te li mostra. Se i remoti
  sono più di uno lo fa comunque, la prima volta. Se non li riconosci non inviare: chi ha preparato il
  repository riceverebbe il tuo lavoro.
- Se hai corretto dei commit già inviati, propone di sovrascrivere il branch remoto e mostra che cosa
  sparirebbe. Se nel frattempo qualcuno invia altro, si ferma.
- I tag si inviano dal menu accanto a Push, o con il tasto destro su uno di loro. Il tasto destro su un branch
  remoto permette di eliminarlo per tutti.
- Un push non si può annullare: i commit sono già sul computer di altri.

## Pull request

Se il repository è su GitHub o su GitLab, sopra i branch trovi quelle aperte, che GitLab chiama merge request. Un punto
segna quelle che aspettano la tua revisione, e accanto si vede come vanno i controlli. Se lavori in un fork sono quelle
del progetto da cui nasce, e puoi passare alle tue.

Scegliendone una, a destra leggi la descrizione, i controlli, le revisioni e i file che cambia: si aprono come quelli di
un commit. Da lì puoi:

- **provarla**: Talea passa al suo branch, anche se arriva dal fork di qualcun altro. Se qui quel nome è già di altri
  commit usa un branch con il numero della richiesta, come `pr/12`. Se porta con sé dei programmi, come un hook, non
  partono finché non li hai visti;
- **approvarla**, **chiedere modifiche** o **commentare**. La revisione vale per i commit che stai guardando;
- **unirla**, con un'unione, in un solo commit o con un rebase, secondo ciò che permette il progetto. Avviene sul
  servizio e vale per tutti, quindi Annulla non può tornare indietro.

Provi, approvi e unisci sempre e solo ciò che hai visto. Se mentre guardi una richiesta arrivano altri commit, o viene
mandata in un altro branch, Talea te lo dice e aspetta che tu li abbia guardati.

Con **+** proponi il branch su cui lavori. Titolo e descrizione partono dai tuoi commit; scegli dove unirlo, a chi
chiedere una revisione, e se è ancora una bozza. Se nel remoto manca qualcosa, prima lo invia.

I commenti alle singole righe si leggono e si scrivono ancora sul sito: "Apri su GitHub" ti ci porta.

## Remoti

Nel pannello a sinistra, **Remoti** elenca gli altri posti in cui si trova il repository. Con `+` ne aggiungi
uno, con il tasto destro lo rinomini, ne cambi l'indirizzo o lo rimuovi. Il tasto destro su un tuo branch
permette di scegliere quale branch remoto segue.

Su Windows e macOS due branch che cambiano solo per le maiuscole, come `Main` e `main`, per Git sono lo stesso file.
Talea scarica quello principale, o quello che segui. Se non può sapere quale sia il tuo non ne scarica nessuno, perché
uno potrebbe passare per l'altro: accanto al remoto leggi quali sono. Per vederli, uno va rinominato nel remoto. Se un
branch remoto perde il suo posto, i suoi ultimi commit restano per tre mesi: dal terminale li elenca
`git for-each-ref refs/talea/kept`.

**Password e chiavi** sono quelle che Git usa già: Git Credential Manager, il portachiavi, l'agente SSH, e poi
l'account collegato. Se mancano le chiede Talea, e le passa a Git senza scriverle in un indirizzo, nel log o in un
file. GitHub non accetta la password dell'account: serve un account collegato, o un [token personale][token]. La prima
volta che ti colleghi a un server SSH, confronta l'impronta con quella che il servizio pubblica.

Se scrivi una password dentro l'indirizzo, Talea la toglie da lì e la usa finché resta aperta. Un remoto può anche
essere una cartella di questo computer: se non l'hai scelta tu compare nella domanda sulla fiducia, perché Git
avvierebbe i suoi hook.

[token]:
https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/managing-your-personal-access-tokens

## Conflitti

Quando due versioni di un file si scontrano, una striscia in alto dice che cosa manca, e a destra trovi i file da
risolvere. Con un clic su uno si apre l'editor dei conflitti: le due versioni affiancate, e sotto il risultato.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/conflict-dark.png">
  <img src="images/conflict-light.png" alt="L'editor dei conflitti: le versioni dei due branch affiancate, e sotto il risultato">
</picture>

- Ciò che ha cambiato una parte sola è già unito, e ha il colore del suo branch.
- Dove si scontrano, prendi le righe di una parte, di tutte e due o di nessuna: viene prima quella che prendi per prima.
  Un clic su una riga prende solo quella. "Com'era prima" mostra quelle righe prima che le due parti le cambiassero.
- Nel risultato puoi scrivere, ovunque. `Ctrl Z` toglie una scelta, o ciò che hai appena scritto.
- Se due versioni sembrano uguali, accanto c'è scritto perché si scontrano: come vanno a capo, o come finisce il file.

Quando ogni scontro è deciso, salva: il file è segnato come risolto e si apre il prossimo. Se una parte ha eliminato il
file, scegli se tenerlo. Di ciò che non è testo, è enorme o sta altrove grazie a Git LFS si sceglie una versione intera.

| Tasto | Che cosa fa |
|---|---|
| `Spazio`, `Tab` | prende le righe di una parte, passa all'altra |
| `↑` `↓` `←` `→` | si muovono fra le righe: `Invio` ne prende una |
| `Alt ↓`, `Alt ↑` | scontro successivo, scontro precedente |
| `Ctrl Invio` | salva |
| `Esc` | torna al grafo |

Ciò che hai scelto resta finché Talea è aperta, anche se vai a guardare altro o apri un altro repository. Finché non lo
salvi, l'elenco dice "Bozza non salvata", e Talea te lo ricorda prima di concludere l'operazione o di chiudersi. Se avevi
già corretto il file a mano, l'editor te lo dice: salvando sostituisci il tuo testo, e Annulla lo rimette.

Senza aprire un file puoi anche:

- tenere la versione di uno dei due branch, chiamati per nome. Vale dove si scontrano: ciò che hanno cambiato
  entrambi altrove, nello stesso file, resta. Premila di nuovo per cambiare idea;
- aprirlo nel tuo editor, salvarlo e scegliere "Segna come risolto".

Alla fine completi l'operazione, oppure la abbandoni
e il branch torna com'era prima di cominciare: ciò che hai scritto nei file in conflitto lo ritrovi in Stash,
le altre modifiche locali restano. Funziona anche per un'unione iniziata dal terminale.

Se in un rebase tieni solo ciò che è arrivato, del tuo commit non resta nulla. Talea te lo dice, e scegli tu se
saltarlo. Anche saltando un commit, ciò che avevi scritto nei suoi conflitti lo ritrovi in Stash.

Un rebase iniziato dal terminale può fermarsi fra un commit e l'altro, per esempio perché un controllo non
riesce. Allora correggi, crea un commit e continua. Se invece lo abbandoni, Annulla ti riporta a quel commit.

Il tuo editor è quello che hai scelto in Git. Se è da terminale, Talea chiede quale usare fra quelli che trova.

## Annulla

`Ctrl Z`, o il pulsante in alto, torna indietro di un passo: branch, stage e file, byte per byte.

- Se nel frattempo è cambiato qualcosa proprio lì, Talea si rifiuta invece di sovrascriverlo.
- Vale finché Talea resta aperta, e solo per ciò che hai fatto con lei. Un push non si annulla.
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

## Impostazioni

L'ingranaggio in alto a destra apre le impostazioni, anche dalla prima schermata.

- **Lingua**: inglese o italiano. Talea parte in inglese, qualunque sia la lingua del PC.
- **Aspetto**: chiaro, scuro o come il sistema.

Ogni scelta vale subito. La finestra e ogni browser ricordano ognuno la propria.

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
