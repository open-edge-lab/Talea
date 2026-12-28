# Misure

Peso e tempi delle versioni definitive, da confrontare a ogni fase. Si rifanno così:

```bash
npm run build
npm run build:desktop -- --no-bundle
npm run measure -- <repository>
```

I tempi sono la mediana di 15 ripetizioni e dipendono da quanto il PC è occupato: le righe di
riferimento dicono quanto ci mette `git` da solo nello stesso momento. Le misure lavorano su una
cartella dei dati temporanea e non modificano il repository indicato.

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
