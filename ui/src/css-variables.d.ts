import 'react';

// React accetta le variabili CSS in `style`, ma i suoi tipi non le conoscono.
declare module 'react' {
  interface CSSProperties {
    [variable: `--${string}`]: string | number | undefined;
  }
}
