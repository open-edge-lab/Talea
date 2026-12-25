// Dispone i commit in corsie. Funzione pura: stessi commit, stesso disegno.
'use strict';

(() => {
  const LANE_COLORS = 5;

  /**
   * `commits` va dal più recente al più vecchio. `trunk` contiene gli SHA della storia del branch
   * corrente: occupano sempre la prima corsia, così il tronco resta una linea dritta.
   *
   * Restituisce per ogni riga la posizione del nodo e, in `gaps`, i tratti fino alla riga dopo.
   */
  Prototype.arrange = (commits, trunk) => {
    const lanes = [];
    const nodes = [];
    const gaps = [];
    const lastUse = Array.from({ length: LANE_COLORS }, () => -1);
    const firstFree = commits.some((commit) => trunk.has(commit.id)) ? 1 : 0;

    const freeLane = () => {
      let lane = firstFree;
      while (lanes[lane] !== undefined) {
        lane += 1;
      }
      return lane;
    };
    // Un colore non usato dalle corsie aperte; se lo sono tutti, quello preso da più tempo.
    const newColor = (row) => {
      const used = new Set(lanes.filter(Boolean).map((lane) => lane.color));
      const order = lastUse.map((_, color) => color).sort((a, b) => lastUse[a] - lastUse[b]);
      const color = order.find((candidate) => used.has(candidate) === false) ?? order[0];
      lastUse[color] = row;
      return color;
    };

    commits.forEach((commit, row) => {
      const isTrunk = trunk.has(commit.id);
      const waiting = lanes.flatMap((lane, index) => (lane?.target === commit.id ? [index] : []));
      const own = isTrunk ? 0 : (waiting.find((index) => index > 0 || firstFree === 0) ?? freeLane());
      const color = isTrunk ? 'trunk' : (lanes[own]?.target === commit.id ? lanes[own].color : newColor(row));
      for (const index of waiting) {
        for (const edge of gaps[row - 1].filter((candidate) => candidate.to === index)) {
          edge.to = own;
        }
        delete lanes[index];
      }
      nodes.push({ lane: own, color });

      const gap = [];
      const parents = commit.visibleParents ?? commit.parents.map((id) => ({ id, isDirect: true }));
      const isDashed = commit.kind !== 'commit';
      parents.forEach((parent, position) => {
        const existing = lanes.findIndex((lane) => lane?.target === parent.id);
        if (position > 0 && existing >= 0) {
          gap.push({ from: own, to: existing, color: lanes[existing].color, isDashed: parent.isDirect === false });
          return;
        }
        const lane = position === 0 ? own : freeLane();
        const continuesTrunk = isTrunk && position === 0;
        lanes[lane] = {
          target: parent.id,
          color: position === 0 ? color : newColor(row),
          isTrunk: continuesTrunk,
          isDashed: isDashed || parent.isDirect === false,
          startsFrom: own,
        };
      });
      lanes.forEach((lane, index) => {
        gap.push({ from: lane.startsFrom ?? index, to: index, color: lane.color, isTrunk: lane.isTrunk, isDashed: lane.isDashed });
        delete lane.startsFrom;
      });
      gaps.push(gap);
    });
    // Larghezza che basta a 19 righe su 20: poche righe affollate non devono togliere spazio ai testi.
    const widths = gaps.map((gap) => 1 + gap.reduce((widest, { from, to }) => Math.max(widest, from, to), 0)).sort((a, b) => a - b);
    return { nodes, gaps, width: widths[Math.floor(widths.length * 0.95)] ?? 1 };
  };

  /** Storia del branch corrente seguendo solo il primo genitore. */
  Prototype.trunkOf = (byId, head) => {
    const trunk = new Set();
    for (let id = head; id !== undefined; id = byId.get(id)?.parents[0]) {
      trunk.add(id);
    }
    return trunk;
  };

  /** Commit raggiungibili da uno o più punti di partenza. */
  Prototype.reachable = (byId, starts) => {
    const found = new Set();
    const pending = [...starts];
    while (pending.length > 0) {
      const id = pending.pop();
      if (found.has(id) === false && byId.has(id)) {
        found.add(id);
        pending.push(...byId.get(id).parents);
      }
    }
    return found;
  };

  /**
   * Tiene solo i commit scelti, collegando ciascuno all'antenato più vicino ancora visibile. Un
   * collegamento che salta dei commit risulta indiretto, e viene tratteggiato.
   */
  Prototype.keepOnly = (commits, isKept) => {
    const nearest = new Map();
    for (let index = commits.length - 1; index >= 0; index -= 1) {
      const commit = commits[index];
      const above = isKept(commit) ? [commit.id] : commit.parents.flatMap((id) => nearest.get(id) ?? []);
      nearest.set(commit.id, above.slice(0, 1));
    }
    return commits.filter(isKept).map((commit) => {
      const [target] = commit.parents.flatMap((id) => nearest.get(id) ?? []);
      const visibleParents = target === undefined ? [] : [{ id: target, isDirect: commit.parents.includes(target) }];
      return { ...commit, visibleParents };
    });
  };
})();
