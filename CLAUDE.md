# Talea — regole di progetto

Client Git leggero, in cui si lavora partendo dal grafo ad albero dei commit. Un solo motore in Rust, più
interfacce: finestra desktop (Tauri), browser tramite un servizio HTTPS locale, LLM esterni via MCP
e, dopo la v1, terminale.

Le scelte di fondo e i loro motivi stanno in `docs/project-subway/lines/decisions/`, le fasi in
`docs/project-subway/lines/roadmap/`. **Ogni fase si avvia solo dopo che l'utente ne ha approvato
il piano.**

## Regole obbligatorie

### 1. Lingua: codice in inglese, testi in italiano

- **Tutto ciò che è codice è in inglese**: file e cartelle, funzioni, variabili, tipi, nomi delle
  operazioni, chiavi JSON, nomi dei test, script, messaggi di log e di commit.
- **L'italiano solo per** commenti, documentazione, guide e decisioni.
- I testi dell'interfaccia stanno solo in `ui/src/i18n/`, sempre in italiano e in inglese: `npm run check` ferma quelli
  scritti altrove. Il motore restituisce codici di errore, mai frasi da mostrare. Talea parte in inglese, e la lingua si
  sceglie nelle impostazioni (decisione 0025).
- La riga di comando `talea` parla inglese, come le sue opzioni.
- `README.md` è in inglese per chi arriva da fuori, `README.it.md` è la versione italiana: si aggiornano
  insieme. Lo stesso vale per `docs/guide.md` e `docs/guide.it.md`.

### 2. Atomicità

- Ogni funzione del prodotto è un'**operazione**: un file in `crates/talea-app/src/operations/`,
  con nome, rischio, input, output e test. Le interfacce non contengono logica Git. Per
  convenzione `repo.open` è implementata da `RepoOpenInput` in `repo_open.rs`; dopo averla aggiunta
  a `operations/mod.rs` e a `operations/registry.rs` si lancia `npm run generate`.
- Le varianti pericolose sono operazioni separate, mai un flag.
- Una funzione fa un solo lavoro. Un file oltre le 300 righe va diviso.
- Un'operazione che modifica riesce, torna allo stato precedente o resta in pausa per conflitti. Passa da
  `crates/talea-app/src/changes/`, che controlla la fiducia, mette da parte le modifiche d'intralcio e
  registra come annullarla (decisioni 0014, 0015 e 0016).
- Il lavoro locale non si perde mai: prima di togliere un file lo si copia (`LocalWork`), uno stash si elimina solo
  quando tutto è tornato al suo posto, `reset --hard` non si usa. Mentre un hook lavora l'utente continua a scrivere: si
  rimette solo ciò che ha scritto `git`, e chi ha scritto un file lo dicono il nome e il contenuto
  (`talea-git/src/authorship.rs`), mai il momento. Un file si sostituisce solo dopo averlo spostato via e controllato
  (`talea-git/src/{moved_files,replacing,taking_back}.rs`). `git` torna indietro con `--abort` e `--skip` riscrivendo
  tutto: per rinunciare a un'operazione in pausa si passa da `changes/paused/retreat.rs`. Se non c'è nulla da
  registrare si mette `git` in uno stato in cui, trovando qualcosa in stage, si rifiuta (`talea-git/src/going_past.rs`).
  Com'è andata si legge dal repository, non dal testo di `git` o dal suo codice di uscita: lì può metterci del suo anche
  un hook.
- Riprendendo uno stash non si prevede che cosa scriverà `git`, si controlla dopo: ogni file tolto per fargli posto
  dev'essere tornato identico, se no si rimette tutto (`changes/stash/making_way.rs`). Ciò che non è ancora in un commit
  si unisce sempre riga per riga, mai con un programma del repository (`talea-git/src/merging_by_line.rs`).
- Annullando, ciò che elimina qualcosa o sposta un nome (`Inverse::is_final`) si fa solo dopo aver visto che i file sono
  tornati: `git` può rispondere 0 anche se non li ha sostituiti.
