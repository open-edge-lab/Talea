// Il prototipo comincia dove serve: account collegato, e la pull request grossa già aperta.
'use strict';

(() => {
  const { state, add, operations } = Prototype.work;
  const { title, author, branch } = Prototype.guided.request;

  // Il branch di chi l'ha proposta, con un commit suo.
  const main = state.refs.find(({ kind, name }) => kind === 'remote' && name === 'main');
  const { id: target } = add({ parents: [main.target], subject: title, author });
  state.refs = [...state.refs, { kind: 'remote', remote: 'origin', name: branch, target }];
  operations.stage('', new Set());

  const service = document.querySelector('#service');
  service.value = 'github';
  service.dispatchEvent(new Event('change'));
  document.querySelector('.requests .request')?.click();
  document.querySelector('.toast').hidden = true;
})();
