import type { RefObject } from 'react';
import type { WorkTreeStatus } from '../generated/api';
import { useMessages } from '../i18n/language';
import { CHANGE_GROUPS, countChanges, filesOfGroup } from '../workspace/files';
import { FileList } from './FileList';
import { FilterNotice } from './FilterNotice';

/** File cambiati dopo l'ultimo commit, divisi per gruppo. */
export function ChangesView(props: {
  readonly status: WorkTreeStatus;
  readonly viewport: RefObject<HTMLElement | null>;
}) {
  const { status, viewport } = props;
  const messages = useMessages();
  return (
    <>
      <h1 className="px-4 pt-4 pb-3 text-[17px] leading-[1.3] font-[650]">
        {messages.details.localChanges}
      </h1>
      {countChanges(status) === 0 && <p className="px-4 text-muted">{messages.details.clean}</p>}
      {status.unstaged.length > 0 && <FilterNotice status={status} />}
      {CHANGE_GROUPS.filter((group) => status[group].length > 0).map((group) => (
        <div key={group} className="pb-2">
          <FileList
            title={messages.sections[group]}
            files={filesOfGroup(status, group)}
            lineCounts={null}
            viewport={viewport}
          />
        </div>
      ))}
    </>
  );
}
