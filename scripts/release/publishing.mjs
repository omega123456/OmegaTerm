import { checkNotes, checkRepository, checkVersion } from './checks.mjs'
import { approveFrom, settleFindings } from './findings.mjs'
import { releaseRunAddress } from './github.mjs'
import { wasInterrupted } from './interruption.mjs'
import {
  RELEASE_FILES,
  areFilesPrepared,
  forgetPreparedRelease,
  putFilesBack,
  readReleaseNotes,
} from './prepared-release.mjs'
import { programWorks } from './programs.mjs'
import { readRepository, releaseCommitMessage } from './repository.mjs'
import { tagOf } from './versions.mjs'

function hasFileChanges({ files }) {
  return files.some(({ before, after }) => before !== after)
}

function commitStep({ version }) {
  const message = releaseCommitMessage(version)
  return {
    title: `commit "${message}" with ${RELEASE_FILES.join(', ')}`,
    gitArguments: ['commit', '--message', message, '--', ...RELEASE_FILES],
  }
}

function sharingSteps({ version, branch }) {
  const tag = tagOf(version)
  return [
    { title: `tag this commit ${tag}`, gitArguments: ['tag', tag] },
    { title: `push the branch ${branch} to origin`, gitArguments: ['push', 'origin', branch] },
    {
      title: `push the tag ${tag}, which starts the public release on GitHub`,
      gitArguments: ['push', 'origin', tag],
    },
  ]
}

function publishingSteps(release) {
  const steps = sharingSteps(release)
  return hasFileChanges(release) ? [commitStep(release), ...steps] : steps
}

function titlesOf(steps) {
  return steps.map(({ title }) => `- ${title}`).join('\n')
}

export async function showPlannedRelease(release) {
  console.log(`\nChanges for ${tagOf(release.version)}:`)
  await programWorks('git', ['--no-pager', 'diff', '--stat', '--', ...RELEASE_FILES])
  if (!hasFileChanges(release)) {
    console.log('No file changes, so there is no new commit')
  }
  console.log(`\nRelease notes:\n\n${readReleaseNotes()}`)
  console.log(`Publishing does this:\n${titlesOf(publishingSteps(release))}`)
}

function requireSamePreparation(release, repository) {
  const isSamePlace = release.commit === repository.commit && release.branch === repository.branch
  const isUnchanged = release.isChecked && isSamePlace && areFilesPrepared(release)
  if (!isUnchanged) {
    throw new Error(
      'The preparation did not finish, or the branch or the files changed after it. ' +
        'Run "pnpm release cancel" and prepare the release again',
    )
  }
}

async function repeatChecks(release) {
  const { version, approvals } = release
  const repository = await readRepository()
  requireSamePreparation(release, repository)
  const findings = [
    ...checkRepository(repository, RELEASE_FILES),
    checkVersion(version, repository),
    checkNotes({ notes: readReleaseNotes(), version, repository }),
  ]
  console.log('\nChecking again before publishing:')
  await settleFindings(findings, approveFrom(approvals))
  return repository
}

async function takeSteps(steps) {
  for (const [position, { gitArguments }] of steps.entries()) {
    const works = !wasInterrupted() && (await programWorks('git', gitArguments))
    if (!works) {
      return steps.slice(0, position)
    }
  }
  return steps
}

function undoAdvice(release, isBranchPushed) {
  const deleteTag = `git tag --delete ${tagOf(release.version)}`
  if (isBranchPushed) {
    return `${deleteTag}
The pushed branch can stay as it is. "pnpm release" offers this version again as "current".`
  }
  return `${deleteTag}
git reset --keep ${release.commit}`
}

function unfinishedMessage(release, { steps, doneSteps }) {
  const remainingSteps = steps.slice(doneSteps.length)
  const remainingCommands = remainingSteps
    .map(({ gitArguments }) => `git ${gitArguments.join(' ')}`)
    .join('\n')
  const isBranchPushed = remainingSteps.length === 1
  return `
The release is not finished. Already done:
${titlesOf(doneSteps)}
Not done:
${titlesOf(remainingSteps)}

To go on, solve the problem above and run:
${remainingCommands}

To undo it instead, for example because origin has newer commits, run:
${undoAdvice(release, isBranchPushed)}`
}

export async function publishRelease(release) {
  const repository = await repeatChecks(release)
  const steps = publishingSteps(release)
  const doneSteps = await takeSteps(steps)
  if (doneSteps.length === 0) {
    putFilesBack(release)
    throw new Error('git could not start the release. Nothing was committed, tagged or pushed')
  }
  forgetPreparedRelease()
  if (doneSteps.length < steps.length) {
    throw new Error(unfinishedMessage(release, { steps, doneSteps }))
  }
  console.log(`\nPUBLISHED ${tagOf(release.version)}. GitHub builds and publishes it now:`)
  console.log(await releaseRunAddress(release.version, repository))
}