- Fra un controllo e il comando che cambia lo stage dal terminale ci sta un rebase intero. Un file in conflitto cambia
  insieme allo stage, con `ConflictChange`; chi deve controllare e poi cambiare delle voci usa `change_entries`, e per
  `git add` c'è `Change::run_if`: chiedono quando lo stage è già prenotato (`talea-git/src/runner/changing/guarded.rs`).
  Mai `git add --all` con un elenco che può non arrivare: prenderebbe tutto.
- Uno stash non contiene ciò che toglie un filtro, come i risultati di un notebook: chi toglie dei file dalla cartella
  passa da `changes/unregistered.rs`, che li mette nel cestino. Le prove agiscono in un momento preciso con
  `talea-git/src/faults.rs`, come in `operations/tests/exact_moments.rs`.
- Commit piccoli e autonomi: a ogni commit la build e i test passano.

### 3. Errori e log

- I dati esterni (`git`, HTTP, file) si convertono in tipi di dominio al confine; dopo ci si fida
  dei tipi.
- Errori tipizzati per crate con `thiserror`. Al confine diventano `AppError` con un `ErrorCode`
  stabile. `unwrap`, `expect`, `panic!` e `unsafe` sono bloccati dal lint fuori dai test.
- Zero warning: `npm run check` li tratta come errori. Un'eccezione al lint si motiva nella riga
  sopra.
- Log strutturati con `tracing`. Mai token, codici di accesso o URL con credenziali. Vale anche per il log dei comandi
  che l'utente vede: ciò che ci entra passa da `talea-git/src/runner/readable.rs`.

### 4. Sicurezza

- `git` si avvia solo da `talea-git::runner`: argomenti come lista, `--end-of-options` e `--`
  prima dei valori che arrivano dall'utente, mai una shell.
- Un percorso che arriva da un'interfaccia è un `RepositoryPath`. I nomi dentro un commit non si
  cercano mai sul disco: chi legge un commit usa `Reading::of_commit`.
- Ciò che Talea fa senza che nessuno lo chieda, come rimettere a posto dei file alla riapertura, dipende solo da ciò che ha
  scritto lei fra i suoi dati (`talea_git::Journal`), mai da un file o da un nome cercato nel repository: lì lo prepara
  chiunque, anche in un clone. `.git` non è mai un file del progetto (`RepositoryPath::is_in_git_folder`), e un repository
  in cui uno ci può finire non si apre (`talea-git/src/discover.rs`). Le prove stanno in
  `operations/tests/trust/planted.rs`.
- Leggere un repository non deve mai avviare programmi scelti da lui (decisione 0008): un nuovo
  comando di lettura va provato in `talea-git/tests/real_git/untrusted_repository.rs`. Filtri, hook e
  firme partono solo dopo `repo.trust`: in lettura con `Git::running_filters`, nelle modifiche con
  `ChangingGit`.
- `git` sovrascrive in silenzio i file ignorati e a volte risponde 0 anche se non è riuscito: una modifica
  nuova cerca prima `find_overwritten` e va provata con entrambe le versioni (variabile `TALEA_GIT`).
- Un comando che porta dei file nella cartella dice prima quali, con `ChangingGit::beware_of`: fra loro può
  esserci un hook, che partirebbe prima che l'utente lo veda. La prova va in `untrusted_repository/unseen.rs`
  o in `operations/tests/trust/arriving.rs`.
- Un comando che si collega a un remoto riceve un `Network` da un `NetworkTurn`: non tiene fermo chi modifica, e si può
  interrompere. Mai `--force`: chi sostituisce o elimina qualcosa in un remoto dice quale commit si aspetta di trovarci,
  in un'operazione distruttiva a parte (decisione 0020).
