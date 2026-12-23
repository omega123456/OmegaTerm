import { readFileSync } from 'node:fs'
import { checkNotes, checkRepository, checkVersion } from './checks.mjs'
import { approveFrom, printFindings, settleFindings } from './findings.mjs'
import { checkGitHub } from './github.mjs'
import { tidyNotes } from './notes.mjs'
import {
  forgetPreparedRelease,
  prepareRelease,
  putFilesBack,
  readPreparedRelease,
  requireNothingPrepared,
} from './prepared-release.mjs'
import { publishRelease, showPlannedRelease } from './publishing.mjs'
import { commitsSince, git, lastTagOf, readRepository } from './repository.mjs'
import { versionChoices, wantedVersion } from './versions.mjs'

function showPreparedRelease() {
  const release = readPreparedRelease()
  if (release) {
    console.log(`Version ${release.version} is prepared. Publish it or run "pnpm release cancel"`)
  }
}

export async function showChecks() {
  showPreparedRelease()
  const repository = await readRepository()
  const lastTag = lastTagOf(repository)
  const commits = await commitsSince(lastTag)
  printFindings([...checkRepository(repository), ...(await checkGitHub(repository))])
  console.log(`\nCurrent version: ${repository.currentVersion}`)
  console.log(`Last version tag: ${lastTag ?? 'none'}`)
  console.log('Possible versions:')
  for (const { name, version } of versionChoices(repository)) {
    console.log(`- ${name}: ${version}`)
  }
  console.log(`\nCommits since then:\n${commits.join('\n')}`)
}

function requireOption(value, usage) {
  if (!value) {
    throw new Error(`Add ${usage}`)
  }
}

function givenApprovals(options) {
  const approvals = []
  if (options['allow-branch']) {
    approvals.push(`--allow-branch ${options['allow-branch']}`)
  }
  if (options['allow-unmeasured']) {
    approvals.push('--allow-unmeasured')
  }
  return approvals
}

export async function prepare(options) {
  requireNothingPrepared()
  requireOption(options.version, '--version major, minor, patch, current or 0.4.0')
  requireOption(options['notes-file'], '--notes-file with the path of the release notes')
  const notes = tidyNotes(readFileSync(options['notes-file'], 'utf8'))
  const repository = await readRepository()
  const version = wantedVersion(options.version, repository.currentVersion)
  const findings = [
    ...checkRepository(repository),
    ...(await checkGitHub(repository)),
    checkVersion(version, repository),
    checkNotes({ notes, version, repository }),
  ]
  const approvals = await settleFindings(findings, approveFrom(givenApprovals(options)))
  const release = await prepareRelease({ version, notes, repository, approvals })
  await showPlannedRelease(release)
  console.log(`
PREPARED ${version}. Nothing is committed, tagged or pushed.
Only after the person's explicit yes: pnpm release publish --confirm ${version}
To put every file back: pnpm release cancel`)
}

function requirePreparedRelease() {
  const release = readPreparedRelease()
  if (!release) {
    throw new Error('No release is prepared')
  }
  return release
}

export async function publish(options) {
  const release = requirePreparedRelease()
  if (options.confirm !== release.version) {
    throw new Error(
      `Version ${release.version} is prepared. ` +
        `After the person's yes, add --confirm ${release.version}`,
    )
  }
  await publishRelease(release)
}

export async function cancel() {
  const release = requirePreparedRelease()
  const commit = await git('rev-parse', 'HEAD')
  if (commit !== release.commit) {
    forgetPreparedRelease()
    console.log('The commit changed after the preparation, so the files stay. See "git status"')
    return
  }
  putFilesBack(release)
}
