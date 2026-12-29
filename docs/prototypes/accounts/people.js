// Persone e immagini. Finché nessun account è collegato si vedono solo le iniziali.
'use strict';

(() => {
  const { element } = Prototype;
  const SVG = 'http://www.w3.org/2000/svg';

  /** I toni di un'immagine inventata: sfondo, capelli, viso e maglia. Chi non ne ha non è sul servizio. */
  const PEOPLE = {
    'Giulia Ferri': { login: 'giulia-ferri', look: ['#d9c7a3', '#5b3420', '#efc4a0', '#1f6f5c'] },
    'Marco Testa': { login: 'mtesta', look: ['#9fb9c9', '#22252b', '#d9a47c', '#8a3b2e'] },
    'Sara Conti': { login: 'saraconti', look: ['#c9b3cf', '#a8582a', '#f1cbb0', '#33406f'] },
    'Luca Moretti': { login: 'lucamor', look: ['#b8cda8', '#6d6a64', '#e3b48f', '#2c5d86'] },
    'Elena Riva': { login: 'eriva', look: ['#e0b8a6', '#17181c', '#c98e68', '#c9a227'] },
    'Davide Greco': { login: 'davide-greco', look: ['#a7c4c0', '#8d5a2f', '#eebf9b', '#5b3f72'] },
    'Nadia Costa': { login: 'nadiac', look: ['#d2cba0', '#3a1f16', '#a86f4c', '#b0483f'] },
    'Tom Becker': { login: null, look: null },
  };

  Prototype.ME = 'Giulia Ferri';
  Prototype.loginOf = (name) => PEOPLE[name]?.login ?? null;

  const shape = (name, attributes) => {
    const node = document.createElementNS(SVG, name);
    for (const [key, value] of Object.entries(attributes)) {
      node.setAttribute(key, value);
    }
    return node;
  };

  const portrait = ([background, hair, skin, shirt]) => {
    const picture = shape('svg', { viewBox: '0 0 32 32', 'aria-hidden': 'true' });
    picture.append(
      shape('rect', { width: 32, height: 32, fill: background }),
      shape('path', { d: 'M4 34a12 11 0 0 1 24 0z', fill: shirt }),
      shape('path', { d: 'M8.4 15.5a7.6 8.4 0 0 1 15.2 0v3.6H8.4z', fill: hair }),
      shape('rect', { x: 13.6, y: 18, width: 4.8, height: 6.4, rx: 2.2, fill: skin }),
      shape('ellipse', { cx: 16, cy: 14.8, rx: 5.3, ry: 6.3, fill: skin }),
      shape('path', { d: 'M10.4 13.2a5.8 6 0 0 1 11.2 0c-3.6.4-6-.8-7.4-2.3-.8 1.3-2 2.1-3.8 2.3z', fill: hair }),
    );
    return picture;
  };

  /** Il colore delle iniziali viene dal nome: la stessa persona ha sempre lo stesso. */
  const hueOf = (name) => [...name].reduce((sum, letter) => (sum * 31 + letter.charCodeAt(0)) % 360, 7);
  const initials = (name) =>
    name
      .split(' ')
      .map(([letter]) => letter)
      .slice(0, 2)
      .join('');

  /** Immagine di una persona, o le sue iniziali. Il nome sta già accanto: per chi ascolta la pagina non serve ripeterlo. */
  Prototype.pictureOf = (name, size = '') => {
    const look = Prototype.service() === null ? null : (PEOPLE[name]?.look ?? null);
    return element(
      'span',
      { class: `picture ${size}`, 'aria-hidden': 'true', style: `--hue:${hueOf(name)}` },
      look === null ? initials(name) : portrait(look),
    );
  };

  // Nella storia e nel dettaglio di un commit -----------------------------------------------

  const decorate = (node) => {
    const name = node.textContent.trim();
    if (name !== '' && node.querySelector('.picture') === null && Object.hasOwn(PEOPLE, name)) {
      node.prepend(Prototype.pictureOf(name, 'small'));
      node.title = name;
    }
  };
  const decorateAll = () => {
    for (const node of document.querySelectorAll('.rows .author, .details .facts dt + dd')) {
      decorate(node);
    }
  };
  new MutationObserver(decorateAll).observe(document.querySelector('.app'), { childList: true, subtree: true });

  /** Da chiamare quando si collega o si scollega un account. */
  Prototype.refreshPictures = () => {
    for (const picture of document.querySelectorAll('.rows .author .picture, .details .facts .picture')) {
      picture.remove();
    }
    decorateAll();
  };
})();
