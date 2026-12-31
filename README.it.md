<h1 align="center">
  <img src="ui/public/talea.svg" width="72" alt=""><br>
  Talea
</h1>

<p align="center">
  Un client Git leggero con grafo ad albero, sul desktop o nel browser.<br>
  <a href="README.md">Read in English</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/graph-dark.png">
  <img src="docs/images/graph-light.png" alt="La storia di un repository: a sinistra i branch, al centro il grafo, a destra il commit scelto">
</picture>

Talea è open source ed è ancora giovane. **Oggi fa tutto il lavoro su un repository, dai commit ai conflitti e
alle pull request**: il prossimo passo sono i submodule. Ogni aiuto è [ben accetto](#contribuire).

## Che cosa fa

- Disegna la storia come un albero. Il branch su cui lavori è sempre la linea dritta a sinistra.
- Nasconde un branch o lo mostra da solo, e cerca per testo, autore, SHA, data e percorso.
- Mostra le modifiche di un commit, o le tue ancora locali, unificate o affiancate.
- Mette in stage file, blocchi e singole righe, e crea i commit.
- Crea, rinomina e cambia branch, e mette da parte le modifiche mentre fai altro.
- Unisce branch, fa rebase, copia commit e ne crea di contrari. Se due versioni di un file si scontrano,
  componi il risultato affiancandole, riga per riga.
- Annulla tutto questo con `Ctrl Z`, e i tuoi file tornano esattamente com'erano.
- Clona, riceve e invia. Un pull funziona anche con modifiche che non hai ancora in un commit: le mette da parte
  solo se sono d'intralcio, le rimette al loro posto, e ti chiede solo dove tu e un collega avete cambiato le
  stesse righe.
- Si collega a GitHub e GitLab: cloni scegliendo fra i tuoi progetti, e leggi, provi, proponi, rivedi e unisci le
  pull request. Chi scrive i commit ha la foto del suo account.
- Mostra i comandi Git che esegue, mentre li esegue, con la durata e l'esito.
- Si aggiorna da solo: un commit fatto dal terminale compare subito.
- Parla inglese e italiano, in chiaro e in scuro: parte in inglese, e scegli tu nelle impostazioni.
- Apre repository di cui non ti fidi senza avviare i programmi che indicano, come hook e filtri. Prima della
  prima modifica li elenca e te lo chiede.

La [guida](docs/guide.it.md) mostra come lavorarci.

## Perché un altro client Git

- **Leggero.** Il motore è scritto in Rust e la finestra usa il componente web del sistema, invece di
  portarsi dietro un browser. Una storia di 13.600 commit mostra le prime righe in circa un quarto di
  secondo, e il servizio locale occupa 14 MB di memoria ([come è stato misurato](docs/measurements.md)).
- **La stessa app in due posti.** La finestra sul desktop, oppure una pagina che Talea offre in HTTPS solo
  al tuo computer.
- **Il tuo Git.** Talea usa il `git` che hai installato, quindi va d'accordo con il terminale.

## Installarlo

I pacchetti sono nella [pagina delle versioni](https://github.com/open-edge-lab/Talea/releases). Serve anche
Git 2.37 o successivo.

- `Talea-…` installa la finestra, su Windows 10 e 11, macOS 14.5 o successivo e Linux.
- `talea-cli-…` è la versione nel browser: un solo programma, da avviare con
  `talea serve --root cartella/dei/tuoi/repository`.

Non sono ancora firmati, quindi Windows e macOS avvisano la prima volta. Se manca il pacchetto per il tuo
sistema, puoi compilarlo.

## Compilarlo

Servono Git 2.37 o successivo, [Rust](https://rustup.rs), Node.js 22 e le
[librerie di sistema richieste da Tauri](https://tauri.app/start/prerequisites/).

```bash
git clone https://github.com/open-edge-lab/Talea.git
cd Talea
npm install
npm run desktop          # la finestra, in modalità di sviluppo
```

Per la versione nel browser:

```bash
npm run build
target/release/talea serve --root cartella/dei/tuoi/repository
```

Il browser si apre con un link di accesso che vale una volta sola. Avviserà del certificato, che Talea crea
sul tuo computer e che vale solo per `localhost`: `talea cert trust` toglie l'avviso.

Finora Talea è stata usata solo su Windows 11. Su Linux il motore supera le sue prove ma nessuno ha ancora
aperto la finestra, e macOS non è mai stato provato: se ne hai uno, raccontarci come va è un grande aiuto.

> Tieni aggiornato Git. Prima delle versioni 2.37.5, 2.38.3 e 2.39.1, un difetto di Git stesso può
> permettere a un repository malevolo di eseguire codice appena lo si apre. Altri, corretti dalla 2.56.1,
> riguardano il clone.

## Che cosa arriva

1. I submodule
2. Una ricerca fra le righe cambiate da ogni commit, e nella storia di una funzione
3. Una revisione guidata delle pull request grandi, con l'LLM che scegli tu
4. Un server MCP, per far lavorare un LLM esterno su un repository entro i limiti che decidi tu
5. Pacchetti firmati, e un servizio che parte con il computer

## Contribuire

Idee, segnalazioni, traduzioni e codice sono tutti benvenuti. Per una piccola correzione apri direttamente
una pull request. Per qualcosa di più grande apri prima una issue: così ci accordiamo su come farlo prima
che tu ci dedichi del tempo.

```bash
npm run check            # formato, lint e tipi
npm test                 # test del motore e dell'interfaccia
```

Il codice è in inglese, commenti e documentazione sono in italiano. Se non parli italiano, anche lì va bene
l'inglese. Le regole del progetto sono in [CLAUDE.md](CLAUDE.md).

## Licenza

[Apache 2.0](LICENSE). I contributi sono accettati con la stessa licenza.
