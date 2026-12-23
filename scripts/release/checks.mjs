import { existsSync } from 'node:fs'
import path from 'node:path'
import { repositoryRoot } from '../runtime-manifest.mjs'
import { note, ok, question, stop } from './findings.mjs'
import { hasMeasuredTable, hasOpenMeasurement, isFirstRealRelease } from './notes.mjs'
import { tagOf, versionProblem } from './versions.mjs'

const RELEASE_BRANCH = 'main'
const CERTIFICATE_FINGERPRINT = 'packaging/mac/certificate-sha1.txt'

function checkBranch({ branch }) {
  if (branch === '') {
    return stop('No branch is checked out')
  }
  if (branch !== RELEASE_BRANCH) {
    const message = `The branch is ${branch}, but releases come from ${RELEASE_BRANCH}`
    return question(message, `--allow-branch ${branch}`)
  }
  return ok(`The branch is ${branch}`)
}

function checkChanges({ changedPaths }, expectedPaths) {
  const unexpectedPaths = changedPaths.filter((changed) => !expectedPaths.includes(changed))
  if (unexpectedPaths.length > 0) {
    return stop(`Commit or remove these changes first: ${unexpectedPaths.join(', ')}`)
  }
  return ok('Nothing else is uncommitted')
}

function checkOrigin({ origin }) {
  if (!origin.address) {
    return stop('The git remote "origin" is missing')
  }
  if (origin.problem !== null) {
    return stop(`origin (${origin.address}) did not answer. ${origin.problem}`)
  }
  return ok(`origin is ${origin.address}`)
}

function checkPosition({ origin, branch, comparison }) {
  const isOriginReadable = origin.address && origin.problem === null
  if (!isOriginReadable) {
    return note(`It is unknown if ${branch} is behind origin`)
  }
  if (!comparison) {
    return note(`origin has no branch ${branch} yet. The release creates it`)
  }
  if (comparison.behind > 0) {
    return stop(`${branch} is behind origin. Commits to pull first: ${comparison.behind}`)
  }
  if (comparison.ahead > 0) {
    return note(`The release also pushes commits that origin lacks: ${comparison.ahead}`)
  }
  return ok(`${branch} is the same as on origin`)
}

function checkCertificate() {
  if (!existsSync(path.join(repositoryRoot, CERTIFICATE_FINGERPRINT))) {
    return stop(`${CERTIFICATE_FINGERPRINT} is missing. The release needs it to check the Mac app`)
  }
  return ok(`${CERTIFICATE_FINGERPRINT} exists`)
}

export function checkRepository(repository, expectedPaths = []) {
  return [
    checkBranch(repository),
    checkChanges(repository, expectedPaths),
    checkOrigin(repository),
    checkPosition(repository),
    checkCertificate(),
  ]
}

export function checkVersion(version, repository) {
  const problem = versionProblem(version, repository)
  if (problem) {
    return stop(problem)
  }
  return ok(`${tagOf(version)} is new, here and on origin`)
}

export function checkNotes({ notes, version, repository }) {
  if (notes.trim() === '') {
    return stop('The release notes are empty')
  }
  const lacksMeasuredTable = isFirstRealRelease(version, repository) && !hasMeasuredTable(notes)
  if (lacksMeasuredTable) {
    return stop('The notes of the first real release must keep the section "## Measured"')
  }
  if (hasOpenMeasurement(notes)) {
    return question('The release notes still contain "NOT MEASURED YET"', '--allow-unmeasured')
  }
  return ok('The release notes are complete')
}
