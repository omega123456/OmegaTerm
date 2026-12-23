import { readAppVersion } from '../app-packages.mjs'
import { answerOf, requireAnswer } from './programs.mjs'
import { isVersionTag, newestVersionOf, tagOf } from './versions.mjs'

const STATUS_CODE_LENGTH = 3
const TAG_REFERENCE_PREFIX = 'refs/tags/'
const RELEASE_COMMIT_PATTERN = '^Release [0-9]'

export function releaseCommitMessage(version) {
  return `Release ${version}`
}

export function git(...gitArguments) {
  return requireAnswer('git', gitArguments)
}

function linesOf(output) {
  return output.split('\n').filter((line) => line !== '')
}

async function changedPaths() {
  const status = await git('status', '--porcelain', '--untracked-files=all')
  return linesOf(status).map((line) => line.slice(STATUS_CODE_LENGTH))
}

async function readOrigin() {
  const { succeeded, output } = await answerOf('git', ['remote', 'get-url', 'origin'])
  if (!succeeded) {
    return { address: null, problem: null, versionTags: [] }
  }
  const fetched = await answerOf('git', ['fetch', '--quiet', 'origin'])
  const listed = await answerOf('git', ['ls-remote', '--tags', '--refs', 'origin'])
  const failure = [fetched, listed].find((answer) => !answer.succeeded)
  const versionTags = linesOf(listed.output)
    .map((line) => line.split(TAG_REFERENCE_PREFIX).at(-1))
    .filter(isVersionTag)
  return { address: output, problem: failure?.problem ?? null, versionTags }
}

async function countCommits(range) {
  const commits = await git('rev-list', range)
  return linesOf(commits).length
}

async function compareWithOrigin(branch) {
  const originBranch = `refs/remotes/origin/${branch}`
  const { succeeded } = await answerOf('git', ['rev-parse', '--verify', '--quiet', originBranch])
  if (!succeeded) {
    return null
  }
  return {
    ahead: await countCommits(`${originBranch}..HEAD`),
    behind: await countCommits(`HEAD..${originBranch}`),
  }
}

export async function readRepository() {
  const origin = await readOrigin()
  const branch = await git('branch', '--show-current')
  const localVersionTags = linesOf(await git('tag', '--list')).filter(isVersionTag)
  return {
    origin,
    branch,
    commit: await git('rev-parse', 'HEAD'),
    changedPaths: await changedPaths(),
    comparison: await compareWithOrigin(branch),
    currentVersion: readAppVersion(),
    localVersionTags,
    originVersionTags: origin.versionTags,
    versionTags: [...new Set([...localVersionTags, ...origin.versionTags])],
  }
}

export function lastTagOf({ localVersionTags }) {
  const version = newestVersionOf(localVersionTags)
  return version ? tagOf(version) : null
}

export async function commitsSince(tag) {
  const range = tag ? `${tag}..HEAD` : 'HEAD'
  const commits = await git(
    'log',
    range,
    '--no-merges',
    '--format=%h %s',
    '--invert-grep',
    `--grep=${RELEASE_COMMIT_PATTERN}`,
  )
  return linesOf(commits)
}
