// Le operazioni della Fase 2 su un repository inventato. Ognuna passa da `record`, che conserva lo stato
// di prima: è ciò che permette ad Annulla di tornare indietro.
'use strict';

(() => {
  const { repository } = Prototype;
  const AUTHOR = 'Giulia Ferri';
  /** File di un commit: quelli veri se è stato creato qui, altrimenti inventati dal suo SHA. */
  const inventedFiles = Prototype.filesOf;
  Prototype.filesOf = (commit) => commit.files ?? inventedFiles(commit);
  const newId = () => Array.from(crypto.getRandomValues(new Uint8Array(20)), (byte) => byte.toString(16).padStart(2, '0')).join('');

  const state = {
    commits: repository.commits,
    refs: repository.refs.map((ref) => ({ ...ref })),
    /** Branch corrente, o `null` se si è su un commit senza branch. */
    head: repository.head,
    detached: null,
    files: Prototype.changedFiles(),
    /** File messi da parte, per commit dello stash. */
    stashed: new Map(),
    /** Operazione ferma sui conflitti. */
    paused: null,
    draft: { subject: '', body: '', isAmending: false },
  };
  const past = [];
  let onChange = () => {};

  const byId = () => new Map(state.commits.map((commit) => [commit.id, commit]));
  const local = (name) => state.refs.find((ref) => ref.kind === 'local' && ref.name === name);
  const headId = () => (state.head === null ? state.detached : local(state.head).target);
  const headName = () => state.head ?? `commit ${headId().slice(0, 7)}`;
  const nameOf = (ref) => (ref.kind === 'remote' ? `${ref.remote}/${ref.name}` : ref.name);

  function moveHead(id) {
    if (state.head === null) {
      state.detached = id;
    } else {
      state.refs = state.refs.map((ref) => (ref === local(state.head) || (ref.kind === 'worktree' && ref.branch === state.head) ? { ...ref, target: id } : ref));
    }
  }

  function add(fields) {
    const commit = { id: newId(), body: '', author: AUTHOR, time: Date.now(), kind: 'commit', ...fields };
    state.commits = [commit, ...state.commits];
    return commit;
  }

  /** Toglie i commit che nessun branch, tag o stash raggiunge più. */
  function forgetUnreachable() {
    const kept = Prototype.reachable(byId(), [headId(), ...state.refs.map(({ target }) => target)]);
    state.commits = state.commits.filter(({ id }) => kept.has(id));
  }

  /** Esegue una modifica e la rende annullabile. `label` completa la frase "Annulla: …". */
  function record(label, message, change) {
    past.push({ label, before: { ...state } });
    change();
    onChange({ message, canUndo: state.paused === null });
  }

  const everything = () => true;
  const isStaged = (row) => row.isStaged === true;

  const setStaged = (path, indexes, value) => {
    state.files = state.files.map((file) =>
      path !== null && file.path !== path ? file : { ...file, rows: file.rows.map((row, index) => (row.isStaged !== undefined && row.kind !== 'same' && (indexes === null || indexes.has(index)) ? { ...row, isStaged: value } : row)) },
    );
    onChange({});
  };

  const filesOfCommit = (files) => Prototype.filesOn(files, 'staged').map(({ file, path, added, removed }) => [file.isNew ? 'A' : 'M', path, added, removed]);

  const operations = {
    stage: (path = null, indexes = null) => setStaged(path, indexes, true),
    unstage: (path = null, indexes = null) => setStaged(path, indexes, false),

    discard: (path, indexes, what) =>
      record(`${what} scartate`, `${what} scartate`, () => {
        state.files = Prototype.discardRows(state.files, path, indexes);
      }),
    discardAll: () =>
      record('modifiche scartate', 'Tutte le modifiche scartate', () => {
        state.files = [];
      }),

    commit: () => {
      const { subject, body, isAmending } = state.draft;
      record(isAmending ? 'ultimo commit modificato' : `commit «${subject}»`, isAmending ? 'Ultimo commit modificato' : `Commit creato su ${headName()}`, () => {
        const previous = byId().get(headId());
        const files = filesOfCommit(state.files);
        const parents = isAmending ? previous.parents : [headId()];
        moveHead(add({ parents, subject, body, files: isAmending ? [...Prototype.filesOf(previous), ...files] : files }).id);
        state.files = Prototype.settle(state.files, isStaged);
        state.draft = { subject: '', body: '', isAmending: false };
        forgetUnreachable();
      });
    },

    createBranch: (name, target, isSwitching) =>
      record(`branch ${name} creato`, `Branch ${name} creato`, () => {
        state.refs = [...state.refs, { kind: 'local', name, target, upstream: null }];
        if (isSwitching) {
          state.head = name;
        }
      }),
    switchTo: (ref) =>
      record(`passaggio a ${ref.name}`, `Ora sei su ${ref.name}`, () => {
        if (local(ref.name) === undefined) {
          state.refs = [...state.refs, { kind: 'local', name: ref.name, target: ref.target, upstream: ref.name }];
        }
        state.head = ref.name;
      }),
    detach: (id) =>
      record(`passaggio al commit ${id.slice(0, 7)}`, `Ora sei sul commit ${id.slice(0, 7)}, senza branch`, () => {
        state.head = null;
        state.detached = id;
      }),
    renameBranch: (ref, name) =>
      record(`branch ${ref.name} rinominato`, `${ref.name} ora si chiama ${name}`, () => {
        state.refs = state.refs.map((known) => (known === ref ? { ...ref, name } : known));
        state.head = state.head === ref.name ? name : state.head;
      }),
    deleteReference: (ref) =>
      record(`${ref.kind === 'tag' ? 'tag' : 'branch'} ${ref.name} eliminato`, `${ref.name} eliminato`, () => {
        state.refs = state.refs.filter((known) => known !== ref);
        forgetUnreachable();
      }),
    createTag: (name, target) =>
      record(`tag ${name} creato`, `Tag ${name} creato`, () => {
        state.refs = [...state.refs, { kind: 'tag', name, target }];
      }),

    stash: () =>
      record('modifiche messe da parte', 'Modifiche messe da parte: le trovi in Stash', () => {
        const base = byId().get(headId());
        const name = `Su ${headName()}: ${base.subject}`;
        const { id } = add({ kind: 'stash', parents: [base.id], subject: name });
        state.stashed = new Map(state.stashed).set(id, state.files);
        state.refs = [...state.refs, { kind: 'stash', name, target: id }];
        state.files = [];
      }),
    takeStash: (ref) =>
      record('stash ripreso', 'Modifiche riprese', () => {
        state.files = [...state.files, ...(state.stashed.get(ref.target) ?? Prototype.changedFiles().slice(2, 3))];
        state.refs = state.refs.filter((known) => known !== ref);
        forgetUnreachable();
      }),
    dropStash: (ref) =>
      record('stash eliminato', 'Stash eliminato', () => {
        state.refs = state.refs.filter((known) => known !== ref);
        forgetUnreachable();
      }),

    /** `isParking` mette da parte le modifiche d'intralcio: tornano da sole, comunque finisca. */
    merge: (ref, isParking = false) => {
      const from = nameOf(ref);
      const hasConflicts = ref.name === 'main';
      record(`unione di ${from}`, hasConflicts ? (isParking ? 'Modifiche messe da parte: tornano alla fine dell’unione' : null) : `${from} unito in ${headName()}`, () => {
        if (hasConflicts) {
          state.paused = {
            from,
            into: headName(),
            target: ref.target,
            parked: isParking ? state.files : null,
            conflicts: [
              { path: 'config/zones.yaml', about: 'cambiato da entrambi', choice: null },
              { path: 'src/irrigation/valves.ts', about: `eliminato in ${from}`, choice: null },
            ],
          };
          state.files = isParking ? [] : state.files;
        } else {
          moveHead(add({ parents: [headId(), ref.target], subject: `Merge branch '${from}'` }).id);
        }
      });
    },
    resolve: (path, choice) => {
      const conflicts = state.paused.conflicts.map((conflict) => (conflict.path === path ? { ...conflict, choice } : conflict));
      state.paused = { ...state.paused, conflicts };
      onChange({});
    },
    finishMerge: () => {
      const { from, into, target, parked } = state.paused;
      // Il merge era già stato registrato quando è iniziato: Annulla torna a prima di quello.
      moveHead(add({ parents: [headId(), target], subject: `Merge branch '${from}' into ${into}` }).id);
      state.files = parked ?? state.files;
      state.paused = null;
      onChange({ message: `${from} unito in ${into}${parked === null ? '' : ', modifiche rimesse a posto'}`, canUndo: true });
    },
    abandonMerge: () => {
      Object.assign(state, past.pop().before);
      onChange({ message: 'Unione abbandonata: tutto è tornato com’era' });
    },

    rebase: (ref) =>
      record(`rebase su ${nameOf(ref)}`, `${headName()} ora parte da ${nameOf(ref)}`, () => {
        const known = byId();
        const theirs = Prototype.reachable(known, [ref.target]);
        const mine = [];
        for (let id = headId(); theirs.has(id) === false; id = known.get(id).parents[0]) {
          mine.unshift(known.get(id));
        }
        let parent = ref.target;
        for (const commit of mine) {
          const files = Prototype.filesOf(commit);
          parent = add({ ...commit, id: newId(), parents: [parent], files }).id;
        }
        moveHead(parent);
        forgetUnreachable();
      }),
    cherryPick: (commit) =>
      record(`copia di «${commit.subject}»`, `Commit copiato su ${headName()}`, () => {
        moveHead(add({ parents: [headId()], subject: commit.subject, body: commit.body, author: commit.author, files: Prototype.filesOf(commit) }).id);
      }),
    revert: (commit) =>
      record(`commit contrario di «${commit.subject}»`, 'Creato un commit che toglie quelle modifiche', () => {
        moveHead(add({ parents: [headId()], subject: `Revert "${commit.subject}"`, body: `This reverts commit ${commit.id}.`, files: Prototype.filesOf(commit) }).id);
      }),
    reset: (id, isKeeping) =>
      record(`${headName()} riportato a ${id.slice(0, 7)}`, `${headName()} riportato a ${id.slice(0, 7)}`, () => {
        moveHead(id);
        if (isKeeping === false) {
          state.files = [];
        }
        forgetUnreachable();
      }),

    undo: () => {
      // Un'unione in pausa si completa o si abbandona.
      const last = state.paused === null ? past.pop() : undefined;
      if (last !== undefined) {
        Object.assign(state, last.before);
        onChange({ message: `Annullato: ${last.label}` });
      }
    },
  };

  Prototype.work = { state, operations, byId, headId, headName, nameOf, local, record, add, moveHead, everything, lastLabel: () => past.at(-1)?.label ?? null, follow: (listener) => (onChange = listener) };
})();
