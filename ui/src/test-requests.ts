import type {
  ChangeRequest,
  ChangeRequestSummary,
  HostedProject,
  ListedRequest,
  OpenRequests,
} from './generated/api';
import { commitId } from './test-samples';

export const hostedProject: HostedProject = {
  service: 'github',
  place: { server: 'https://github.com', project: 'serra/firmware' },
  remote: 'origin',
};

export const requestSummary: ChangeRequestSummary = {
  number: 12,
  title: 'Group notifications by greenhouse',
  author: { login: 'luca-moretti', name: 'Luca Moretti', picture: null },
  createdAt: 0,
  branch: 'feature/one',
  source: { kind: 'same_project' },
  into: 'main',
  head: commitId('b'),
  isDraft: false,
  checks: 'passed',
  isWaitingForMe: false,
};

export const changeRequest: ChangeRequest = {
  summary: requestSummary,
  state: 'open',
  base: commitId('a'),
  body: 'The phone kept ringing.',
  isOwn: false,
  checks: [{ name: 'build', state: 'passed', seconds: 90 }],
  reviews: [],
  comments: 0,
  mergeWays: ['merge', 'squash'],
  obstacle: null,
  deletesBranch: false,
};

/** Un progetto in cui sono aperte queste richieste. */
export function foundRequests(
  requests: readonly ListedRequest[],
  total = requests.length,
): OpenRequests {
  return {
    kind: 'found',
    projects: [hostedProject],
    current: hostedProject,
    usual: 'main',
    requests,
    total,
  };
}
