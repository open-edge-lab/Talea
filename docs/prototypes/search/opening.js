// Prima che l'app cominci: chi trova un commit deve poterlo mostrare a destra e nel grafo.
'use strict';

(() => {
  const { createGraph } = Prototype;
  Prototype.createGraph = (options) => {
    Prototype.selectCommit = options.onSelect;
    return createGraph(options);
  };
})();