- Dove il disco non distingue le maiuscole `origin/Main` e `origin/main` sono lo stesso file, e una cartella resta
  scritta come la prima volta. Perciò scaricando i nomi non li scrive `git`: Talea chiede l'elenco al remoto, sceglie,
  scarica i commit e scrive i nomi tutti insieme (`talea-git/src/fetch/{download,writing}.rs`, `reference_changes.rs`).
  Fra due confusi vale solo quello principale o quello seguito, se no nessuno (decisione 0024). Un nome si dà a ciò che
  si trova sul disco dopo aver guardato, mai a ciò che ci si voleva mettere. Chi cerca un branch di un remoto per nome
  passa da `RemoteNames::find`, chi cerca un tag da `NamedReference::read_listed`; quali nomi qui non si possono
  scrivere lo dice `Room`.
- L'account collegato non passa da `git` dove il servizio è solo una cartella di un server
  (`ServerAddress::shares_its_host`): `git` non sa tenerlo lì.
- Ciò che risponde un server non è mai un argomento, né una parola di `git`: dall'output di un comando in rete escono
  solo tipi già controllati, e le righe `remote:` non contano (`Answer::git_says`).
- Un indirizzo vale per il server che ci trova `git`, che prima decodifica `%2F` e toglie le parentesi quadre: se non è
  chiaro si mostra per intero (`has_clear_server`), e due indirizzi si confrontano prima di nasconderne la password.
- Un'impostazione è innocua solo se compare in `talea-git/src/settings/harmless.rs`: tutte le altre si
  mostrano nella domanda sulla fiducia. In un repository dentro il repository non si entra mai: un comando
  nuovo si aggiunge a `programs_of_a_nested_repository_are_not_started`.
- Il servizio web ascolta solo su loopback e in HTTPS. Le difese stanno in `talea-server::guard`.
- Messaggi di commit, nomi e contenuti dei file sono dati non fidati: nella UI solo come testo.
- Dopo ogni modifica a server, credenziali o MCP si passa da `paranoid-security-auditor`; dopo ogni
  modifica agli stati di merge e rebase da `state-machine-auditor`.

## Glossario (italiano → nome nel codice)

