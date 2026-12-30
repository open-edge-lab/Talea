---
title: 0019-un-pull-toglie-solo-cio-che-intralcia
date: 2026-12-28
deciders: [Andrea]
tags: [git, pull, conflitti, perdita-di-dati]
status: accepted
links: { related: [decisions/0015-annulla-con-copie-esatte, decisions/0016-operazioni-in-pausa-lette-dal-repository, decisions/0017-unioni-calcolate-prima, decisions/0018-la-rete-ha-un-turno-suo, roadmap/2026-12-25-fase-3-remoti, decisions/0020-un-push-non-forza-mai-da-solo, lessons/2026-12-28-una-regola-sola-per-migliaia-di-casi, reports/2026-12-28-prove-del-pull, lessons/2026-12-29-una-copia-dello-stage-non-vede-un-file-appena-salvato, lessons/2026-12-29-due-branch-che-il-disco-confonde, decisions/0024-i-branch-di-un-remoto-hanno-il-nome-che-dice-lui], enables: [features/2026-12-28-remoti] }
---

# 0019 — Un pull toglie solo ciò che intralcia, e finisce quando le modifiche sono tornate

## Context

In un team che lavora sullo stesso branch capita ogni giorno: arrivano dei commit, e qui c'è del lavoro non ancora in un
commit. Dal terminale si fa `stash`, `pull`, `stash pop`. Provata con due versioni di `git`, quella sequenza perde del
lavoro in quattro modi: sovrascrive i file ignorati, dimentica la versione in stage, risponde "riuscito" con dei
conflitti aperti, riporta commit che qualcuno aveva tolto.

## Decision

1. **Prima si scarica**, e non si tocca nient'altro. Si unisce il commit appena arrivato, non il nome del branch: fra i
   due momenti potrebbe spostarsi. E lo si legge da un riferimento tutto suo: su Windows e macOS `origin/Main` e
   `origin/main` sono lo stesso file, e chi può creare il primo farebbe arrivare i suoi commit a chi segue il secondo.
   Fra due così si scarica solo quello principale, o quello che si segue: se non si sa quale sia, nessuno. E se il
   branch seguito nel remoto non c'è più il pull lo dice: dell'ultimo commit che si conosceva non ci si fida.
2. **Si calcola che cosa cambierà**, con la stessa preparazione della decisione 0017, e si confronta con le modifiche
   locali. Da parte vanno solo quelle d'intralcio: spesso nessuna, e allora non si tocca un file.
3. **Unione o rebase lo dice la configurazione di `git`**, altrimenti unione. Se il branch può solo avanzare, avanza.
4. **Il pull finisce quando le modifiche sono di nuovo al loro posto.** Se si scontrano con ciò che è arrivato il
   ritorno è un'operazione in pausa come le altre: si sceglie file per file, si conclude, o si abbandona e si torna a
   prima del pull. Lo stash si elimina solo alla fine, e solo se ogni modifica e ogni scelta è ancora nei file: chi
   ricomincia da capo dal terminale lo ritrova.
5. **Una modifica che contiene già ciò che è arrivato non è un conflitto**, e una che ne cambia solo i fine riga
   nemmeno.
6. **Se il branch remoto è stato riscritto ci si ferma prima di unire**, e si dice quali commit sono spariti. Unendo
   tornerebbero. Il rebase riporta solo i commit che sono davvero dell'utente.
7. **Un file ignorato in arrivo blocca il pull**: nessuno stash lo contiene.
8. **Uno stash contiene solo ciò che `git` registra.** I byte esatti li ricorda Talea finché è aperta. Se le modifiche
   non tornano subito, perché si scontrano o perché l'operazione si è fermata, ciò che un filtro ne toglie va nel
   cestino. L'utente lo legge alla fine, anche se intanto Talea si è chiusa: l'elenco sta in `.git`. Se il file è
   tornato identico non c'è nulla da dire.
9. **Le modifiche locali si uniscono sempre riga per riga**, anche nei file che il repository fa unire a un programma
   suo con l'attributo `merge`. Con `merge=ours`, fra due commit, l'altra versione resta nella storia. Una modifica non
   ancora registrata invece sparirebbe, e git risponderebbe che è andato tutto bene.

Dopo ogni passo vale una regola sola, che è anche quella delle prove: ogni riga scritta da qualcuno si ritrova nella
cartella, in stage, in un commit o in uno stash che Talea mostra. E fra le modifiche dell'utente non compare mai
qualcosa che toglie il lavoro di un collega.

## Alternatives considered

- **`git pull --autostash`**: ignora i file nuovi, dimentica lo stage, e con dei conflitti risponde 0.
- **Mettere da parte sempre tutto**: più semplice, ma riscrive ogni file modificato due volte, e quindi rallenta e
  confonde editor e compilatori.
- **Chiedere prima di ogni pull**: la domanda avrebbe quasi sempre la stessa risposta.
- **Usare anche per le modifiche locali il programma del repository, e controllare dopo che non manchi nulla**: chi ne
  ha scelto uno che capisce il formato del file avrebbe un risultato migliore. Ma uno che rigenera il file toglie delle
  righe anche quando ha ragione, e Talea chiederebbe di scegliere a ogni pull.

## Consequences

- Un pull ha lo stesso Annulla delle altre operazioni, byte per byte, modifiche locali comprese.
- "In pausa" può voler dire due cose: l'unione da concludere, o le modifiche da rimettere. L'interfaccia le chiama in
  modo diverso.
- Se Talea si chiude a metà lo dice un appunto in `.git`, e alla riapertura si riprende da lì.
- Le prove sono raccontate in [un resoconto](../../reports/pages/2026-12-28-prove-del-pull.md).
