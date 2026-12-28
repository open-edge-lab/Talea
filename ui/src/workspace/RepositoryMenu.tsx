import { CloneButton } from '../cloning/CloneButton';
import { Icon } from '../components/Icon';
import { OpenRepositoryForm } from '../components/OpenRepositoryForm';
import { Popup } from '../components/Popup';
import { RecentRepositories } from '../components/RecentRepositories';
import { useMessages } from '../i18n/language';
import type { OpeningState } from '../state/repository-store';
import type { Shell } from '../transport/session';
import { useWorkspace } from './context';
import { DistrustButton } from './TrustButton';
import { usePrograms } from './use-programs';

/** Modo di aprire un altro repository. */
export interface RepositoryOpener {
  readonly shell: Shell;
  readonly opening: OpeningState;
  /** Vero se è stato aperto. */
  readonly open: (path: string) => Promise<boolean>;
}

/** Nome del repository aperto, da cui si passa a un altro. */
export function RepositoryMenu(props: { readonly opener: RepositoryOpener }) {
  const { opener } = props;
  const { transport, repository } = useWorkspace();
  const { toolbar } = useMessages();
  const { layout } = repository;
  return (
    <Popup
      title={toolbar.openAnother}
      label={
        <>
          <strong className="max-w-60 truncate font-[650]">{repository.name}</strong>
          <Icon name="down" isSmall />
        </>
      }
      className="tool"
      panelClassName="left-0 grid w-130 gap-5 p-4"
    >
      {(close) => {
        const open = async (path: string) => {
          if ((await opener.open(path)) === true) {
            close();
          }
        };
        return (
          <>
            <TrustStatus />
            <RecentRepositories
              transport={transport}
              current={layout.kind === 'bare' ? layout.gitDir : layout.workTree}
              onOpen={(path) => void open(path)}
            />
            <OpenRepositoryForm shell={opener.shell} opening={opener.opening} onOpen={open} />
            <CloneButton transport={transport} opener={opener} />
          </>
        );
      }}
    </Popup>
  );
}

const NO_FILES: readonly string[] = [];

/** Ricorda all'utente la fiducia data, con il modo di toglierla. */
function TrustStatus() {
  const { trust: messages } = useMessages();
  const programs = usePrograms(NO_FILES);
  return (
    programs?.isTrusted === true && (
      <div className="flex items-center justify-between gap-4">
        <p>{messages.trusted}</p>
        <DistrustButton />
      </div>
    )
  );
}
