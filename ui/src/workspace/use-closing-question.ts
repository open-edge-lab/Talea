import { useEffect } from 'react';
import { useStore } from 'zustand';
import type { StoreApi } from 'zustand/vanilla';
import { useMessages } from '../i18n/language';
import type { Shell } from '../transport/session';
import { askBeforeClosing } from '../transport/tauri';

/** Un conflitto composto a metà si perde chiudendo Talea: prima lo si chiede. */
export function useClosingQuestion(hasUnsaved: StoreApi<boolean>, shell: Shell): void {
  const { closing } = useMessages();
  const isUnsaved = useStore(hasUnsaved);
  useEffect(() => {
    if (shell === 'desktop') {
      void askBeforeClosing(isUnsaved === true ? closing : null);
      return;
    }
    if (isUnsaved === false) {
      return;
    }
    // Il testo della domanda lo mette il browser.
    const onLeave = (event: BeforeUnloadEvent) => event.preventDefault();
    window.addEventListener('beforeunload', onLeave);
    return () => window.removeEventListener('beforeunload', onLeave);
  }, [isUnsaved, closing, shell]);
}
