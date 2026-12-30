// Prima che l'app cominci: chi cambia i submodule deve poterle far ridisegnare tutto.
'use strict';

(() => {
  const { startScenarios, showLocalChanges, runSteps, work } = Prototype;
  const { follow } = work;
  work.follow = (listener) =>
    follow((news) => {
      listener(news);
      Prototype.redrawSubmodules?.();
    });
  Prototype.startScenarios = (refresh) => {
    Prototype.refresh = refresh;
    startScenarios(refresh);
  };

  /** Un submodule che si trova a un altro commit è una modifica del progetto, come un file. */
  Prototype.showLocalChanges = (panel, actions) => {
    showLocalChanges(panel, actions);
    Prototype.addSubmoduleChanges?.(panel);
  };

  /** Dopo un pull i submodule che nessuno ha toccato seguono il progetto. */
  Prototype.runSteps = (name, steps, onDone) => {
    const isFollowing = name === 'pull' && Prototype.hasNews?.() === true && steps.length > 1;
    runSteps(name, isFollowing ? [...steps, { text: 'Aggiorno i submodule', until: 100 }] : steps, () => {
      onDone();
      if (isFollowing) {
        Prototype.takeNews();
      }
    });
  };
})();
