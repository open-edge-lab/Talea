import { useState } from 'react';
import { FailureNotice } from '../components/FailureNotice';
import { useMessages } from '../i18n/language';
import type { Failure } from '../transport/transport';
import { useActions } from './context';

/** Dà o toglie fiducia al repository aperto. */
export function TrustButton(props: { readonly isTrusted: boolean }) {
  const { isTrusted } = props;
  const { trust: messages } = useMessages();
  const actions = useActions();
  const [failure, setFailure] = useState<Failure | null>(null);
  const change = async () => setFailure(await actions.setTrusted(isTrusted === false));
  return (
    <>
      <button type="button" onClick={() => void change()} className="button">
        {isTrusted === true ? messages.distrust : messages.trust}
      </button>
      {failure !== null && <FailureNotice failure={failure} />}
    </>
  );
}
