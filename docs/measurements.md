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
