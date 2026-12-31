---
title: 0008-lettura-sicura-dei-repository-non-fidati
date: 2026-12-25
deciders: [Andrea]
tags: [sicurezza, git]
status: accepted
links: { related: [roadmap/2026-12-25-fase-1-lettura, roadmap/2026-12-25-fase-5-mcp, decisions/0002-git-installato-come-motore, decisions/0010-differenze-senza-editor, decisions/0011-tempo-reale-solo-mentre-si-guarda, decisions/0014-modifiche-come-dal-terminale-dopo-la-fiducia, lessons/2026-12-26-git-entra-nei-repository-annidati, features/2026-12-27-log-dei-comandi, decisions/0018-la-rete-ha-un-turno-suo, decisions/0021-un-clone-a-passi-propri, lessons/2026-12-28-le-parole-di-un-server-non-sono-un-argomento, decisions/0023-una-richiesta-vale-per-cio-che-si-e-visto, roadmap/2026-12-30-ricerca, roadmap/2026-12-30-submodule, lessons/2026-12-31-un-registro-nel-repository-lo-scrive-chiunque], enables: [features/2026-12-25-stato-del-repository-su-desktop-e-browser, features/2026-12-25-storia-riferimenti-e-differenze] }
---

# 0008 — Leggere un repository non avvia mai i suoi programmi

## Context

La configurazione di un repository può indicare programmi che `git` esegue anche in semplice
lettura. Un archivio scaricato con dentro una cartella `.git` preparata ad arte basta a eseguire
codice appena lo si apre. Le prove in
`talea-git/tests/real_git/untrusted_repository.rs` riproducono le strade note: `core.fsmonitor`, gli
hook, i filtri `clean` e `process`, le estensioni di Git LFS, il download automatico degli oggetti
di un clone parziale, i submodule.

## Decision

In lettura Talea:

- non lascia trovare a `git` nessun altro programma, neppure sé stesso: `PATH` e `GIT_EXEC_PATH`
  indicano un file invece di una cartella. È la protezione generale; le voci seguenti fermano i
  programmi indicati con un percorso completo;
- disattiva `core.fsmonitor`, gli hook e tutti i filtri, compresi quelli installati dall'utente;
- vieta i download automatici con `GIT_NO_LAZY_FETCH` e ammettendo un solo protocollo, dal nome
  casuale;
- confronta dei submodule solo il commit registrato, senza entrarci;
- legge i commit come se non esistesse una cartella di lavoro, quindi non cerca mai sul disco i nomi
  che contengono. Su Windows un nome può essere `\\server\cartella`: bastava sfogliare un repository
  clonato per contattare quel server;
- non chiede a `git` l'elenco delle cartelle di lavoro se una sta su un altro computer: il suo percorso
  è scritto fra i dati di git, e per elencarle `git` contatterebbe quel computer;
- accetta dall'interfaccia solo percorsi interni al repository, garantiti dal tipo `RepositoryPath`;
- indica a `git` le cartelle verificate all'apertura (`GIT_DIR`, `GIT_COMMON_DIR`,
  `GIT_WORK_TREE`), così non può finire su altri dati se `.git` viene sostituito;
- non apre un repository che con `core.worktree` dichiara i propri file altrove. Una modifica scriverebbe
  nella cartella di qualcun altro: bastava un archivio per cambiare i file di avvio dell'utente. Vale solo se
  da quella cartella si torna allo stesso repository, come in un submodule.

### Ciò che Talea fa da sola

Aprendo un repository Talea rimette al loro posto i file che stava sostituendo quando è stata chiusa. Quali siano lo dice
un registro fra i suoi dati (`Journal`), mai nel repository: lì lo può scrivere chi lo ha preparato, anche in un clone.
La prima versione lo teneva accanto ai file, e bastava aprire un repository per ritrovarsi un hook.

- Vale per tutto ciò che si fa senza che l'utente lo chieda: dipende solo da ciò che ha scritto Talea, dove nessun altro
  scrive.
