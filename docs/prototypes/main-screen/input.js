// Mouse e tastiera: ricerca, filtri, scorciatoie, tema e larghezza dei pannelli.
'use strict';

(() => {
  const { state, update, select, graph, element } = Prototype;
  const find = (selector) => document.querySelector(selector);
  const search = find('#search');
  const filters = find('#filters');

  let searchTimer = 0;
  search.addEventListener('input', () => {
    clearTimeout(searchTimer);
    searchTimer = setTimeout(() => {
      update({ words: search.value.toLowerCase().split(/\s+/).filter(Boolean) });
      if (state.words.length > 0 && Prototype.getModel().found.has(state.selected) === false) {
        find('.history').scrollTop = 0;
      }
    }, 90);
  });
  search.addEventListener('keydown', (event) => {
    if (event.key === 'Enter') {
      Prototype.step(event.shiftKey ? -1 : 1);
      event.stopPropagation();
    }
  });

  const authors = [...new Set(Prototype.repository.commits.map(({ author }) => author))].sort();
  filters.elements.author.append(...authors.map((author) => element('option', {}, author)));
  filters.addEventListener('input', () => {
    const { author, days, path } = filters.elements;
    update({ author: author.value, days: days.value, path: path.value.trim().toLowerCase() });
    find('#open-filters').classList.toggle('active', [author, days, path].some(({ value }) => value !== ''));
  });
  filters.addEventListener('submit', (event) => event.preventDefault());

  const toggleFilters = (isOpen) => {
    filters.hidden = isOpen === false;
    find('#open-filters').setAttribute('aria-expanded', String(isOpen));
  };
  find('#open-filters').addEventListener('click', () => toggleFilters(filters.hidden));
  document.addEventListener('pointerdown', (event) => {
    if (event.target.closest('.search') === null) {
      toggleFilters(false);
    }
  });

  const move = (distance) => {
    const { commits } = Prototype.getModel();
    const index = Math.min(commits.length - 1, Math.max(0, Prototype.indexOf(state.selected) + distance));
    select(commits[index].id);
  };
  const KEYS = {
    ArrowDown: () => move(1),
    ArrowUp: () => move(-1),
    PageDown: () => move(graph.pageSize()),
    PageUp: () => move(-graph.pageSize()),
    Home: () => move(-Number.MAX_SAFE_INTEGER),
    End: () => move(Number.MAX_SAFE_INTEGER),
    Enter: () => Prototype.openFile(Prototype.getFiles()[0][1]),
  };
  find('.history').addEventListener('keydown', (event) => {
    const action = KEYS[event.key];
    if (action !== undefined) {
      event.preventDefault();
      action();
    }
  });
  document.addEventListener('keydown', (event) => {
    if (event.key === '/' && event.target.closest('input, select') === null) {
      event.preventDefault();
      search.focus();
    } else if (event.key === 'Escape') {
      if (filters.hidden === false) {
        toggleFilters(false);
      } else if (state.openFile !== null) {
        Prototype.closeFile();
      } else if (search.value !== '') {
        Prototype.clearSearch();
      }
    }
  });

  const root = document.documentElement;
  find('#theme').addEventListener('click', () => {
    const isDark = getComputedStyle(root).colorScheme === 'dark' || (root.style.colorScheme === '' && matchMedia('(prefers-color-scheme: dark)').matches);
    root.style.colorScheme = isDark ? 'light' : 'dark';
    graph.refreshColors();
  });
  matchMedia('(prefers-color-scheme: dark)').addEventListener('change', graph.refreshColors);

  find('#go-to-head').addEventListener('click', () => Prototype.goTo(Prototype.head.target));
  find('#toggle-references').addEventListener('click', () => find('.app').classList.toggle('without-references'));
  for (const button of document.querySelectorAll('[data-later]')) {
    button.addEventListener('click', () => Prototype.say(button.dataset.later));
  }

  for (const handle of document.querySelectorAll('.handle')) {
    handle.addEventListener('pointerdown', (event) => {
      const app = find('.app');
      const { resizes, direction } = handle.dataset;
      const startWidth = Number.parseFloat(getComputedStyle(app).getPropertyValue(resizes));
      const resize = (moved) => {
        const width = startWidth + (moved.clientX - event.clientX) * Number(direction);
        app.style.setProperty(resizes, `${Math.min(560, Math.max(180, width))}px`);
      };
      handle.classList.add('dragging');
      handle.setPointerCapture(event.pointerId);
      handle.addEventListener('pointermove', resize);
      handle.addEventListener('lostpointercapture', () => {
        handle.classList.remove('dragging');
        handle.removeEventListener('pointermove', resize);
      }, { once: true });
    });
  }
})();
