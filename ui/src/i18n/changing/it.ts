import { describeDone, nameOfChange } from './changes-it';
import type { ChangingMessages } from './messages';
import { pausedIt } from './paused-it';
import { questionsIt } from './questions-it';

function changesTo(files: readonly string[]): string {
  return files.length === 0
    ? 'delle modifiche locali'
    : `le modifiche locali a ${files.join(', ')}`;
}

export const changingIt: ChangingMessages = {
  files: {
    stage: 'Metti in stage',
    unstage: 'Togli dallo stage',
    discard: 'Scarta le modifiche',
    stageAll: 'Tutto in stage',
    unstageAll: 'Togli tutto',
    discardAll: 'Scarta tutto',
    nothingStaged: 'Niente in stage: il commit prenderebbe tutto.',
    everythingStaged: 'Tutto è in stage.',
  },
  lines: {
    hint: 'Fai clic su una riga per sceglierla, con Maiusc per sceglierne più di una',
    chosen: (count) => (count === 1 ? '1 riga scelta' : `${count} righe scelte`),
    clear: 'Togli la scelta',
    discard: 'Scarta',
    stageFile: 'Metti il file in stage',
    unstageFile: 'Togli il file dallo stage',
  },
  commit: {
    subject: 'Titolo del commit',
    subjectHint: 'Che cosa cambia',
    subjectLength: (length, longest) => `Titolo: ${length} / ${longest}`,
    body: 'Descrizione del commit',
    bodyHint: 'Perché, se serve',
    amend: 'Modifica l’ultimo commit',
    commitAll: 'Commit di tutto',
    commitFiles: (files) => `Commit di ${files} file`,
    running: 'Commit in corso…',
    interrupt: 'Interrompi',
    refused: 'Un hook ha rifiutato il commit:',
    refusedInSilence: 'Un hook ha rifiutato il commit, senza dire perché.',
    nothingStaged: 'Nel frattempo i file sono tornati com’erano: non c’è nulla da registrare.',
  },
  undo: {
    button: 'Annulla',
    nothing: 'Niente da annullare',
    paused: 'Prima completa o abbandona l’operazione in pausa',
    next: (change) => `Annulla: ${nameOfChange(change)}`,
  },
  notices: {
    done: describeDone,
    undone: (change) => `Annullato: ${nameOfChange(change)}`,
    interrupted: 'Commit interrotto: non è cambiato nulla',
    workStashed: 'Le modifiche locali non potevano tornare al loro posto: le trovi in Stash.',
    stagedVersionStashed:
      'Di un file era in stage una versione diversa, che non può tornarci: è ancora nello stash.',
    choicesStashed: 'Ciò che avevi scritto per risolvere i conflitti è in Stash.',
    filesLeftBehind: (files) =>
      `Un altro programma tiene aperto ${files.join(', ')}: è rimasto com’era durante l’operazione. Chiudi quel programma, poi scarta la modifica che vedi.`,
    keptInTrash: (files) =>
      `Nel cestino trovi la versione di prima di ${files.join(', ')}, con ciò che un filtro non registra in Git.`,
    otherCommits: (count) =>
      count === 1
        ? 'Il branch ha anche un commit che nella richiesta non c’è: lo hai aggiunto tu, oppure chi l’ha aperta lo ha tolto.'
        : `Il branch ha anche ${count} commit che nella richiesta non ci sono: li hai aggiunti tu, oppure chi l’ha aperta li ha tolti.`,
    strayCommits: (count) =>
      count === 1
        ? 'Un commit è rimasto senza branch: per tornarci premi Annulla.'
        : `${count} commit sono rimasti senza branch: per tornarci premi Annulla.`,
    blocked: (files) =>
      `Non è cambiato nulla, perché si perderebbero ${changesTo(files)}. Registrale in un commit, mettile da parte o sposta i file altrove, poi riprova.`,
    stillPaused: (files) =>
      files.length === 0
        ? 'L’operazione è ancora in pausa: prima metti in stage o scarta le modifiche locali.'
        : `L’operazione è ancora in pausa. Prima metti in stage, scarta o sposta ${files.join(', ')}.`,
    commitFirst: (files) =>
      `L’operazione è ancora in pausa. Prima registra in un commit, oppure scarta, ${changesTo(files)}.`,
    nothingLeft: 'Non resta nulla da registrare: salta questo commit o abbandona.',
    conflicts: 'Alcuni file hanno due versioni: scegli quale tenere.',
    abandoned: 'Operazione abbandonata',
    abandonedWithCommits:
      'Operazione abbandonata. I commit creati durante la pausa sono rimasti nel branch.',
    dragHint: 'Trascina un branch da o verso quello su cui lavori',
    busy: 'In corso…',
    unchanged: 'Non è cambiato nulla: il branch contiene già queste modifiche',
    close: 'Chiudi',
  },
  menus: {
    switchTo: (branch) => `Passa a ${branch}`,
    track: (branch) => `Crea ${branch} in locale e passaci`,
    branchHere: 'Crea un branch da qui…',
    tagHere: 'Crea un tag…',
    openElsewhere: 'Apri in un’altra cartella…',
    rename: 'Rinomina…',
    delete: 'Elimina',
    deleteTag: 'Elimina il tag',
    pop: 'Riprendi le modifiche',
    apply: 'Applica e tieni da parte',
    dropStash: 'Elimina lo stash…',
    openFolder: 'Apri questa cartella',
    removeFolder: 'Elimina la cartella…',
    detach: 'Passa a questo commit, senza branch',
    merge: (branch, into) => `Unisci ${branch} in ${into}`,
    fastForward: (branch, head) => `Porta ${head} dove si trova ${branch}`,
    rebase: (branch, head) => `Fai partire ${head} da ${branch}`,
    cherryPick: (head) => `Copia su ${head}`,
    revert: 'Crea il commit contrario',
    reset: (head) => `Riporta ${head} qui, tieni le modifiche`,
    resetHard: (head) => `Riporta ${head} qui, scarta tutto…`,
    ofCommit: 'Azioni sul commit',
  },
  toolbar: {
    branch: 'Branch',
    branchHint: 'Crea un branch dal commit su cui lavori',
    stash: 'Stash',
    stashHint: 'Metti da parte le modifiche locali',
  },
  paused: pausedIt,
  questions: questionsIt,
};
