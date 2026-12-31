import type { Locator } from '@playwright/test';

/** Ciò che ci si aspetta di vedere: un elemento, se serve con un testo. */
export interface Expected {
  readonly selector: string;
  readonly text: string;
}

/**
 * Millisecondi dal clic a quando una cosa compare, o sparisce. Si misurano nella pagina, un fotogramma
 * alla volta: farlo da fuori li falserebbe.
 */
export async function timeOf(
  button: Locator,
  expected: Expected,
  change: 'appears' | 'disappears' = 'appears',
): Promise<number> {
  return button.evaluate(
    (element, { selector, text, isWanted }) =>
      new Promise<number>((done) => {
        const isThere = () =>
          [...document.querySelectorAll(selector)].some((found) =>
            (found.textContent ?? '').includes(text),
          );
        const started = performance.now();
        const look = () => {
          if (isThere() === isWanted) {
            done(performance.now() - started);
          } else {
            requestAnimationFrame(look);
          }
        };
        (element as HTMLElement).click();
        requestAnimationFrame(look);
      }),
    { ...expected, isWanted: change === 'appears' },
  );
}
