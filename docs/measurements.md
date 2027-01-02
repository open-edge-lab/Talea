# Misure

Peso e tempi delle versioni definitive, da confrontare a ogni fase. Si rifanno così:

```bash
npm run build
npm run build:desktop -- --no-bundle
npm run measure -- <repository>
```

I tempi sono la mediana di 15 ripetizioni e dipendono da quanto il PC è occupato: le righe di
riferimento dicono quanto ci mette `git` da solo nello stesso momento. Le misure lavorano su una
cartella dei dati temporanea e non modificano il repository indicato. Due versioni si confrontano solo alternandole:
[misurate in momenti diversi](project-subway/lines/lessons/pages/2027-01-02-due-versioni-si-misurano-a-coppie.md) una
più lenta può sembrare uguale.

## Fase 4 — 2 gennaio 2027

Stesso PC e stessi repository della Fase 3, con il PC altrettanto libero.

| Dal clic dell'utente, nella finestra | Misurato | Obiettivo |
|---|---:|---:|
| Un conflitto di 2.000 righe si apre, con venti scontri | 169 ms | 200 ms |
| Lo stesso, se si scontrano tutte le righe | 185 ms | 200 ms |
| Un tasto in un pezzo di 2.000 righe | 24 ms | |
| Un file passa in stage | 257 ms | 250 ms |
| Il commit compare nel grafo, senza hook | 482 ms | 600 ms |
| Un commit annullato sparisce dal grafo | 355 ms | 400 ms |
| Un'unione senza conflitti compare nel grafo | 815 ms | 800 ms |
| Prime righe del grafo | 248 ms | 300 ms |
| Storia completa | 689 ms | 1 s |
| Un commit fatto da un altro programma compare dopo | 338 ms | 1 s |
| Scorrimento: fotogrammi in ritardo | 2 su 177 | |

| Un pull, senza contare la rete | Misurato | Obiettivo |
|---|---:|---:|
| 3 commit, nessuna modifica d'intralcio | 863 ms | 800 ms |
| 3 commit che toccano 4 file con modifiche non ancora in un commit | 2,7 s | 2,5 s |
| Annullarlo, modifiche comprese | 2,2 s | |
| Riferimento: `git stash`, `merge` e `stash pop` dal terminale | 1,5 s | |

| Peso | Misurato | Obiettivo |
|---|---:|---:|
| Eseguibile `talea`, interfaccia compresa | 14,3 MB | 15 MB |
| Eseguibile della finestra | 18,4 MB | |
| Memoria del servizio a riposo | 6,0 MB | 30 MB |
| Memoria del servizio con il repository aperto | 12,9 MB | 40 MB |
| Memoria della finestra con il repository aperto, solo Talea | 18,0 MB | |
| Memoria della finestra con il repository aperto, WebView compresa | 292 MB | |

| Tempo del servizio | Misurato |
|---|---:|
| Riferimento: una chiamata a `git` dal terminale | 36 ms |
| Riferimento: `git status` dal terminale | 84 ms |
| Riferimento: la stessa unione dal terminale | 224 ms |
| `repo.open` | 36 ms |
| `repo.status` | 146 ms |
| `refs.list` | 57 ms |

**Un conflitto alla prima misura si apriva in 242-252 ms.** Il motore avviava otto programmi in tre gruppi, uno dopo
l'altro; ora sono sei in due gruppi. In otto misure a PC libero è rimasto fra 164 e 191 ms, e fra 185 e 210 se si
scontrano tutte le righe. Serve un programma in più se dentro uno scontro ci sono almeno quattro righe uguali di fila, e
un altro con lo stile `diff3`. Lì il motore da solo passa da 146 ms a 190-240, e l'obiettivo si supera.

**Un file in stage** era salito a 285 ms. Mentre `git` ha già prenotato lo stage si controlla che il file non sia in
conflitto, e per farlo aspettare gli si consegna più di quanto stia in una pipe: erano 256 KB, che su Windows legge una
lettera alla volta in venti millisecondi. Ne bastano 96. Rispetto alla Fase 3 ne restano in media sei in più, su 32
misure per versione.

**Un'unione supera l'obiettivo di poco, e non per questa fase.** Alternate nello stesso momento, questa versione e quella
della Fase 3 ci mettono lo stesso: 852 e 855 ms, su 24 unioni ciascuna in finestre appena aperte. Il prossimo risparmio
è leggere lo stato dei file mentre si calcola che cosa cambierà, invece che dopo.

**Un pull con modifiche d'intralcio** dura un quarto in meno rispetto alla Fase 3: alternati, 3,3 secondi invece di 4,4,
rete compresa. Manca ancora poco all'obiettivo.

**L'eseguibile è cresciuto di 2,6 MB**, e sotto l'obiettivo ne restano 0,7.

