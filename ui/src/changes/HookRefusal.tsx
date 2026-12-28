import { Refusal } from '../components/Refusal';
import { useMessages } from '../i18n/language';

/** Un hook ha rifiutato un commit. */
export function HookRefusal(props: { readonly output: string }) {
  const { refused, refusedInSilence } = useMessages().changing.commit;
  const { output } = props;
  return <Refusal summary={output === '' ? refusedInSilence : refused} output={output} />;
}
