import { screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';
import { DONE, startEngine, type TestEngine } from '../test-engine';
import { commitId } from '../test-samples';
import { openRepository } from '../test-screen';

let engine: TestEngine;
beforeEach(() => {
  engine = startEngine();
});

const open = () => openRepository(engine);

const sent = (name: string) => engine.calls.findLast((call) => call.name === name)?.input;
const button = (name: string) => screen.findByRole('button', { name });

describe('Changes left behind', () => {
  const stash = commitId('5');

  it('can be taken back', async () => {
    let isWaiting = true;
    engine.answer('waiting.read', () => ({
      returning: null,
      leftBehind: isWaiting === true ? stash : null,
    }));
    engine.answer('stash.pop', () => {
      isWaiting = false;
      return DONE;
    });
    const user = await open();
    await user.click(await button('Riprendile'));
    expect(sent('stash.pop')).toMatchObject({ stash });
    await waitFor(() => expect(screen.queryByRole('button', { name: 'Riprendile' })).toBeNull());
  });

  it('can stay where they are', async () => {
    let isWaiting = true;
    engine.answer('waiting.read', () => ({
      returning: null,
      leftBehind: isWaiting === true ? stash : null,
    }));
    engine.answer('waiting.forget', () => {
      isWaiting = false;
      return null;
    });
    const user = await open();
    await user.click(await button('Lasciale nello stash'));
    expect(sent('waiting.forget')).toMatchObject({ stash });
    await waitFor(() => expect(screen.queryByRole('button', { name: 'Riprendile' })).toBeNull());
    expect(sent('stash.pop')).toBeUndefined();
  });
});