## Fase 3, prima parte — 28 dicembre 2026

Stesso PC e stesso repository della Fase 0: `xllama.cpp`, 13.600 commit e 5.259 file modificati. Le modifiche e i pull
si misurano invece in un repository generato, con 5.000 file. Il PC era libero.

| Dal clic dell'utente, nella finestra | Misurato | Obiettivo |
|---|---:|---:|
| Un file passa in stage | 253 ms | 250 ms |
| Il commit compare nel grafo, senza hook | 451 ms | 600 ms |
| Un commit annullato sparisce dal grafo | 363 ms | 400 ms |
| Un'unione senza conflitti compare nel grafo | 786 ms | 800 ms |
| Prime righe del grafo | 279 ms | 300 ms |
| Storia completa | 722 ms | 1 s |
| Un commit fatto da un altro programma compare dopo | 332 ms | 1 s |
| Scorrimento: fotogrammi in ritardo | 2 su 178 | |

| Un pull, senza contare la rete | Misurato | Obiettivo |
|---|---:|---:|
| 3 commit, nessuna modifica d'intralcio | 800 ms | 800 ms |
| 3 commit che toccano 4 file con modifiche non ancora in un commit | 3,3 s | 2,5 s |
| Annullarlo, modifiche comprese | 2,4 s | |
| Riferimento: `git stash`, `merge` e `stash pop` dal terminale | 1,3 s | |

| Peso | Misurato | Obiettivo |
|---|---:|---:|
| Eseguibile `talea`, interfaccia compresa | 11,7 MB | 15 MB |
| Eseguibile della finestra | 13,7 MB | |
| Programma di installazione della finestra | 4,0 MB | |
| Memoria del servizio a riposo | 7,9 MB | 30 MB |
| Memoria del servizio con il repository aperto | 14,2 MB | 40 MB |
| Memoria della finestra con il repository aperto, solo Talea | 17,3 MB | |
| Memoria della finestra con il repository aperto, WebView compresa | 270 MB | |

| Tempo del servizio | Misurato |
|---|---:|
| Riferimento: una chiamata a `git` dal terminale | 38 ms |
| Riferimento: `git status` dal terminale | 92 ms |
| Riferimento: la stessa unione dal terminale | 225 ms |
| `repo.open` | 35 ms |
| `repo.status` | 158 ms |
| `refs.list` | 79 ms |

**Il pull con modifiche d'intralcio non rispetta l'obiettivo.** Avvia 74 comandi, contro i 31 di uno senza: mettere da
parte le modifiche costa 1,1 secondi, rimetterle 1,4. Molti sono controlli che leggono soltanto, eseguiti uno dopo
l'altro: si possono fare insieme. In un repository che `git` ha già riordinato sono
3,0 secondi: mezzo secondo se ne va a rileggere tutte le cartelle dell'ultimo commit, un file alla volta. Si riprende
prima della prossima versione, ripetendo le prove contro la perdita di lavoro.

**Il peso era salito a 15,7 MB.** Ora il compilatore preferisce il codice più corto (`opt-level = "s"`): un quarto in
meno, e nessun tempo peggiora, perché quasi tutto si passa ad aspettare `git`.

La memoria della finestra si conta meglio: Windows riusa i numeri dei processi, e a volte lo script ci metteva anche
programmi che non c'entravano.

## Fase 2 — 27 dicembre 2026

Stesso PC e stesso repository della Fase 0: `xllama.cpp`, 13.600 commit e 5.259 file modificati. Le modifiche si
misurano invece in un repository generato, con 5.000 file. Il PC era libero.

| Dal clic dell'utente, nella finestra | Misurato | Obiettivo |
|---|---:|---:|
| Un file passa in stage | 236 ms | 250 ms |
| Il commit compare nel grafo, senza hook | 412 ms | 600 ms |
| Un commit annullato sparisce dal grafo | 338 ms | 400 ms |
| Un'unione senza conflitti compare nel grafo | 772 ms | 800 ms |
| Prime righe del grafo | 240 ms | 300 ms |
| Storia completa | 603 ms | 1 s |
| Un commit fatto da un altro programma compare dopo | 339 ms | 1 s |
| Scorrimento: fotogrammi in ritardo | 0 su 180 | |

| Peso | Misurato | Obiettivo |
|---|---:|---:|
| Eseguibile `talea`, interfaccia compresa | 12,9 MB | 15 MB |
| Eseguibile della finestra | 15,2 MB | |
| Memoria del servizio a riposo | 7,9 MB | 30 MB |
| Memoria del servizio con il repository aperto | 14,3 MB | 40 MB |
| Memoria della finestra con il repository aperto, solo Talea | 16,6 MB | |
| Memoria della finestra con il repository aperto, WebView compresa | 264 MB | |

