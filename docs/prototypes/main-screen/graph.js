// Disegna la parte visibile della storia: linee e nodi su canvas, testi nel DOM.
'use strict';

(() => {
  const { element, icon, highlighted } = Prototype;
  const ROW = 28;
  const LANE = 16;
  const MARGIN = 18;
  const MAX_VISIBLE_LANES = 12;
  const ICONS = { local: 'local', remote: 'remote', tag: 'tag' };

  const xOf = (lane) => MARGIN + lane * LANE;

  Prototype.createGraph = ({ viewport, onSelect, onDraw }) => {
    const canvas = viewport.querySelector('canvas');
    const context = canvas.getContext('2d');
    const rows = viewport.querySelector('.rows');
    const shown = new Map();
    let model = null;
    let colors = {};
    let isScheduled = false;

    const readColors = () => {
      const probe = element('i', { hidden: true });
      viewport.append(probe);
      const resolve = (value) => {
        probe.style.color = value;
        return getComputedStyle(probe).color;
      };
      colors = { trunk: resolve('var(--trunk)'), surface: resolve('var(--surface)'), muted: resolve('var(--muted)') };
      for (let lane = 0; lane < 5; lane += 1) {
        colors[lane] = resolve(`var(--lane-${lane})`);
      }
      probe.remove();
    };

    const schedule = () => {
      if (isScheduled === false) {
        isScheduled = true;
        requestAnimationFrame(() => {
          isScheduled = false;
          const started = performance.now();
          drawRows();
          drawLines();
          onDraw(performance.now() - started);
        });
      }
    };

    const visibleRange = () => {
      const height = viewport.clientHeight - ROW;
      return {
        height,
        first: Math.max(0, Math.floor(viewport.scrollTop / ROW) - 1),
        last: Math.min(model.commits.length - 1, Math.ceil((viewport.scrollTop + height) / ROW) + 1),
      };
    };

    const createLabel = (reference, node) => {
      const tone = reference.kind === 'tag' ? undefined : node.color;
      const names = [reference.kind, reference.isCurrent && 'current'].filter(Boolean).join(' ');
      const glyphs = [icon(ICONS[reference.kind])];
      if (reference.isAlsoRemote === true) {
        glyphs.push(icon('remote'));
      }
      // Nei nomi con una cartella conta la fine: se manca spazio si accorcia la cartella.
      const slash = reference.name.lastIndexOf('/') + 1;
      const folder = slash > 0 && element('span', { class: 'folder' }, reference.name.slice(0, slash));
      return element('span', { class: `label ${names}`, 'data-tone': tone, title: reference.name }, glyphs, element('span', { class: 'name' }, folder, element('span', {}, reference.name.slice(slash))));
    };

    const createRow = (index) => {
      const commit = model.commits[index];
      const node = model.arrangement.nodes[index];
      const references = model.labels.get(commit.id) ?? [];
      const [firstReference, ...others] = references;
      const isMatch = model.matches === null || model.matches.has(commit.id);
      const state = [
        'row',
        commit.kind,
        commit.parents.length > 1 && 'merge',
        isMatch === false && 'dimmed',
        commit.id === model.selected && 'selected',
      ];
      const words = isMatch ? model.words : [];
      return element(
        'div',
        {
          class: state.filter(Boolean).join(' '),
          role: 'option',
          id: `row-${index}`,
          'aria-selected': String(commit.id === model.selected),
          style: `top:${index * ROW}px`,
          onpointerdown: () => onSelect(commit.id),
        },
        element(
          'span',
          { class: 'labels' },
          others.length > 0 && element('span', { class: 'more', title: references.map(({ name }) => name).join('\n') }, `+${others.length}`),
          firstReference !== undefined && createLabel(firstReference, node),
        ),
        element('span', {}),
        element('span', { class: 'subject' }, highlighted(commit.subject, words)),
        element('span', { class: 'author' }, highlighted(commit.author ?? '', words)),
        element('span', { class: 'date' }, commit.time === undefined ? '' : Prototype.shortDate(commit.time)),
        element('span', { class: 'sha' }, commit.kind === 'commit' ? highlighted(commit.id.slice(0, 7), words) : ''),
      );
    };

    const drawRows = () => {
      const { first, last } = visibleRange();
      for (const [index, row] of shown) {
        if (index < first || index > last) {
          row.remove();
          shown.delete(index);
        }
      }
      for (let index = first; index <= last; index += 1) {
        if (shown.has(index) === false) {
          const row = createRow(index);
          shown.set(index, row);
          rows.append(row);
        }
      }
    };

    /** Un ramo esce dal nodo di lato e sale lungo la propria corsia, come da un fusto. */
    const traceEdge = ({ from, to }, top, startsAtNode) => {
      const [x1, x2, bottom] = [xOf(from), xOf(to), top + ROW];
      context.moveTo(x1, top);
      if (x1 === x2) {
        context.lineTo(x2, bottom);
      } else if (startsAtNode) {
        context.bezierCurveTo(x1 + (x2 - x1) * 0.7, top + 3, x2, top + ROW * 0.32, x2, bottom);
      } else {
        context.bezierCurveTo(x1, bottom - ROW * 0.32, x2 + (x1 - x2) * 0.7, bottom - 3, x2, bottom);
      }
    };

    const drawNode = (commit, { lane, color }, y) => {
      const x = xOf(lane);
      const tone = colors[color];
      const isHead = commit.id === model.head;
      context.beginPath();
      context.lineWidth = 2;
      context.strokeStyle = tone;
      context.fillStyle = colors.surface;
      if (commit.kind === 'stash') {
        context.roundRect(x - 4.5, y - 4.5, 9, 9, 2);
      } else if (commit.kind === 'changes') {
        context.setLineDash([3, 2.6]);
        context.arc(x, y, 6, 0, 2 * Math.PI);
      } else if (isHead) {
        context.lineWidth = 2.5;
        context.arc(x, y, 7, 0, 2 * Math.PI);
      } else if (commit.parents.length > 1) {
        context.arc(x, y, 3.8, 0, 2 * Math.PI);
      } else {
        context.fillStyle = tone;
        context.arc(x, y, 4.6, 0, 2 * Math.PI);
      }
      context.fill();
      context.stroke();
      context.setLineDash([]);
      if (isHead) {
        context.beginPath();
        context.fillStyle = tone;
        context.arc(x, y, 3, 0, 2 * Math.PI);
        context.fill();
      }
    };

    const drawLines = () => {
      const { height, first, last } = visibleRange();
      const width = MARGIN * 2 + (Math.min(model.arrangement.width, MAX_VISIBLE_LANES) - 1) * LANE;
      const ratio = devicePixelRatio;
      canvas.width = Math.round(width * ratio);
      canvas.height = Math.round(height * ratio);
      canvas.style.width = `${width}px`;
      canvas.style.height = `${height}px`;
      context.setTransform(ratio, 0, 0, ratio, 0, -viewport.scrollTop * ratio);
      const middle = (index) => index * ROW + ROW / 2;
      const { nodes, gaps } = model.arrangement;
      const isDimmed = model.matches !== null;

      for (let index = first; index <= last; index += 1) {
        if (model.labels.has(model.commits[index].id)) {
          context.beginPath();
          context.globalAlpha = 0.5;
          context.lineWidth = 1.25;
          context.strokeStyle = colors[nodes[index].color];
          context.moveTo(0, middle(index));
          context.lineTo(xOf(nodes[index].lane), middle(index));
          context.stroke();
        }
      }
      context.globalAlpha = isDimmed ? 0.35 : 1;
      for (let index = Math.max(0, first - 1); index <= last; index += 1) {
        // Il tronco si disegna per ultimo: passa sopra agli altri.
        for (const edge of [...(gaps[index] ?? [])].sort((a, b) => Number(a.isTrunk ?? false) - Number(b.isTrunk ?? false))) {
          context.beginPath();
          context.strokeStyle = colors[edge.color];
          context.lineWidth = edge.isTrunk ? 4 : 2;
          context.setLineDash(edge.isDashed ? [4, 4] : []);
          traceEdge(edge, middle(index), edge.from === nodes[index].lane);
          context.stroke();
        }
      }
      context.setLineDash([]);
      for (let index = first; index <= last; index += 1) {
        const commit = model.commits[index];
        context.globalAlpha = isDimmed && model.matches.has(commit.id) === false ? 0.35 : 1;
        drawNode(commit, nodes[index], middle(index));
      }
      context.globalAlpha = 1;
    };

    const rebuildRows = () => {
      rows.replaceChildren();
      shown.clear();
      schedule();
    };

    viewport.addEventListener('scroll', schedule, { passive: true });
    new ResizeObserver(schedule).observe(viewport);
    readColors();

    return {
      show: (next) => {
        model = next;
        rows.style.height = `${model.commits.length * ROW}px`;
        const lanes = Math.min(model.arrangement.width, MAX_VISIBLE_LANES);
        viewport.style.setProperty('--graph', `${Math.max(72, MARGIN * 2 + (lanes - 1) * LANE)}px`);
        rebuildRows();
      },
      /** Porta la riga in vista; se è lontana la centra. */
      reveal: (index) => {
        const top = index * ROW;
        const height = viewport.clientHeight - ROW;
        const { scrollTop } = viewport;
        if (top < scrollTop || top + ROW > scrollTop + height) {
          const isNear = Math.abs(top - scrollTop) < height * 1.5;
          viewport.scrollTop = isNear ? (top < scrollTop ? top : top + ROW - height) : top - height / 3;
        }
      },
      pageSize: () => Math.max(1, Math.floor((viewport.clientHeight - ROW) / ROW) - 1),
      refreshColors: () => {
        readColors();
        schedule();
      },
    };
  };
})();