- I dati di git non sono mai file del progetto: `RepositoryPath::is_in_git_folder` li riconosce in ogni forma in cui li
  riconosce il disco (`.GIT`, `git~1`, `.git::$INDEX_ALLOCATION`), e `WorkFile::find` si rifiuta di arrivarci.
- Un repository si apre solo se la sua cartella di lavoro riporta a lui con un `.git`, che con un clone non può arrivare, e
  se nessun file del progetto può finire fra i suoi dati. Ci finirebbe se stanno lì in mezzo con un altro nome
  (`gitdir: data`), o se Windows ha dato a `.git` un nome breve che git non conosce, come `GIT~2`: passando a un branch
  preparato, git ci scriverebbe un hook e lo avvierebbe nello stesso comando.
- Un collegamento al posto di un file che git scrive, come `MERGE_MSG` o `logs/HEAD`, può portare a un file dell'utente, e
  il messaggio di un commit finirebbe lì. Si mostra nella domanda sulla fiducia, fra le impostazioni.

### Repository fidati (Fase 1)

L'utente può dichiarare fidato un repository. Da quel momento, confrontando i file di lavoro, `git`
trova i programmi e avvia i filtri. Tutto il resto rimane spento: hook, `core.fsmonitor`, download. Dalla
Fase 2 la stessa fiducia serve anche per modificare: che cosa si mostra lo dice la decisione 0014.

- La domanda compare solo quando dei file modificati dipendono davvero da un filtro, e mostra i
  comandi scelti dal repository.
- Il sì vale per i comandi mostrati, che l'interfaccia rimanda insieme alla risposta. Se nel frattempo
  il repository li ha cambiati, la richiesta è rifiutata e l'elenco si mostra di nuovo.
- La fiducia vale per quella cartella di lavoro, per quel repository e per quei comandi. Se il
  repository li cambia, Talea torna a chiedere. Non la ereditano né un altro repository messo allo
  stesso posto, né un'altra cartella che si serve degli stessi dati di git.
- `repo.trust` è una decisione dell'utente e non va mai offerta a un LLM (decisione 0006).

## Alternatives considered

- **Chiedere fiducia all'apertura e poi eseguire tutto**: comodo, ma la prima lettura avverrebbe
  comunque prima della risposta. La domanda si può aggiungere sopra questa protezione.
- **Lasciare attivi i filtri dell'utente**: Git LFS, che Git for Windows installa per tutti, avvia le
  estensioni (`lfs.extension.*`) indicate nella configurazione del repository.
- **`GIT_ALLOW_PROTOCOL` con un nome fisso, o vuoto**: il repository può definire un protocollo che
  si chiama così e farlo eseguire da un alias. La prima versione usava `none`: il problema è stato
  trovato dalla revisione di sicurezza e riprodotto.
- **Leggere i commit con il solo `--bare`**: la configurazione del repository prevale, e `git`
  continua a cercare i `.gitattributes` sul disco. Servono insieme `core.bare=true` e nessuna cartella
  di lavoro.
- **`git -c filter.<nome>.clean=`**: aggirabile con un nome che contiene `=`. Le impostazioni
  passano quindi da `GIT_CONFIG_KEY_<n>` e `GIT_CONFIG_VALUE_<n>`.

## Consequences

- Nei repository che usano filtri (Git LFS, git-crypt) un file toccato ma identico può risultare
  modificato, finché l'utente non dichiara fidato il repository.
- Nei cloni parziali una lettura che richiede oggetti mancanti fallisce invece di scaricarli.
- Nelle differenze di un commit `.gitattributes` conta solo da Git 2.41, che sa leggerlo dal commit.
- **Limite noto su Windows.** Un archivio che contiene già `.git` può ancora far contattare un server
  di rete appena lo si apre, per esempio con `include.path`: succede anche con `git status` dal
  terminale. I cloni non hanno questo problema, perché quei dati li crea il `git` di chi clona.
- I comandi che modificano usano invece il `PATH` completo, perché hook, firme e helper delle credenziali
  devono funzionare: partono solo dopo la fiducia (decisione 0014).
- Ogni lettura dello stato costa un comando in più, circa 30 ms su Windows.
