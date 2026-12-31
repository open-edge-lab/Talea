// Le chiavi inventate, e che cosa ne pensano i servizi.
'use strict';

(() => {
  const { element } = Prototype;

  const OLD = {
    file: 'id_ed25519',
    kind: 'Ed25519',
    created: '12 marzo 2024',
    note: 'giulia@fisso',
    text: 'ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIB8vW2o0mJxq4Yt1sKc7uR5pZ3nQe9LhT6fXa2dGkMbV giulia@fisso',
  };
  const WEAK = {
    file: 'id_rsa',
    kind: 'RSA 1024',
    created: '3 maggio 2013',
    note: 'giulia@vecchio-portatile',
    isWeak: true,
    text: 'ssh-rsa AAAAB3NzaC1yc2EAAAADAQABAAAAgQDf0mN4q8LxVh2sT1yJ7wPz5kRb9cUe3aGn6oXiQvW0tKrMj4dYpLs8EuZ1fBhC7xOaI2gNq5vRwTk9mJ3lPbS6eDyUcHn0oWzXr4tVi8sQfAa1jKg7uMd2pLbE5yRhCw== giulia@vecchio-portatile',
  };

  /** Servizi in cui la chiave si può caricare. Di un server aziendale Talea non conosce la pagina. */
  Prototype.KEY_SERVICES = {
    'github.com': { name: 'GitHub', page: 'github.com/settings/ssh/new', login: 'giuliaferri' },
    'gitlab.com': { name: 'GitLab', page: 'gitlab.com/-/user_settings/ssh_keys', login: 'giulia.ferri' },
    'git.example.com': { name: 'git.example.com', page: null, login: 'giulia' },
  };

  const SCENARIOS = {
    none: { label: 'nessuna chiave', keys: [], accepted: {} },
    works: { label: 'una chiave che funziona', keys: [OLD], accepted: { 'github.com': ['id_ed25519'], 'gitlab.com': ['id_ed25519'] } },
    refused: { label: 'una chiave che GitLab non accetta più', keys: [OLD], accepted: { 'github.com': ['id_ed25519'] }, refusedBy: 'gitlab.com' },
    weak: { label: 'una chiave troppo debole', keys: [WEAK], accepted: {} },
  };

  let current = 'none';
  const state = { keys: [], accepted: {}, tried: {} };
  Prototype.sshKeys = state;
  Prototype.keysScenario = () => SCENARIOS[current];

  function start() {
    const { keys, accepted } = SCENARIOS[current];
    state.keys = [...keys];
    state.accepted = Object.fromEntries(Object.entries(accepted).map(([server, files]) => [server, [...files]]));
    state.tried = {};
  }

  Prototype.startKeys = (onChange) => {
    const select = document.querySelector('#keys-scenario');
    select.append(...Object.entries(SCENARIOS).map(([value, { label }]) => element('option', { value }, label)));
    select.addEventListener('change', () => {
      current = select.value;
      start();
      onChange();
    });
    start();
  };
})();
