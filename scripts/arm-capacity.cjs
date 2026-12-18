'use strict';
// Do not turn compilation, test, upload or user cancellation failures into releases.
// Recover only an unassigned native arm64 runner for this exact workflow attempt.
const { execFileSync } = require('node:child_process');
const platforms = ['windows-2025', 'ubuntu-24.04', 'macos-15-intel', 'macos-15'];
function unassigned(jobs, sha) {
  const packages = jobs.filter((j) => j.name.startsWith('package ('));
  if (packages.length !== platforms.length) return;
  for (const os of platforms) {
    const job = packages.find((j) => j.name === 'package (' + os + ')');
    if (
      !job ||
      job.head_sha !== sha ||
      job.status !== 'completed' ||
      job.labels.length !== 1 ||
      job.labels[0] !== os
    )
      return;
    if (os !== 'macos-15') {
      if (job.conclusion !== 'success') return;
      continue;
    }
    if (
      job.conclusion === 'cancelled' &&
      job.runner_id === 0 &&
      !job.runner_name &&
      job.steps.length === 0 &&
      Number.isSafeInteger(job.id) &&
      job.id > 0
    )
      return job.id;
  }
}
function capacityIssue(annotations) {
  const failures = annotations.filter((a) => a.annotation_level === 'failure');
  return (
    failures.length === 1 &&
    failures[0].message ===
      'The job was not acquired by Runner of type hosted even after multiple attempts' &&
    annotations.some(
      (a) =>
        a.annotation_level === 'notice' &&
        a.message.includes('capacity constraints') &&
        a.message.includes('macOS arm64'),
    )
  );
}
if (require.main === module) {
  const {
    GITHUB_REPOSITORY: repo,
    GITHUB_RUN_ID: run,
    GITHUB_RUN_ATTEMPT: attempt,
    GITHUB_SHA: sha,
  } = process.env;
  const api = (p) =>
    JSON.parse(execFileSync('gh', ['api', 'repos/' + repo + '/' + p], { encoding: 'utf8' }));
  const result = api('actions/runs/' + run + '/attempts/' + attempt + '/jobs?per_page=100');
  const id = unassigned(result.jobs, sha);
  if (
    !id ||
    result.total_count !== result.jobs.length ||
    !capacityIssue(api('check-runs/' + id + '/annotations?per_page=100'))
  ) {
    throw Error('未确认 ARM64 排队超时 / ARM64 capacity failure not confirmed');
  }
  console.log('确认 ARM64 运行器未分配 / Confirmed unassigned ARM64 runner', id);
}
module.exports = { unassigned, capacityIssue };
