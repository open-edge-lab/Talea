import { createDuration } from '../durations';
import type { RequestMessages } from './messages';

export const requestsEn: RequestMessages = {
  names: {
    github: { one: 'pull request', many: 'Pull requests', checks: 'Checks' },
    gitlab: { one: 'merge request', many: 'Merge requests', checks: 'Pipeline' },
  },
  list: {
    toSeeThem: 'to see them here.',
    connect: (service) => `Connect ${service}`,
    none: 'None is open.',
    more: (shown, total, service) =>
      `These are the ${shown} most recent of ${total}: the others are on ${service}.`,
    project: 'Project',
    draft: 'draft',
    isWaitingForMe: 'Waiting for your review',
    titleAndAuthor: (title, author) => `${title}, by ${author}`,
    checks: (state) => `Checks: ${state}`,
    retry: 'Try again',
    create: (one) => `Create a ${one}`,
  },
  someone: 'an account that is gone',
  checkStates: {
    none: 'none',
    running: 'running',
    passed: 'passed',
    failed: 'failed',
    skipped: 'skipped',
  },
  opinions: {
    awaited: 'has not answered yet',
    approved: 'approves',
    changes_requested: 'asks for changes',
    commented: 'commented',
  },
  ownOpinions: {
    awaited: 'have not answered yet',
    approved: 'approved',
    changes_requested: 'asked for changes',
    commented: 'commented',
  },
  obstacles: {
    draft: () => 'It is a draft: whoever opened it must first say that it is ready.',
    conflicts: () => 'It conflicts with the branch it goes into.',
    checks_failed: () => 'A check failed.',
    checks_running: () => 'The checks have not finished yet.',
    review_missing: () => 'The approval of a reviewer is missing.',
    changes_requested: () => 'A reviewer asked for changes.',
    discussions_open: () => 'Some discussions are still open.',
    outdated: () =>
      'It must first receive what has arrived in the meantime in the branch it goes into.',
    undecided: (service) => `${service} cannot tell yet whether it can be merged.`,
    other_rule: () => 'A rule of the project does not allow it to be merged yet.',
  },
  states: {
    merged: 'It has already been merged.',
    closed: 'It was closed without merging it.',
  },
  duration: createDuration('en'),
  detail: {
    open: (service) => `Open on ${service}`,
    close: 'Close',
    draft: 'draft',
    into: 'into',
    from: 'from',
    tryIt: 'Try it: switch to its branch',
    isHere: 'You are working on it',
    hasMoved:
      'It has changed in the meantime: there are other commits, or it goes into another branch. Here you still see the one of before.',
    showNewer: 'Show it as it is now',
    ready: 'It is ready',
    merge: 'Merge…',
    approve: 'Approve',
    askForChanges: 'Ask for changes…',
    comment: 'Comment…',
    you: 'You',
    reviews: 'Reviews',
    noReviews: 'None so far.',
    allChecks: (count) => `Show all ${count}`,
    comments: (count, service) => {
      if (count === 0) {
        return 'No comments.';
      }
      return count === 1
        ? `One comment: read it on ${service}.`
        : `${count} comments: read them on ${service}.`;
    },
    readingFiles: 'Reading what changes…',
  },
  questions: {
    no: 'Not now',
    create: {
      title: (one) => `New ${one}`,
      from: (branch, commits, project) => {
        const count = commits === 1 ? 'one commit' : `${commits} commits`;
        return commits === null
          ? `From ${branch}, in ${project}.`
          : `From ${branch}, ${count}, in ${project}.`;
      },
      sendsFirst: 'If something is missing in the remote, it is sent first.',
      into: 'Into',
      name: 'Title',
      body: 'Description',
      reviewers: 'Ask for a review from',
      draft: 'It is a draft: not ready to be reviewed yet',
      yes: 'Create',
    },
    review: {
      whatToChange: 'What should change?',
      comment: 'What would you like to write?',
      text: 'Comment',
      hint: (one, service) =>
        `Anyone who can see the ${one} reads it. Comments on single lines are still written on ${service}.`,
      askForChanges: 'Ask for changes',
      send: 'Comment',
    },
    merge: {
      title: (branch, into) => `Merge ${branch} into ${into}?`,
      how: 'How',
      ways: {
        usual: 'As the project wants',
        merge: 'With a merge commit: every commit stays',
        squash: 'As a single commit, with the title of the request',
        rebase: 'The commits one after the other, without a merge',
      },
      deleteBranch: (branch, remote) => `Then delete ${branch} from ${remote}`,
      isDeletedBy: (service, branch) =>
        `After merging, ${service} deletes ${branch}: the project wants it.`,
      branchStays: 'The remote branch stays: you are working on it.',
      hint: (service) =>
        `The merge happens on ${service} and is for everyone: it cannot be undone from here. Your files and your local branches do not change.`,
      yes: 'Merge',
    },
  },
  notices: {
    created: (name, service) => `${name} created on ${service}`,
    reviewersNotAsked: 'The review could not be asked, though: do it on the site.',
    approved: (name) => `${name} approved`,
    changesAsked: (name) => `${name}: you asked for changes`,
    commented: (name) => `${name}: comment sent`,
    ready: (name) => `${name}: it can be reviewed now`,
    merged: (name, into) =>
      `${name} merged into ${into}. To have it here, switch to ${into} and pull`,
    branchKept: 'The remote branch was kept: it has changed in the meantime.',
    needsBranch: 'You are on a commit without a branch: create one to propose it',
    isUsualBranch: (branch, one) =>
      `You are on ${branch}: switch to the branch you want to propose in a ${one}`,
  },
};
