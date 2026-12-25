import { describe, expect, it } from 'vitest';
import type { AppError, Repository, RepositoryChange } from '../generated/api';
import { type RawAnswer, transportOver, type Wire } from './transport';

const repository: Repository = {
  id: '/work/talea',
  name: 'talea',
  layout: {
    kind: 'work_tree',
    workTree: '/work/talea',
    gitDir: '/work/talea/.git',
    commonDir: '/work/talea/.git',
  },
};
const error: AppError = { code: 'repository_not_found', detail: 'nothing here', requestId: 'a-1' };

function open(send: () => Promise<RawAnswer>) {
  const transport = transportOver({ send, listen: send });
  return transport.call('repo.open', { path: '/work/talea' });
}

describe('transport', () => {
  it('delivers an answer with the expected shape', async () => {
    const result = await open(async () => ({ succeeded: true, content: repository }));
    expect(result).toEqual({ ok: true, value: repository });
  });

  it('delivers the error described by the engine', async () => {
    const result = await open(async () => ({ succeeded: false, content: error }));
    expect(result).toEqual({ ok: false, failure: { kind: 'engine', error } });
  });

  it.each([
    ['a success without required fields', true, { id: '/work/talea' }],
    [
      'a success with a layout from another version',
      true,
      { ...repository, layout: { kind: 'x' } },
    ],
    ['an error without a known code', false, { ...error, code: 'from_the_future' }],
    ['an error page of another program', false, '<html>Not found</html>'],
    ['an empty answer', true, null],
  ])('refuses %s', async (_description, succeeded, content) => {
    const result = await open(async () => ({ succeeded, content }));
    expect(result).toMatchObject({ ok: false, failure: { kind: 'unexpected_answer' } });
  });

  it('reports an engine that cannot be reached', async () => {
    const result = await open(async () => {
      throw new TypeError('Failed to fetch');
    });
    expect(result).toMatchObject({ ok: false, failure: { kind: 'unreachable' } });
  });
});

describe('repository changes', () => {
  function watch(listen: Wire['listen'], signal = new AbortController().signal) {
    const changes: RepositoryChange[] = [];
    const transport = transportOver({ send: () => Promise.reject(new Error('not used')), listen });
    const listener = {
      onStart: () => {},
      onChange: (change: RepositoryChange) => changes.push(change),
    };
    return { changes, ended: transport.watch('/work/talea', listener, signal) };
  }
  const end: RawAnswer = { succeeded: true, content: null };

  it('delivers changes, and anything unknown as a change of everything', async () => {
    const { changes, ended } = watch(async (_, { onMessage }) => {
      onMessage({ references: false, files: true });
      onMessage({ from: 'another version' });
      return end;
    });
    expect(await ended).toMatchObject({ kind: 'unreachable' });
    expect(changes).toEqual([
      { references: false, files: true },
      { references: true, files: true },
    ]);
  });

  it('ends without a failure only when asked to', async () => {
    const controller = new AbortController();
    const { ended } = watch(async () => {
      controller.abort();
      throw new DOMException('aborted', 'AbortError');
    }, controller.signal);
    expect(await ended).toBeNull();
    const refused = watch(async () => ({ succeeded: false, content: error }));
    expect(await refused.ended).toEqual({ kind: 'engine', error });
  });
});