| Dominio | Codice |
|---|---|
| operazione, livello di rischio | `Operation`, `Risk` |
| repository, sue cartelle, repository aperto | `Repository`, `RepositoryLayout`, `OpenRepository` |
| cartella di lavoro, cartella git | `workTree`, `gitDir` |
| coda di un repository | `RepositoryQueue` |
| fallimento mostrato nell'interfaccia | `Failure` |
| testa: su un branch, staccata, senza commit | `Head`: `Branch`, `Detached`, `Unborn` |
| branch remoto seguito, avanti / indietro | `Upstream`, `ahead` / `behind` |
| file modificato: in stage, non in stage | `FileChange`: `staged`, `unstaged` |
| non tracciato, in conflitto | `untracked`, `conflicted` |
| cartelle ammesse dal servizio web | `FolderAccess` |
| storia, vista (nascosti, isolati, ricerca), ricerca | `History`, `HistoryView`, `HistoryQuery` |
| corsia, linea del branch corrente ("tronco") | `lane`, `trunk` |
| la storia è cambiata: le righe di prima non valgono più | `revision` |
| riferimenti: branch, remoti, tag, stash, worktree | `References` |
| etichetta nel grafo ("cartellino") | `GraphLabel` |
| differenza di un file, sue parti | `FileDifference`, `DifferencePart` |
| novità sul disco, chi le segue | `RepositoryChange`, `RepositoryWatch` |
| programma che il repository può avviare (filtro, hook, firma), o impostazione che può farlo | `Program`, `ProgramKind`: `Program`, `Setting` |
| repository fidato, ciò che l'utente ha approvato | `trusted`, `Approvals` |
| turno di chi modifica: una modifica alla volta | `ChangeTurn` |
| esito di una modifica | `ChangeOutcome`: `done`, `unchanged`, `blocked`, `conflicts`, `refused` |
| modifiche locali messe da parte, che aspettano la fine di un'operazione | `Parked`, `WaitingChanges` |
| modifiche rimaste indietro, che nessuno ha rimesso a posto | `LeftBehind` |
| commit rimasti senza branch, che nella storia non si vedono più | `strayCommits` |
| copia esatta di file e stage, ritorno a quella copia | `LocalWork`, `WorkReturn` |
| quando è stato scritto un file; file spostati prima di sostituirli, registro per farli tornare | `Stamps`; `MovedFiles`, `Journal` |
| unione calcolata prima di cominciarla | `ForeseenMerge`, `Foresight` |
| annulla, passo per tornare indietro, nome di ciò che si annulla | `undo`, `Inverse`, `UndoLabel` |
| operazione in pausa: unione, rebase, copia, commit contrario, patch | `PausedOperation`: `merge`, `rebase`, `cherry_pick`, `revert`, `apply_patches` |
| rinuncia a un'operazione in pausa, strada per tornare indietro, com'è andata | `Retreat`, `Way`, `Abandonment` |
| rinuncia rimasta a metà, perché Talea si è chiusa | `is_half_abandoned` |
| commit creati dall'utente durante una pausa | `OwnCommits` |
| file che un'operazione porterà nella cartella | `Arrival` |
| conflitto risolto, versione scelta | `ResolvedConflict`, `ConflictSide` |
| cambiamento a un file in conflitto pronto da fare, ciò da cui dipende, come annullarlo | `ConflictChange`, `ConflictState`, `ConflictReturn` |
| versioni scelte dove le due parti si scontrano: ciò che l'altra ha cambiato altrove resta | `ChosenVersions` |
| parti di un file in conflitto: uguali, già unite, in scontro | `ConflictPart`: `same`, `joined`, `clash` |
| testo composto dall'utente, impronta di ciò che aveva davanti, delle versioni da cui viene | `ComposedText`, `ConflictVersion`, `ConflictSource` |
| bozza di un conflitto nell'interfaccia, che cosa si è deciso di una parte | `Draft`, `Decision` |
| file scritti a mano durante una pausa | `find_hand_written` |
| remoto, suo indirizzo, un branch in un remoto | `Remote`, `RemoteAddress`, `RemotePlace` |
| turno di chi si collega, posto per uno alla volta, avanzamento | `NetworkTurn`, `NetworkSlot`, `Transfer` |
| domanda di git o ssh, account per un server | `NetworkQuestion`, `AccountPlace` |
| ciò che è arrivato con un pull, commit tolti dal remoto | `Received`, `withdrawn` |
| modifiche che tornano dopo un pull, in pausa finché si sceglie | `ReturningWork`, `work_return` |
| invio, che cosa c'è in più nel remoto, destinazione da scegliere | `Push`, `RemoteDifference`, `UndecidedPlace` |
| clone, com'è andata la prima scrittura dei file | `Cloned`, `FirstFiles` |
| programma con cui aprire un file | `Editor` |
| percorso che resta dentro il repository | `RepositoryPath` |
| log dei comandi eseguiti, comando con il suo esito, chi lo ha chiesto | `CommandLog`, `LoggedCommand`, `Origin` |
| repository recenti, preferenze | `RecentRepository`, `Settings` |
| codice di accesso monouso, token di sessione | `LoginCodes`, `Sessions` |
| filtro che toglie qualcosa da ciò che si registra, versione di prima finita nel cestino | `StrippingFilters`, `KeptInTrash` |
| nomi veri dei branch di un remoto, di chi è un posto sul disco, chi resta fuori e perché | `RemoteNames`, `Owner`, `LeftOutName`, `WhyLeftOut` |
| elenco di un remoto, regole con cui l'utente riceve, branch che qui non deve più vedersi | `Listed`, `FetchRules`, `Displaced` |
| ultimi commit di un branch remoto che ha perso il posto, tenuti per tre mesi | `keep`, `refs/talea/kept` |
| servizio (GitHub, GitLab), un suo server, parlare con lui | `HostingService`, `HostingSite`, `Talk` |
| account collegato, persona, portachiavi | `ConnectedAccount`, `Person`, `Vault` |
| progetto su un servizio, dove si trova, progetto a cui è collegato un remoto | `Project`, `ProjectPlace`, `HostedProject` |
| pull request / merge request | `changeRequest`: `ChangeRequestSummary` nell'elenco, `ChangeRequest` intera |
| controllo automatico, revisione, parere di chi rivede | `Check`, `Review`, `Opinion`; il proprio: `Verdict` |
| come si può unire, che cosa lo impedisce | `MergeWay`, `MergeObstacle` |
| immagine di una persona, la sua impronta, dove si tengono | `Picture`, `PictureId`, `PictureShelf` |

