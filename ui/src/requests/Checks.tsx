import { useState } from 'react';
import type { Check, CheckState } from '../generated/api';
import { useMessages } from '../i18n/language';
import { CheckMark } from './Mark';

/** Oltre, si vedono prima quelli che contano. */
const MOST_SHOWN = 6;
const ORDER: Readonly<Record<CheckState, number>> = {
  failed: 0,
  running: 1,
  passed: 2,
  skipped: 3,
};

/** Ciò che il servizio controlla da sé: per primo ciò che non va. */
export function Checks(props: { readonly title: string; readonly checks: readonly Check[] }) {
  const { title, checks } = props;
  const { requests: messages, number } = useMessages();
  const [isShowingAll, setIsShowingAll] = useState(false);
  const sorted = [...checks].sort((one, other) => ORDER[one.state] - ORDER[other.state]);
  const shown = isShowingAll === true ? sorted : sorted.slice(0, MOST_SHOWN);
  return (
    <section aria-label={title} className="request-section">
      <h2>
        {title} <span className="font-normal text-muted">{number(checks.length)}</span>
      </h2>
      <ul>
        {shown.map(({ name, state, seconds }, index) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: due controlli possono avere lo stesso nome
          <li key={index}>
            <CheckMark state={state} />
            <span className="min-w-0 flex-1 wrap-anywhere">{name}</span>
            <span className="text-muted">
              {seconds !== null && state === 'passed'
                ? messages.duration(seconds)
                : messages.checkStates[state]}
            </span>
          </li>
        ))}
      </ul>
      {shown.length < checks.length && (
        <button type="button" onClick={() => setIsShowingAll(true)} className="link">
          {messages.detail.allChecks(checks.length)}
        </button>
      )}
    </section>
  );
}
