// Pannello dei riferimenti: branch, remoti, tag, stash e worktree.
'use strict';

(() => {
  const { element, icon } = Prototype;
  const SECTIONS = [
    { kind: 'local', title: 'Branch locali', isOpen: true },
    { kind: 'remote', title: 'Remoti', isOpen: true },
    { kind: 'worktree', title: 'Worktree', isOpen: true },
    { kind: 'stash', title: 'Stash', isOpen: true },
    { kind: 'tag', title: 'Tag', isOpen: false },
  ];
  const ICONS = { local: 'branch', remote: 'branch', worktree: 'worktree', stash: 'stash', tag: 'tag' };

  Prototype.keyOf = ({ kind, name }) => `${kind}:${name}`;

  Prototype.createReferences = ({ panel, references, distances, actions }) => {
    const list = element('div', {});
    let filter = '';
    let state = { isolated: null, hidden: new Set() };
    let tones = new Map();

    const toggle = (name, title, isPressed, onclick) =>
      element('button', { type: 'button', title, 'aria-label': title, 'aria-pressed': String(isPressed), onclick }, icon(name));

    const createReference = (reference, label, depth) => {
      const key = Prototype.keyOf(reference);
      const isHidden = state.hidden.has(key);
      const canFilter = reference.kind === 'local' || reference.kind === 'remote';
      const glyph = icon(ICONS[reference.kind]);
      if (canFilter && tones.has(reference.target)) {
        glyph.dataset.tone = tones.get(reference.target);
      }
      return element(
        'div',
        {
          class: ['reference', reference.isCurrent && 'current', isHidden && 'hidden'].filter(Boolean).join(' '),
          style: `--depth:${depth}`,
        },
        glyph,
        element('button', { type: 'button', class: 'open', title: reference.name, onclick: () => actions.goTo(reference.target) }, label),
        element('span', { class: 'distance' }, distances.get(key) ?? reference.branch ?? ''),
        canFilter &&
          element(
            'span',
            { class: 'visibility' },
            toggle('isolate', 'Mostra solo questo branch', state.isolated === key, () => actions.isolate(key)),
            toggle('hide', isHidden ? 'Mostra di nuovo' : 'Nascondi dal grafo', isHidden, () => actions.hide(key)),
          ),
      );
    };

    /** I nomi con `/` formano cartelle: `feature/uno` e `feature/due` stanno insieme. */
    const createTree = (items, depth) => {
      const folders = new Map();
      const leaves = [];
      for (const item of items) {
        const [head, ...rest] = item.path;
        if (rest.length === 0) {
          leaves.push(item);
        } else {
          folders.set(head, [...(folders.get(head) ?? []), { ...item, path: rest }]);
        }
      }
      return [
        ...leaves.map(({ reference, path }) => createReference(reference, path[0], depth)),
        ...[...folders].map(([name, children]) =>
          element(
            'details',
            { class: 'folder', open: true },
            element('summary', { style: `padding-left:${12 + depth * 14}px` }, icon('chevron', 'small'), name),
            createTree(children, depth + 1),
          ),
        ),
      ];
    };

    const render = () => {
      const openSections = new Map([...list.querySelectorAll('[data-kind]')].map((section) => [section.dataset.kind, section.open]));
      list.replaceChildren(
        ...SECTIONS.map(({ kind, title, isOpen }) => {
          const all = references.filter((reference) => reference.kind === kind);
          const found = all.filter(({ name }) => name.toLowerCase().includes(filter));
          const items = found.map((reference) => ({
            reference,
            path: kind === 'local' ? reference.name.split('/') : kind === 'remote' ? [reference.remote, ...reference.name.split('/')] : [reference.name],
          }));
          return element(
            'details',
            { 'data-kind': kind, open: filter !== '' ? found.length > 0 : (openSections.get(kind) ?? isOpen) },
            element('summary', {}, icon('chevron', 'small'), title, element('span', { class: 'count' }, filter === '' ? all.length : `${found.length} di ${all.length}`)),
            createTree(items, 1),
          );
        }),
      );
    };

    panel.append(
      element(
        'div',
        { class: 'find' },
        element('input', {
          type: 'search',
          placeholder: 'Trova un branch o un tag',
          'aria-label': 'Trova un branch o un tag',
          oninput: (event) => {
            filter = event.target.value.trim().toLowerCase();
            render();
          },
        }),
      ),
      list,
    );
    return {
      /** `tones` associa a ogni commit in vista il colore della sua corsia. */
      update: (nextState, nextTones) => {
        state = nextState;
        tones = nextTones;
        render();
      },
    };
  };
})();
