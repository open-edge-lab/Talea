// Submodule inventati. Di ognuno si sa quale commit usa il progetto (`base`, o l'ultimo di `behind`) e a quale si trova la
// cartella (`base`, o l'ultimo di `ahead`).
'use strict';

(() => {
  const HOUR = 3_600_000;
  const commit = (id, subject, author, hours) => ({ id, subject, author, time: Date.now() - hours * HOUR });

  const FIRMWARE = {
    name: 'firmware',
    path: 'vendor/valve-firmware',
    address: 'github.com/serra/valve-firmware',
    base: commit('52d80fa', 'report the position every second', 'Nadia Costa', 70),
  };
  const PROTOCOL = {
    name: 'protocol',
    path: 'shared/protocol',
    address: 'github.com/serra/protocol',
    base: commit('8a33f01', 'version the handshake', 'Luca Moretti', 90),
  };
  const THEME = {
    name: 'theme',
    path: 'docs/theme',
    address: 'git.nordlicht.example/docs/theme',
    isNewServer: true,
    base: commit('d1c6e90', 'darker borders in tables', 'Mara Lind', 400),
  };
  const MINE = [commit('e04c9b2', 'add a frame for soil moisture', 'Giulia Ferri', 1.2), commit('17fa6d8', 'accept readings without a unit', 'Giulia Ferri', 2)];

  /** `ahead` sono commit che ci sono solo nella cartella, `behind` quelli che il progetto usa e lì mancano. */
  const here = (known, changes = {}) => ({ isHere: true, ahead: [], behind: [], files: 0, branch: null, isRegistered: false, ...known, ...changes });

  const SCENARIOS = {
    mine: {
      label: 'hai fatto due commit dentro protocol',
      submodules: () => [here(FIRMWARE), here(PROTOCOL, { ahead: MINE }), here(THEME)],
    },
    fresh: {
      label: 'hai appena clonato il progetto',
      submodules: () => [FIRMWARE, PROTOCOL, THEME].map((known) => here(known, { isHere: false })),
    },
    pulled: {
      label: 'un collega ne ha aggiornati due: fai Pull',
      submodules: () => [here(FIRMWARE), here(PROTOCOL, { ahead: MINE, files: 1 }), here(THEME)],
      arriving: ['build: use valve firmware 3.2 and the shorter protocol'],
      news: {
        firmware: [commit('9be41c7', 'close the valve when the pressure drops', 'Nadia Costa', 20)],
        protocol: [commit('b7720ad', 'compress repeated readings', 'Luca Moretti', 26)],
      },
    },
    quiet: {
      label: 'è tutto al suo posto',
      submodules: () => [here(FIRMWARE), here(PROTOCOL), here(THEME)],
    },
  };

  // Stanno con il resto dello stato: così Annulla li riporta indietro come tutto il resto.
  const { state } = Prototype.work;
  Object.defineProperty(Prototype, 'submodules', { get: () => state.submodules, set: (known) => (state.submodules = known) });
  Prototype.submoduleScenarios = SCENARIOS;
  Prototype.submodules = SCENARIOS.mine.submodules();
  /** Cambia un submodule: gli altri, e chi li ha già letti, non se ne accorgono. */
  Prototype.changeSubmodule = (name, changes) => {
    Prototype.submodules = Prototype.submodules.map((known) => (known.name === name ? { ...known, ...changes } : known));
  };
})();
