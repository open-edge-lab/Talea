import { screen, within } from '@testing-library/react';
import type { UserEvent } from '@testing-library/user-event';
import type {
  ChangeRequest,
  ChangeRequestSummary,
  HostedProject,
  ListedRequest,
  OpenRequests,
} from './generated/api';
import type { TestEngine } from './test-engine';
import { commitId } from './test-samples';
import { detailsPanel } from './test-screen';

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

/** Come la mostra l'elenco: il suo branch qui c'è già. */
export const listedRequest: ListedRequest = {
  request: requestSummary,
  localBranch: 'feature/one',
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

/** L'elenco delle richieste, nel pannello di sinistra. */
export async function requestsSection(name = 'Pull request') {
  return within(await screen.findByRole('region', { name }));
}

/** Apre la richiesta, che il servizio racconta così. */
export async function openRequest(
  engine: TestEngine,
  user: UserEvent,
  request: Partial<ChangeRequest> = {},
): Promise<void> {
  engine.answer('change_request.read', () => ({
    request: { ...changeRequest, ...request },
    localBranch: 'feature/one',
  }));
  const list = await requestsSection();
  await user.click(list.getByRole('button', { name: /^Group notifications/ }));
  await detailsPanel().findByText('The phone kept ringing.');
}
