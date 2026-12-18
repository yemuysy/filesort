'use strict';
const assert = require('node:assert/strict');
const { unassigned, capacityIssue } = require('../scripts/arm-capacity.cjs');
const good = ['windows-2025', 'ubuntu-24.04', 'macos-15-intel'].map((os) => ({
  name: 'package (' + os + ')',
  labels: [os],
  status: 'completed',
  conclusion: 'success',
  head_sha: 'abc',
}));
const missed = {
  name: 'package (macos-15)',
  labels: ['macos-15'],
  status: 'completed',
  conclusion: 'cancelled',
  head_sha: 'abc',
  id: 4,
  runner_id: 0,
  runner_name: '',
  steps: [],
};
const jobs = [missed, ...good];
assert.equal(unassigned(jobs, 'abc'), 4);
for (const bad of [
  { runner_id: 2 },
  { runner_name: 'host' },
  { steps: [{ name: 'checkout' }] },
  { conclusion: 'failure' },
  { status: 'queued' },
  { head_sha: 'other' },
  { labels: ['self-hosted'] },
])
  assert.equal(unassigned([...good, { ...missed, ...bad }], 'abc'), undefined);
assert.equal(unassigned([missed, ...good.slice(1)], 'abc'), undefined);
assert.equal(unassigned([...jobs, missed], 'abc'), undefined);
assert.equal(
  unassigned([missed, ...good.slice(1), { ...good[0], conclusion: 'failure' }], 'abc'),
  undefined,
);
const timeout = {
  annotation_level: 'failure',
  message: 'The job was not acquired by Runner of type hosted even after multiple attempts',
};
const notice = {
  annotation_level: 'notice',
  message:
    'Due to capacity constraints, jobs targeting macOS arm64 runners may experience longer queue times.',
};
assert(capacityIssue([notice, timeout]));
for (const annotations of [
  [],
  [notice],
  [timeout],
  [notice, timeout, timeout],
  [notice, { ...timeout, message: 'Cancelled by user' }],
])
  assert(!capacityIssue(annotations));
console.log('ARM64 恢复条件通过 / ARM64 recovery conditions passed');
