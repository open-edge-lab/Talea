import type { PictureId } from '../generated/api';
import type { Transport } from '../transport/transport';
import { createWatchedMap } from './watched-map';

/** Quante se ne tengono: molte più di quante se ne vedano insieme. */
const MOST = 300;
/** Dopo quanto si riprova a scaricarne una che non è arrivata. */
export const PATIENCE_MS = 60_000;

/** Le immagini delle persone, scaricate una volta sola. */
export interface Pictures {
  /** Ciò che serve per mostrarla. Niente finché non arriva. */
  readonly sourceOf: (id: PictureId) => string | null;
  /** Avvisa quando arriva, e la fa scaricare se manca. */
  readonly watch: (id: PictureId, listener: () => void) => () => void;
}

export function createPictures(transport: Transport): Pictures {
  const sources = createWatchedMap<PictureId, string>();
  /** Quando si è cominciato a scaricarle: quelle che non arrivano si richiedono più tardi. */
  const asked = new Map<PictureId, number>();
  const load = async (id: PictureId) => {
    asked.set(id, Date.now());
    const result = await transport.call('picture.read', { picture: id });
    if (result.ok === false) {
      return;
    }
    asked.delete(id);
    if (sources.size() >= MOST) {
      sources.forgetUnwatched();
    }
    const { kind, content } = result.value;
    sources.set(id, `data:image/${kind};base64,${content}`);
  };
  return {
    sourceOf: (id) => sources.get(id) ?? null,
    watch: (id, listener) => {
      const isWaiting = Date.now() - (asked.get(id) ?? 0) < PATIENCE_MS;
      if (sources.get(id) === undefined && isWaiting === false) {
        void load(id);
      }
      return sources.watch(id, listener);
    },
  };
}
