import { type RefObject, useCallback } from 'react';
import { Icon } from '../components/Icon';
import { Popup } from '../components/Popup';
import { useMessages } from '../i18n/language';
import { useLoaded } from '../state/use-loaded';
import { useActions, useWorkspace, useWorkspaceState } from '../workspace/context';

const PERIODS = [7, 30, 90, 365] as const;
const EXAMPLE_PATH = 'src/main.rs';

/** Ricerca nella storia per testo, autore e periodo. */
export function SearchBox(props: { readonly input: RefObject<HTMLInputElement | null> }) {
  const { search: messages } = useMessages();
  const actions = useActions();
  const criteria = useWorkspaceState((state) => state.criteria);
  const hasFilters = criteria.author !== null || criteria.days !== null || criteria.path !== '';
  return (
    <search className="ml-auto flex h-8 min-w-0 flex-[0_1_400px] items-center rounded-[5px] border border-line bg-field pl-2.5 focus-within:border-muted">
      <Icon name="search" />
      <input
        ref={props.input}
        type="search"
        value={criteria.text}
        onChange={(event) => actions.search({ ...criteria, text: event.target.value })}
        onKeyDown={(event) => {
          if (event.key === 'Enter') {
            void actions.goToMatch(event.shiftKey === true ? -1 : 1);
          }
        }}
        placeholder={messages.placeholder}
        aria-label={messages.label}
        autoComplete="off"
        spellCheck={false}
        className="h-full min-w-15 flex-1 px-2 outline-none placeholder:text-muted"
      />
      <Popup
        title={messages.filters}
        label={
          <>
            <Icon name="filter" />
            <span className={hasFilters === true ? 'font-bold' : ''}>{messages.filters}</span>
          </>
        }
        className="tool h-7.5"
        panelClassName="right-0 grid w-75 gap-3 p-3.5"
      >
        {() => <Filters />}
      </Popup>
    </search>
  );
}

function Filters() {
  const { search: messages } = useMessages();
  const actions = useActions();
  const criteria = useWorkspaceState((state) => state.criteria);
  const authors = useAuthors();
  const { author, days } = criteria;
  return (
    <>
      <label className="grid gap-1 text-muted">
        {messages.author}
        <select
          value={author ?? ''}
          onChange={({ target }) =>
            actions.search({ ...criteria, author: target.value === '' ? null : target.value })
          }
          className="field text-text"
        >
          <option value="">{messages.anyAuthor}</option>
          {authors.map((name) => (
            <option key={name}>{name}</option>
          ))}
        </select>
      </label>
      <label className="grid gap-1 text-muted">
        {messages.period}
        <select
          value={days ?? ''}
          onChange={({ target }) =>
            actions.search({
              ...criteria,
              days: target.value === '' ? null : Number(target.value),
            })
          }
          className="field text-text"
        >
          <option value="">{messages.anyPeriod}</option>
          {PERIODS.map((period) => (
            <option key={period} value={period}>
              {messages.lastDays(period)}
            </option>
          ))}
        </select>
      </label>
      <label className="grid gap-1 text-muted">
        {messages.path}
        <input
          value={criteria.path}
          onChange={({ target }) => actions.search({ ...criteria, path: target.value })}
          placeholder={EXAMPLE_PATH}
          autoComplete="off"
          spellCheck={false}
          className="field text-text"
        />
      </label>
    </>
  );
}

function useAuthors(): readonly string[] {
  const { transport, repository } = useWorkspace();
  const load = useCallback(
    () => transport.call('history.authors', { repository: repository.id }),
    [transport, repository],
  );
  const authors = useLoaded(load, { subject: repository, version: 0 });
  return authors.kind === 'ready' ? authors.value : [];
}