## Struttura

```
crates/talea-core/        tipi di dominio, errori, costanti del prodotto; nessun I/O
crates/talea-git/         avvio di git e lettura del suo output
crates/talea-hosting/     account, progetti e richieste di unione su GitHub e GitLab
crates/talea-app/         operazioni, registro, coda per repository, log
crates/talea-server/      servizio HTTPS per il browser
crates/talea-cli/         comando `talea`
crates/talea-typescript/  genera i tipi e i controlli usati dalla UI
crates/talea-testkit/     repository temporanei e servizi finti per i test
apps/desktop/             finestra Tauri
ui/                       interfaccia React, comune a desktop e browser
e2e/                      prove Playwright
scripts/measure/          misure di peso e tempi
scripts/release/          licenze di terzi e raccolta dei pacchetti
docs/                     guide, misure e knowledge base
```

Le dipendenze vanno in una sola direzione: `core` ← `git`, `hosting` ← `app` ← `server`, `cli`, `desktop`.

## Comandi

- `npm install` — dipendenze della UI e strumenti
- `npm run check` — formato, lint e tipi (Rust e UI in parallelo)
- `npm test` — test Rust e UI in parallelo
- `npm run test:e2e` — prove Playwright sul servizio web
- `npm run test:desktop` — prove Playwright sulla finestra Tauri (Windows)
- `cargo test -p talea-app -- --ignored` — le prove lunghe contro la perdita di lavoro, prima di pubblicare una
  versione: ore, da dividere con `PART=0/4`. Vedi `operations/tests/pulling/many.rs`
- `npm run generate` — rigenera `ui/src/generated/` dai tipi Rust
- `npm run measure -- <repository>` — peso e tempi delle versioni definitive
- `npm run dev` — servizio e UI con ricarica automatica
- `npm run desktop` — finestra desktop in sviluppo
- `npm run build` — eseguibile `talea` con la UI incorporata; `npm run build:desktop` per la finestra
- Pubblicare una versione: numero in `Cargo.toml`, `package.json` e `ui/package.json`, novità in `CHANGELOG.md`,
  poi si invia il tag `v<numero>` e GitHub fa il resto (decisione 0013)

Con `npm run dev` l'interfaccia sta su `http://localhost:5420`: per accedere si apre quell'indirizzo
con il frammento `#code=…` stampato da `talea open --print`.

Cargo blocca la cartella `target/`: due comandi `cargo` insieme si aspettano a vicenda, mentre test
della UI ed e2e possono girare in parallelo a quelli Rust. Le prove usano il Chromium di Playwright
(`npx playwright install chromium`): Edge resta appeso alla chiusura.

## Project Subway knowledge base

This repo maintains a 360° project knowledge base at `docs/project-subway/`, managed by
the `project-subway` plugin. Six lines: Lessons, Reports, Features,
Roadmap, Decisions, Glossary, with typed bidirectional interchanges.

**Before investigating a problem** — the `consulting-knowledge` skill
reads `docs/project-subway/lines/lessons/index.md` and
`docs/project-subway/lines/reports/registry.md` and surfaces relevant prior art. Manual access via
`/subway-search`.

**After a non-trivial resolution / new feature / decision** — the
`recording-lesson`, `documenting-feature`, `recording-report`,
`capturing-decision`, `tracking-progress`, `defining-term` skills propose
ingest automatically. Manual via `/subway-lesson`, `/subway-feature`,
`/subway-report`, `/subway-decision`, `/subway-roadmap`.

Run `/subway-status` to regenerate `docs/project-subway/map.md`. Run `/subway-lint` for
health checks.
