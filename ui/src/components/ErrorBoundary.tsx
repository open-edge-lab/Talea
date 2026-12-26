import { Component, type ReactNode } from 'react';
import { useMessages } from '../i18n/language';

interface BoundaryState {
  /** Descrizione tecnica dell'errore che ha interrotto il disegno, se c'è stato. */
  readonly crash: string | null;
}

/**
 * Prende il posto di una schermata che non si riesce a disegnare: senza, resterebbe una pagina vuota.
 *
 * React permette di farlo solo con una classe.
 */
export class ErrorBoundary extends Component<{ readonly children: ReactNode }, BoundaryState> {
  override state: BoundaryState = { crash: null };

  static getDerivedStateFromError(error: unknown): BoundaryState {
    return { crash: String(error) };
  }

  override render(): ReactNode {
    const { crash } = this.state;
    return crash === null ? this.props.children : <Crashed detail={crash} />;
  }
}

function Crashed(props: { readonly detail: string }) {
  const { crash, technicalDetails } = useMessages();
  return (
    <main className="mx-auto grid max-w-xl justify-items-start gap-4 px-6 pt-[14vh]">
      <h1 className="text-xl font-[650]">{crash.title}</h1>
      <p>{crash.explanation}</p>
      <button type="button" className="button" onClick={() => window.location.reload()}>
        {crash.restart}
      </button>
      <details className="text-muted">
        <summary className="cursor-pointer">{technicalDetails}</summary>
        <pre className="mt-1 font-mono text-xs break-words whitespace-pre-wrap">{props.detail}</pre>
      </details>
    </main>
  );
}
