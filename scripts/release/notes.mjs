import { commitsSince, lastTagOf } from './repository.mjs'
import { isTestVersion, versionOfTag } from './versions.mjs'

const MEASURED_HEADING = '## Measured'
const NEXT_HEADING_PATTERN = /\n## /
const OPEN_MEASUREMENT = 'NOT MEASURED YET'
const CHANGES_HEADING = '## Changes'
const INSTALL_LINE =
  'Install steps for macOS and Windows are in the [README](https://github.com/omega123456/OmegaTerm#installing-it).'

export function hasOpenMeasurement(notes) {
  return notes.includes(OPEN_MEASUREMENT)
}

export function hasMeasuredTable(notes) {
  return notes.includes(MEASURED_HEADING)
}

export function isFirstRealRelease(version, { versionTags }) {
  const isEveryReleaseATest = versionTags.map(versionOfTag).every(isTestVersion)
  return isEveryReleaseATest && !isTestVersion(version)
}

export function tidyNotes(notes) {
  return `${notes.replaceAll('\r\n', '\n').trim()}\n`
}

function measuredSectionOf(notes) {
  const [, section] = notes.split(MEASURED_HEADING)
  const [content] = section.split(NEXT_HEADING_PATTERN)
  return MEASURED_HEADING + content.trimEnd()
}

function keepsMeasuredSection({ version, repository, currentNotes }) {
  const needsSection = isTestVersion(version) || isFirstRealRelease(version, repository)
  return needsSection && hasMeasuredTable(currentNotes)
}

function subjectOf(commit) {
  return commit.slice(commit.indexOf(' ') + 1)
}

export async function draftNotes(release) {
  const lastTag = lastTagOf(release.repository)
  if (!lastTag) {
    return release.currentNotes
  }
  const commits = await commitsSince(lastTag)
  const changes = commits.map((commit) => `- ${subjectOf(commit)}`).join('\n')
  const sections = [CHANGES_HEADING, changes, INSTALL_LINE]
  if (keepsMeasuredSection(release)) {
    sections.push(measuredSectionOf(release.currentNotes))
  }
  return tidyNotes(sections.join('\n\n'))
}
