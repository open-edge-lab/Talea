# Talea

Client Git leggero con grafo ad albero. Un solo motore in Rust, usabile come app desktop o dal
browser tramite un servizio locale. In arrivo: controllo da LLM esterni via MCP e terminale.

> In sviluppo: oggi Talea legge i repository ma non li modifica. Stage, commit e branch arrivano con la
> Fase 2. Le fasi sono descritte in
> [docs/project-subway/lines/roadmap](docs/project-subway/lines/roadmap/index.md).

## Che cosa fa oggi

- Grafo dei commit con branch, tag e stash. Ogni branch si può nascondere o vedere da solo.
- Dettaglio di un commit e delle modifiche locali, con le differenze unificate o affiancate.
- Ricerca per testo, autore, SHA, periodo e percorso, e storia di un singolo file.
- Aggiornamento in tempo reale: un commit fatto dal terminale compare da solo.
- Aprire un repository ricevuto da altri non avvia mai i suoi programmi. I filtri come Git LFS partono
  solo se dichiari di fidarti.

Tasti principali: frecce per scorrere, Invio per aprire il primo file, Esc per tornare indietro, `/`
per cercare.

## Requisiti

- Git 2.37 o successivo. Conviene tenerlo aggiornato. Con le versioni precedenti alla 2.37.5, 2.38.3 e
  2.39.1 può bastare aprire un repository preparato da altri per eseguire codice scelto da chi lo ha
  preparato. Quelle precedenti alla 2.45.1 hanno una vulnerabilità critica nel clone.
- Per compilare: Rust stabile e Node.js 22. Su Windows servono i build tools di Visual Studio e
  WebView2, già presente in Windows 11.

## Avvio dal sorgente

```bash
npm install
npm run build          # interfaccia + eseguibile talea
target/release/talea serve
```

`talea serve` avvia il servizio su `https://localhost:7420` e apre il browser con un link di
accesso monouso. `talea open` ne crea un altro quando serve.

Dal browser si possono aprire solo i repository dentro la cartella personale e quella da cui parte
il comando. Per ammetterne altre si usa `--root`, anche più volte:

```bash
target/release/talea serve --root D:/Projects
```

Il certificato è generato sul PC e vale solo per `localhost`. Per togliere l'avviso del browser:

```bash
target/release/talea cert trust
```

La finestra desktop si avvia in sviluppo con `npm run desktop` e si compila con
`npm run build:desktop`. Lì le cartelle si scelgono con il selettore del sistema, senza limiti.

## Sviluppo

Regole, struttura e comandi sono in [CLAUDE.md](CLAUDE.md).
