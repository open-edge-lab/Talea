# Talea

Client Git leggero con grafo ad albero. Un solo motore in Rust, usabile come app desktop o dal
browser tramite un servizio locale. In arrivo: controllo da LLM esterni via MCP e terminale.

> In sviluppo: è in corso la Fase 0, le fondamenta. Le fasi sono descritte in
> [docs/project-subway/lines/roadmap](docs/project-subway/lines/roadmap/index.md).

## Requisiti

- Git 2.37 o successivo. Conviene tenerlo aggiornato: le versioni precedenti alla 2.45.1 hanno una
  vulnerabilità critica nel clone di repository malevoli.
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
