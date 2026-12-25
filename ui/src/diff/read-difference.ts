import type { FileDifference, RepositoryId } from '../generated/api';
import type { Result, Transport } from '../transport/transport';
import type { ListedFile } from '../workspace/files';

/** Chiede la differenza adatta al gruppo in cui si trova il file. */
export function readDifference(
  transport: Transport,
  repository: RepositoryId,
  { source, path, previousPath }: ListedFile,
): Promise<Result<FileDifference>> {
  switch (source.kind) {
    case 'commit': {
      const { commit } = source;
      return transport.call('diff.commit', { repository, commit, path, previousPath });
    }
    case 'staged':
      return transport.call('diff.staged', { repository, path, previousPath });
    case 'unstaged':
      return transport.call('diff.unstaged', { repository, path });
    case 'conflicted':
      return transport.call('diff.conflicted', { repository, path });
    case 'untracked':
      return transport.call('diff.untracked', { repository, path });
  }
}
