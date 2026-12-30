// Il ponte fra il commit che usa il progetto e quello che c'è nella cartella: un pezzetto di storia, con i cartellini del
// grafo. Se le due strade si sono divise si vedono tutte e due.
'use strict';

(() => {
  const { element, icon } = Prototype;
  const SVG = 'http://www.w3.org/2000/svg';
  const ROW = 42;
  const LANES = [11, 27];

  const shape = (name, attributes) => {
    const node = document.createElementNS(SVG, name);
    for (const [key, value] of Object.entries(attributes)) {
      node.setAttribute(key, value);
    }
    return node;
  };

  const label = (name, glyph, tone, title) => element('span', { class: `label ${tone}`, title, 'data-tone': tone === 'current' ? 'trunk' : '0' }, icon(glyph), element('span', { class: 'name' }, name));

  Prototype.bridgeOf = ({ ahead, behind, base, isHere }, project) => {
    const isSplit = ahead.length > 0 && behind.length > 0;
    const rows = [
      ...ahead.map((commit) => ({ commit, lane: 0, side: 'mine' })),
      ...behind.map((commit) => ({ commit, lane: isSplit ? 1 : 0, side: 'theirs' })),
      { commit: base, lane: 0, side: 'base' },
    ];
    const used = behind[0] ?? base;
    const current = ahead[0] ?? base;
    const drawing = shape('svg', { width: 38, height: rows.length * ROW, 'aria-hidden': 'true' });
    const place = (index) => ({ x: LANES[rows[index].lane], y: index * ROW + ROW / 2 });
    rows.forEach((row, index) => {
      // Ogni commit scende al precedente della sua strada; l'ultimo di ognuna arriva a quello in comune.
      const next = rows.findIndex((other, at) => at > index && (other.side === row.side || other.side === 'base'));
      if (next !== -1) {
        const [from, to] = [place(index), place(next)];
        const path = from.x === to.x ? `M${from.x} ${from.y}V${to.y}` : `M${from.x} ${from.y}V${to.y - 16}Q${from.x} ${to.y} ${to.x} ${to.y}`;
        drawing.append(shape('path', { d: path, class: `way ${row.side}` }));
      }
    });
    rows.forEach((row, index) => {
      const { x, y } = place(index);
      drawing.append(shape('circle', { cx: x, cy: y, r: 4.5, class: `node ${row.side}` }));
    });
    const lines = rows.map(({ commit }) =>
      element(
        'li',
        {},
        element(
          'span',
          { class: 'labels' },
          commit === used && label(project, 'tag', 'tag', `Il commit che usa ${project}`),
          commit === current && isHere && label('cartella', 'worktree', 'current', 'Dove si trova adesso la cartella'),
        ),
        element('span', { class: 'told' }, element('span', { class: 'subject', title: commit.subject }, commit.subject), element('span', { class: 'hint' }, `${commit.id}, ${commit.author}, ${Prototype.elapsed(commit.time)}`)),
      ),
    );
    return element('div', { class: 'bridge' }, element('ol', {}, ...lines), drawing);
  };
})();
