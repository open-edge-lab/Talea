// Che cosa trova una ricerca, sui dati inventati.
'use strict';

(() => {
  const { state } = Prototype.work;
  const { content, formerNames } = Prototype.search;
  const DAY = 86_400_000;

  const escaped = (text) => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  /** Un'espressione scritta a metà non è un errore da segnalare a ogni tasto: non trova nulla. */
  const patternOf = (text, { isExact, isRegex }) => {
    try {
      return new RegExp(isRegex ? text : escaped(text), isExact ? 'g' : 'gi');
    } catch {
      return /$^/g;
    }
  };
  const has = (pattern, text) => text.search(pattern) !== -1;

  /** Righe che un commit aggiunge o toglie, con il testo cercato. */
  const changedLines = (commit, pattern) =>
    Prototype.filesOf(commit).flatMap(([, path]) =>
      Prototype.diffOf(path)
        .split('\n')
        .filter((line) => /^[+-]/.test(line) && has(pattern, line.slice(1)))
        .slice(0, 1)
        .map((line) => ({ path, line })),
    );

  const CHECKS = {
    message: (value, options) => {
      const words = options.isRegex ? [patternOf(value, options)] : value.split(/\s+/).filter(Boolean).map((word) => patternOf(word, options));
      return (commit) => words.every((word) => has(word, `${commit.subject}\n${commit.body}`));
    },
    change: (value, options) => {
      const pattern = patternOf(value, options);
      return (commit) => commit.parents.length < 2 && changedLines(commit, pattern).length > 0;
    },
    files: (value) => {
      const names = [value, formerNames[value]?.name].filter(Boolean).map((name) => new RegExp(`^${escaped(name).replaceAll('\\*\\*', '.*').replaceAll('\\*', '[^/]*')}`, 'i'));
      return (commit) => commit.parents.length < 2 && Prototype.filesOf(commit).some(([, path]) => names.some((name) => has(name, path)));
    },
    author: (value) => (commit) => commit.author === value,
    since: (value) => (commit) => commit.time >= new Date(`${value}T00:00`).getTime(),
    until: (value) => (commit) => commit.time < new Date(`${value}T00:00`).getTime() + DAY,
    branch: (value) => {
      const ref = state.refs.find(({ kind, name }) => (kind === 'local' || kind === 'remote' || kind === 'tag') && name === value);
      const there = Prototype.reachable(Prototype.work.byId(), [ref?.target ?? Prototype.work.headId()]);
      return (commit) => there.has(commit.id);
    },
    merges: (value) => (commit) => commit.parents.length > 1 === (value === 'only'),
  };

  Prototype.search.patternOf = patternOf;
  Prototype.search.changedLines = changedLines;

  Prototype.search.findCommits = ({ conditions, options = {} }) => {
    const checks = conditions.filter(({ value }) => value !== '').map(({ kind, value }) => CHECKS[kind](value, options));
    return state.commits.filter((commit) => commit.kind === 'commit' && checks.every((check) => check(commit)));
  };

  Prototype.search.findLines = ({ conditions, options = {} }) => {
    const valueOf = (kind) => conditions.find((condition) => condition.kind === kind)?.value ?? '';
    if (valueOf('text') === '') {
      return [];
    }
    const pattern = patternOf(valueOf('text'), options);
    const place = valueOf('files').replace(/\*+$/, '');
    return Object.entries(content)
      .filter(([path]) => path.startsWith(place))
      .map(([path, lines]) => ({ path, lines: lines.map((text, index) => ({ text, number: index + 1 })).filter(({ text }) => has(pattern, text)) }))
      .filter(({ lines }) => lines.length > 0);
  };

  /** Testo con le parti trovate evidenziate. */
  Prototype.search.marked = (text, pattern) => {
    const parts = [];
    let from = 0;
    for (const { index, 0: found } of text.matchAll(pattern)) {
      if (found !== '') {
        parts.push(text.slice(from, index), Prototype.element('mark', {}, found));
        from = index + found.length;
      }
    }
    return [...parts, text.slice(from)];
  };
})();
