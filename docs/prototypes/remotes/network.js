// Lavoro in rete: avanzamento nel pulsante che lo ha avviato, e la possibilità di fermarlo.
'use strict';

(() => {
  const { icon } = Prototype;
  let running = null;

  const pairOf = (name) => document.querySelector(`#${name}`);

  function show(name, text, percent) {
    const pair = pairOf(name);
    pair.classList.add('is-running');
    pair.style.setProperty('--done', `${percent}%`);
    pair.querySelector('.name').textContent = text;
    const arrow = pair.querySelector('.arrow');
    arrow.replaceChildren(icon('close', 'small'));
    arrow.title = 'Interrompi';
  }

  function rest(name) {
    const pair = pairOf(name);
    pair.classList.remove('is-running');
    pair.querySelector('.name').textContent = name === 'pull' ? 'Pull' : 'Push';
    const arrow = pair.querySelector('.arrow');
    arrow.replaceChildren(icon('down', 'small'));
    arrow.title = name === 'pull' ? 'Altri modi di ricevere' : 'Altri modi di inviare';
  }

  Prototype.isRunning = () => running !== null;

  /** Ferma ciò che è in corso. Vero se c'era qualcosa da fermare. */
  Prototype.interrupt = () => {
    const wasRunning = running !== null;
    if (wasRunning) {
      clearTimeout(running.timer);
      rest(running.name);
      running = null;
    }
    return wasRunning;
  };

  /**
   * Passi di un'operazione, uno dopo l'altro. Ogni passo ha un testo e la percentuale a cui arriva; quelli
   * in rete si vedono crescere. Alla fine chiama `onDone`.
   */
  Prototype.runSteps = (name, steps, onDone) => {
    let [index, percent] = [0, 0];
    const advance = () => {
      const { text, until, isNetwork } = steps[index];
      percent = isNetwork === true ? Math.min(until, percent + 9) : until;
      show(name, isNetwork === true ? `${text} ${percent}%` : text, percent);
      if (percent >= until) {
        index += 1;
      }
      running.timer = setTimeout(index < steps.length ? advance : finish, isNetwork === true ? 90 : 650);
    };
    const finish = () => {
      rest(name);
      running = null;
      onDone();
    };
    running = { name, timer: 0 };
    advance();
  };
})();
