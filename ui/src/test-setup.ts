import { cleanup } from '@testing-library/react';
import { afterEach, vi } from 'vitest';

// `jsdom` non impagina, non disegna e non avvia altri thread: queste parti del browser esistono ma non
// fanno nulla.
class IdleObserver {
  observe(): void {}
  disconnect(): void {}
}
class IdleWorker {
  postMessage(): void {}
  terminate(): void {}
}
vi.stubGlobal('Worker', IdleWorker);
vi.stubGlobal('ResizeObserver', IdleObserver);
vi.stubGlobal('IntersectionObserver', IdleObserver);
vi.stubGlobal('matchMedia', () => ({
  matches: false,
  addEventListener: () => {},
  removeEventListener: () => {},
}));
HTMLCanvasElement.prototype.getContext = () => null;
HTMLDialogElement.prototype.showModal = function showModal() {
  this.open = true;
};

afterEach(() => {
  cleanup();
  sessionStorage.clear();
  localStorage.clear();
});
