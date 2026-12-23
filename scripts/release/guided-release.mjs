import { checkNotes, checkRepository, checkVersion } from './checks.mjs'
import { settleFindings } from './findings.mjs'
import { checkGitHub } from './github.mjs'
import { Cancelled } from './interruption.mjs'
import { draftNotes, tidyNotes } from './notes.mjs'
import {
  prepareRelease,
  putFilesBack,
  readPreparedRelease,
  readReleaseNotes,
  requireNothingPrepared,
} from './prepared-release.mjs'
import { publishRelease, showPlannedRelease } from './publishing.mjs'
import { ask, askForYes, askLines, askNumber, editText } from './questions.mjs'
import { readRepository } from './repository.mjs'
import { tagOf, versionChoices, versionProblem, wantedVersion } from './versions.mjs'

const NOTES_FILE_NAME = 'release-notes.md'

const NOTES_CHOICES = [
  { label: 'use these notes', change: null },
  { label: 'edit them in your editor', change: (notes) => editText(notes, NOTES_FILE_NAME) },
  { label: 'replace them', change: () => askLines('Type or paste the new notes.') },
]

function approveByQuestion({ message }) {
  return askForYes(`${message}. Do you want to go on anyway?`)
}

async function askVersionChoice(repository) {
  const choices = versionChoices(repository)
  const labels = choices.map(({ name, version }) => `${name}: ${version}`)
  const position = await askNumber('Which version? ', [...labels, 'another version'])
  return choices[position]?.version ?? ask('Version, such as 0.4.0: ')
}

function problemWith(choice, repository) {
  try {
    const version = wantedVersion(choice, repository.currentVersion)
    return versionProblem(version, repository)
  } catch (problem) {
    return problem.message
  }
}

async function askVersion(repository) {
  console.log(`\nThe version is ${repository.currentVersion} now.`)
  const choice = await askVersionChoice(repository)
  const problem = problemWith(choice, repository)
  if (!problem) {
    return wantedVersion(choice, repository.currentVersion)
  }
  console.log(problem)
  return askVersion(repository)
}

async function askNotes(notes) {
  console.log(`\nRelease notes:\n\n${notes}`)
  const labels = NOTES_CHOICES.map(({ label }) => label)
  const { change } = NOTES_CHOICES[await askNumber('What about these notes? ', labels)]
  if (!change) {
    return notes
  }
  return askNotes(tidyNotes(await change(notes)))
}

async function publishAfterYes(release) {
  try {
    await showPlannedRelease(release)
    const isConfirmed = await askForYes(`\nPublish ${tagOf(release.version)}?`)
    if (!isConfirmed) {
      throw new Cancelled()
    }
    await publishRelease(release)
  } catch (problem) {
    if (readPreparedRelease()) {
      putFilesBack(release)
    }
    throw problem
  }
}

export async function guideRelease() {
  requireNothingPrepared()
  console.log('Checking the repository:')
  const repository = await readRepository()
  const findings = [...checkRepository(repository), ...(await checkGitHub(repository))]
  const approvals = await settleFindings(findings, approveByQuestion)

  const version = await askVersion(repository)
  const currentNotes = readReleaseNotes()
  const notes = await askNotes(await draftNotes({ version, repository, currentNotes }))
  const releaseFindings = [
    checkVersion(version, repository),
    checkNotes({ notes, version, repository }),
  ]
  approvals.push(...(await settleFindings(releaseFindings, approveByQuestion)))

  const release = await prepareRelease({ version, notes, repository, approvals })
  await publishAfterYes(release)
}
