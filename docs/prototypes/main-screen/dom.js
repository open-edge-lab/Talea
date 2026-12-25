// Piccoli aiuti per creare elementi. I testi passano sempre come testo, mai come HTML.
'use strict';

(() => {
  const SVG = 'http://www.w3.org/2000/svg';

  Prototype.element = (tag, attributes = {}, ...children) => {
    const node = document.createElement(tag);
    for (const [name, value] of Object.entries(attributes)) {
      if (name.startsWith('on')) {
        node.addEventListener(name.slice(2), value);
      } else if (value !== undefined && value !== false) {
        node.setAttribute(name, value === true ? '' : value);
      }
    }
    node.append(...children.flat().filter((child) => child !== null && child !== undefined && child !== false));
    return node;
  };

  Prototype.icon = (name, size = '') => {
    const svg = document.createElementNS(SVG, 'svg');
    svg.setAttribute('class', `icon ${size}`);
    svg.setAttribute('aria-hidden', 'true');
    const use = document.createElementNS(SVG, 'use');
    use.setAttribute('href', `#i-${name}`);
    svg.append(use);
    return svg;
  };

  /** Testo con le parti cercate evidenziate. */
  Prototype.highlighted = (text, words) => {
    if (words.length === 0) {
      return [text];
    }
    const escaped = words.map((word) => word.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'));
    return text
      .split(new RegExp(`(${escaped.join('|')})`, 'gi'))
      .map((part, index) => (index % 2 === 1 ? Prototype.element('mark', {}, part) : part));
  };

  const { MINUTE, HOUR, DAY, now } = Prototype.time;
  const clock = new Intl.DateTimeFormat('it-IT', { hour: '2-digit', minute: '2-digit' });
  const day = new Intl.DateTimeFormat('it-IT', { day: 'numeric', month: 'short' });
  const dayAndYear = new Intl.DateTimeFormat('it-IT', { day: 'numeric', month: 'short', year: 'numeric' });
  const full = new Intl.DateTimeFormat('it-IT', { dateStyle: 'medium', timeStyle: 'short' });
  const midnight = new Date(now).setHours(0, 0, 0, 0);

  /** Data breve per l'elenco: l'ora serve solo per i giorni vicini. */
  Prototype.shortDate = (time) => {
    if (time >= midnight) {
      return `oggi ${clock.format(time)}`;
    }
    if (time >= midnight - DAY) {
      return `ieri ${clock.format(time)}`;
    }
    const isThisYear = new Date(time).getFullYear() === new Date(now).getFullYear();
    return (isThisYear ? day : dayAndYear).format(time);
  };

  Prototype.fullDate = (time) => full.format(time);

  Prototype.elapsed = (time) => {
    const passed = now - time;
    const [amount, one, many] =
      passed < HOUR
        ? [passed / MINUTE, 'minuto', 'minuti']
        : passed < DAY
          ? [passed / HOUR, 'ora', 'ore']
          : [passed / DAY, 'giorno', 'giorni'];
    const rounded = Math.max(1, Math.round(amount));
    return `${rounded} ${rounded === 1 ? one : many} fa`;
  };

  Prototype.number = (value) => value.toLocaleString('it-IT');
})();
