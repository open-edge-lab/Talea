import { cleanup } from '@testing-library/react';
import { afterEach, vi } from 'vitest';

// `jsdom` non impagina e non disegna: queste parti del browser esistono ma non fanno nulla.
class IdleObserver {
  observe(): void {}
  disconnect(): void {}
}
vi.stubGlobal('ResizeObserver', IdleObserver);
vi.stubGlobal('IntersectionObserver', IdleObserver);
vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener: () => {} }));
HTMLCanvasElement.prototype.getContext = () => null;

afterEach(() => {
  cleanup();
  sessionStorage.clear();
  localStorage.clear();
});