| Tempo del servizio | Misurato |
|---|---:|
| Riferimento: una chiamata a `git` dal terminale | 36 ms |
| Riferimento: `git status` dal terminale | 88 ms |
| Riferimento: la stessa unione dal terminale | 223 ms |
| `repo.open` | 34 ms |
| `repo.status` | 148 ms |
| `refs.list` | 69 ms |

Un'unione costa più di quella dal terminale perché prima controlla che cosa andrebbe perso, e perché il tempo finisce
quando la si vede nel grafo. Durava 607 ms: gli altri 165 li hanno aggiunti le protezioni della decisione 0017, che
cerca quali file cambieranno prima di cominciare, e chi ha mosso il branch alla fine. Annullare un commit leggeva tre
volte dove ci si trova: con una sola è passato da 419 a 338 ms. Si vede nel log dei comandi, che è anche il modo più
rapido di cercare i prossimi risparmi.

Con molti file la differenza sparisce. Un'unione che ne cambia 2.000 dura 4,6 secondi, contro i 4,4 di `git` da solo, e
annullarla 4,4 contro 4,2.

## Fase 1 — 26 dicembre 2026

Stesso PC e stesso repository della Fase 0: `xllama.cpp`, 13.600 commit e 5.259 file modificati. Il PC
era in parte occupato da altro, come mostrano le righe di riferimento.

| Dal clic dell'utente, nella finestra | Misurato | Obiettivo |
|---|---:|---:|
| Prime righe del grafo | 245 ms | 300 ms |
| Storia completa | 552 ms | 1 s |
| Un commit fatto da un altro programma compare dopo | 336 ms | 1 s |
| Scorrimento: durata tipica di un fotogramma | 16,7 ms | 16,7 ms |
| Scorrimento: fotogrammi in ritardo | 1 su 178 | |

| Peso | Misurato | Obiettivo |
|---|---:|---:|
| Eseguibile `talea`, interfaccia compresa | 9,2 MB | 15 MB |
| Eseguibile della finestra | 11,6 MB | |
| Memoria del servizio a riposo | 7,9 MB | 30 MB |
| Memoria del servizio con il repository aperto | 14,2 MB | 40 MB |
| Memoria della finestra con il repository aperto, solo Talea | 17,1 MB | |
| Memoria della finestra con il repository aperto, WebView compresa | 268 MB | |

| Tempo del servizio | Misurato |
|---|---:|
| Riferimento: una chiamata a `git` dal terminale | 48 ms |
| Riferimento: `git status` dal terminale | 114 ms |
| `repo.open` | 105 ms |
| `repo.status` | 257 ms |
| `refs.list` | 114 ms |
| `history.rows`, 200 righe a metà della storia | 6 ms |
| `history.find`, una parola in tutta la storia | 28 ms |

I dati della finestra "WebView compresa" sommano tutti i processi del motore del browser, che Windows
condivide in parte con le altre app: è il limite superiore, non quanto si risparmia chiudendo Talea.

All'apertura i processi di `git` partono uno dopo l'altro. Insieme si rallentano a vicenda: con lo stato
dei file letto nello stesso momento, le prime righe arrivavano in 324 ms.

Questi tempi seguono quelli di `git`: le prime righe costano circa cinque chiamate. Con il PC più
occupato sono arrivate in 333 ms, a 65 ms per chiamata, e in 630 ms, a 134 ms per chiamata.

## Fase 0 — 25 dicembre 2026

Windows 11, 8 thread, 16 GB di RAM, Git 2.37.2. Repository: `xllama.cpp`, 13.600 commit e 5.259 file
modificati.

| Peso | Misurato | Obiettivo |
|---|---:|---:|
| Eseguibile `talea`, interfaccia compresa | 6,7 MB | 15 MB |
| Eseguibile della finestra | 9,8 MB | |
| Memoria del servizio a riposo | 7,8 MB | 30 MB |
| Memoria del servizio dopo l'uso | 9,5 MB | |
| Memoria della finestra, solo Talea | 10,9 MB | |
| Memoria della finestra, WebView compresa | 132 MB | |

| Tempo | Misurato |
|---|---:|
| Riferimento: una chiamata a `git` dal terminale | 37 ms |
| Riferimento: `git status` dal terminale | 88 ms |
| `repo.open` | 33 ms |
| `repo.status` | 151 ms |
| Dal clic su Apri alla schermata completa | 493 ms |
| Avvio del servizio | 767 ms |
| Avvio della finestra: il primo, i successivi | 2,4 s, 1,4 s |

`repo.status` fa due chiamate a `git`, perché prima legge la configurazione per disattivare i filtri
(decisione 0008). I tempi di avvio comprendono la protezione della cartella temporanea.
