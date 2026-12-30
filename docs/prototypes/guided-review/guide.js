// La guida mentre la si legge: a che punto è, che cosa si è visto e che cosa si è deciso.
'use strict';

(() => {
  const { guided } = Prototype;
  const { chapters, remarks, later } = guided;
  const listeners = [];

  const fresh = () => ({
    /** `none`, `reading` mentre l'LLM scrive, `ready`, oppure `failed`. */
    phase: 'none',
    /** Chi torna al grafo ritrova la guida dov'era. */
    isShown: false,
    written: 0,
    opened: 0,
    seen: new Set(),
    /** Per ogni osservazione: `kept`, `dropped`, o niente finché non si è deciso. */
    decisions: new Map(),
    comments: new Map(remarks.map(({ id, comment }) => [id, comment])),
    checked: new Set(),
    questions: new Map(),
    /** Capitoli cambiati dagli ultimi commit. */
    stale: new Set(),
    isUpdated: false,
  });
  let guide = fresh();
  let timer = 0;
  let isFailing = false;

  const announce = () => listeners.forEach((listener) => listener(guide));
  const change = (next) => {
    guide = { ...guide, ...next };
    announce();
  };

  function write(from) {
    clearTimeout(timer);
    if (isFailing && from === 2) {
      change({ phase: 'failed' });
      return;
    }
    if (from === chapters.length) {
      change({ phase: 'ready', written: from });
      return;
    }
    change({ phase: 'reading', written: from });
    timer = setTimeout(() => write(from + 1), from === 0 ? 1500 : 420);
  }

  const solved = () => (guide.isUpdated ? later.solved : null);

  Prototype.guide = {
    now: () => guide,
    whenItChanges: (listener) => listeners.push(listener),
    start: () => ((guide = { ...fresh(), isShown: true }), write(0)),
    resume: () => write(guide.written),
    enter: () => change({ isShown: true }),
    leave: () => change({ isShown: false }),
    interrupt: () => (clearTimeout(timer), change(fresh())),
    open: (index) => change({ opened: Math.max(0, Math.min(chapters.length - 1, index)) }),

    /** Un capitolo visto passa al prossimo che manca, anche se sta prima. */
    seeAndGoOn: () => {
      const seen = new Set(guide.seen).add(guide.opened);
      const after = chapters.map((_, index) => (guide.opened + 1 + index) % chapters.length);
      const next = after.find((index) => seen.has(index) === false);
      change({ seen, opened: next ?? guide.opened });
      return next !== undefined;
    },

    decide: (id, decision) => {
      const decisions = new Map(guide.decisions);
      if (decisions.get(id) === decision) {
        decisions.delete(id);
      } else {
        decisions.set(id, decision);
      }
      change({ decisions });
    },
    rewrite: (id, text) => guide.comments.set(id, text),
    check: (key) => {
      const checked = new Set(guide.checked);
      if (checked.delete(key) === false) {
        checked.add(key);
      }
      change({ checked });
    },
    answer: (index, question, text, place) => {
      const questions = new Map(guide.questions);
      questions.set(index, [...(questions.get(index) ?? []), { question, text, place }]);
      change({ questions });
    },

    /** Osservazioni che valgono ancora: una corretta dagli ultimi commit non si invia. */
    standing: () => remarks.filter(({ id }) => id !== solved()),
    isSolved: (id) => id === solved(),
    kept: () => remarks.filter(({ id }) => id !== solved() && guide.decisions.get(id) === 'kept'),
    undecided: () => remarks.filter(({ id }) => id !== solved() && guide.decisions.has(id) === false),

    // Ciò che succede intanto, scelto in basso nel prototipo.
    arrive: () => {
      const seen = new Set([...guide.seen].filter((index) => later.chapters.includes(index) === false));
      change({ stale: new Set(later.chapters), seen });
    },
    update: () => change({ stale: new Set(), isUpdated: true, opened: later.chapters[0] }),
    fail: (value) => (isFailing = value),
  };
})();
