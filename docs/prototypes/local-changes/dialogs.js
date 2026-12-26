// Menu, domande e avvisi.
'use strict';

(() => {
  const { element, icon } = Prototype;

  /** Menu vicino al puntatore. `null` fra le voci è una riga di separazione. */
  Prototype.openMenu = (x, y, title, items) => {
    document.querySelector('.menu')?.remove();
    const close = () => menu.remove();
    const entry = ({ label, detail, tone, run }) =>
      element(
        'button',
        { type: 'button', role: 'menuitem', class: `menu-item ${tone ?? ''}`, onclick: () => (close(), run()) },
        element('span', {}, label),
        detail !== undefined && element('span', { class: 'menu-detail' }, detail),
      );
    const menu = element('div', { class: 'menu', role: 'menu', 'aria-label': title, tabindex: '-1' }, element('p', { class: 'menu-title' }, title), ...items.map((item) => (item === null ? element('hr') : entry(item))));
    document.body.append(menu);
    const { width, height } = menu.getBoundingClientRect();
    menu.style.left = `${Math.max(8, Math.min(x, innerWidth - width - 8))}px`;
    menu.style.top = `${Math.max(8, Math.min(y, innerHeight - height - 8))}px`;
    const entries = [...menu.querySelectorAll('.menu-item')];
    entries[0]?.focus();
    menu.addEventListener('keydown', (event) => {
      const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
      if (step !== undefined) {
        event.preventDefault();
        entries[(entries.indexOf(document.activeElement) + step + entries.length) % entries.length].focus();
      }
      if (event.key === 'Escape') {
        event.stopPropagation();
        close();
      }
    });
    menu.addEventListener('focusout', (event) => menu.contains(event.relatedTarget) === false && setTimeout(close, 0));
  };

  /**
   * Domanda in primo piano. `yes` dice che cosa succede, `no` che cosa resta com'è: mai solo OK e Annulla,
   * anche perché qui Annulla vuol dire tornare indietro.
   */
  Prototype.ask = ({ title, content = [], yes, no = 'Chiudi', isDangerous = false, onYes }) => {
    const accept = element('button', { type: 'submit', class: isDangerous ? 'button danger' : 'button strong' }, yes);
    const form = element(
      'form',
      {
        method: 'dialog',
        onsubmit: (event) => {
          event.preventDefault();
          const failure = onYes(new FormData(form));
          if (typeof failure === 'string') {
            form.querySelector('.problem').textContent = failure;
          } else {
            dialog.close();
          }
        },
      },
      element('h2', {}, title),
      ...content,
      element('p', { class: 'problem', role: 'alert' }),
      element('div', { class: 'answers' }, element('button', { type: 'button', class: 'button', onclick: () => dialog.close() }, no), accept),
    );
    const dialog = element('dialog', { 'aria-label': title }, form);
    dialog.addEventListener('close', () => dialog.remove());
    dialog.addEventListener('keydown', (event) => event.key === 'Escape' && event.stopPropagation());
    document.body.append(dialog);
    dialog.showModal();
    (form.querySelector('input:not([type="checkbox"])') ?? accept).focus();
  };

  let timer = 0;
  /** Avviso in basso, con la possibilità di tornare subito indietro. */
  Prototype.say = (text, onUndo) => {
    const toast = document.querySelector('.toast');
    toast.replaceChildren(text, ...(onUndo === undefined ? [] : [element('button', { type: 'button', onclick: () => ((toast.hidden = true), onUndo()) }, icon('undo'), 'Annulla')]));
    toast.hidden = false;
    clearTimeout(timer);
    timer = setTimeout(() => (toast.hidden = true), onUndo === undefined ? 2600 : 6000);
  };
})();
