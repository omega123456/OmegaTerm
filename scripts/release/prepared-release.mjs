import { existsSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { readAppVersion } from '../app-packages.mjs'
import { repositoryRoot } from '../runtime-manifest.mjs'
import { requireNoInterruption } from './interruption.mjs'
import { shellCommandWorks } from './programs.mjs'
import { git } from './repository.mjs'

const MANIFEST = 'Cargo.toml'
const LOCK_FILE = 'Cargo.lock'
const NOTES_FILE = 'packaging/release-notes.md'
const LOCKED_PACKAGE_HEADING = '[[package]]'
const DOWNLOADED_PACKAGE_MARK = '\nsource = '
const CHECK_COMMANDS = ['pnpm check', 'pnpm check:shells']
const RECORD_FILE = path.resolve(
  repositoryRoot,
  await git('rev-parse', '--git-path', 'omegaterm-release.json'),
)

export const RELEASE_FILES = [MANIFEST, LOCK_FILE, NOTES_FILE]

function readRepositoryFile(name) {
  return readFileSync(path.join(repositoryRoot, name), 'utf8')
}

function writeRepositoryFile(name, content) {
  writeFileSync(path.join(repositoryRoot, name), content)
}

export function readReleaseNotes() {
  return readRepositoryFile(NOTES_FILE)
}

export function readPreparedRelease() {
  return existsSync(RECORD_FILE) ? JSON.parse(readFileSync(RECORD_FILE, 'utf8')) : null
}

export function requireNothingPrepared() {
  const release = readPreparedRelease()
  if (release) {
    throw new Error(
      `Version ${release.version} is prepared already. ` +
        'Run "pnpm release cancel" to put its files back, or "pnpm release publish"',
    )
  }
}

function savePreparedRelease(release) {
  writeFileSync(RECORD_FILE, JSON.stringify(release))
}

export function forgetPreparedRelease() {
  rmSync(RECORD_FILE, { force: true })
}

function withVersion(text, currentVersion, version) {
  return text.replace(`\nversion = "${currentVersion}"\n`, `\nversion = "${version}"\n`)
}

function lockFileWithVersion(lockFile, currentVersion, version) {
  return lockFile
    .split(LOCKED_PACKAGE_HEADING)
    .map((lockedPackage) => {
      const isDownloaded = lockedPackage.includes(DOWNLOADED_PACKAGE_MARK)
      return isDownloaded ? lockedPackage : withVersion(lockedPackage, currentVersion, version)
    })
    .join(LOCKED_PACKAGE_HEADING)
}

function changedFiles({ version, notes, repository }) {
  const { currentVersion } = repository
  const manifest = readRepositoryFile(MANIFEST)
  const lockFile = readRepositoryFile(LOCK_FILE)
  return [
    {
      name: MANIFEST,
      before: manifest,
      after: withVersion(manifest, currentVersion, version),
    },
    {
      name: LOCK_FILE,
      before: lockFile,
      after: lockFileWithVersion(lockFile, currentVersion, version),
    },
    { name: NOTES_FILE, before: readReleaseNotes(), after: notes },
  ]
}

function requireVersionInManifest(version) {
  if (readAppVersion() !== version) {
    throw new Error(`The version in ${MANIFEST} could not be changed to ${version}`)
  }
}

async function runCheck(command) {
  console.log(`\nRunning ${command}`)
  const works = await shellCommandWorks(command)
  requireNoInterruption()
  if (!works) {
    throw new Error(`${command} failed`)
  }
}

async function runChecks() {
  for (const command of CHECK_COMMANDS) {
    await runCheck(command)
  }
}

export function areFilesPrepared({ files }) {
  return files.every(({ name, after }) => readRepositoryFile(name) === after)
}

function editedFilesOf({ files }) {
  return files
    .filter(({ name, before, after }) => ![before, after].includes(readRepositoryFile(name)))
    .map(({ name }) => name)
}

function requireUneditedFiles(release) {
  const editedFiles = editedFilesOf(release)
  if (editedFiles.length > 0) {
    const names = editedFiles.join(' ')
    throw new Error(
      `${names} changed after the preparation. Save what you want to keep, ` +
        `run "git restore -- ${names}", and then "pnpm release cancel"`,
    )
  }
}

export function putFilesBack(release) {
  requireUneditedFiles(release)
  for (const { name, before } of release.files) {
    writeRepositoryFile(name, before)
  }
  forgetPreparedRelease()
  console.log(`\nEvery file is as it was before: ${RELEASE_FILES.join(', ')}`)
}

export async function prepareRelease({ version, notes, repository, approvals }) {
  const release = {
    version,
    approvals,
    branch: repository.branch,
    commit: repository.commit,
    files: changedFiles({ version, notes, repository }),
    isChecked: false,
  }
  savePreparedRelease(release)
  try {
    for (const { name, after } of release.files) {
      writeRepositoryFile(name, after)
    }
    requireVersionInManifest(version)
    await runChecks()
    const checkedRelease = { ...release, isChecked: true }
    savePreparedRelease(checkedRelease)
    return checkedRelease
  } catch (problem) {
    putFilesBack(release)
    throw problem
  }
}
