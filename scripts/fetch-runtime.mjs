import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import {
  chmodSync,
  copyFileSync,
  existsSync,
  mkdirSync,
  readFileSync,
  renameSync,
  rmSync,
  writeFileSync,
} from 'node:fs'
import path from 'node:path'
import { parseArgs } from 'node:util'
import { unzipSync } from 'fflate'
import { entriesSync } from 'tar'
import {
  currentPlatform,
  packagingFolder,
  readManifest,
  runtimeFolder,
} from './runtime-manifest.mjs'

const PLATFORMS = ['mac', 'windows']
const DOWNLOADS_FOLDER = path.join(runtimeFolder, 'downloads')
const FINISHED_MARKER = '.finished'
const PROGRAM_MODE = 0o755
const DOWNLOAD_ATTEMPTS = 3
const FAILURE_EXIT_CODE = 1
const MSYS_MOUNT_TABLE = 'none / cygdrive binary,posix=0,noacl,user 0 0\n'

const ARCHIVE_READERS = {
  '.zip': readZip,
  '.nupkg': readZip,
  '.zst': readTar,
}

const FINISHING_STEPS = {
  mac: () => {},
  windows: finishWindowsRuntime,
}

function checksumOf(contents) {
  return createHash('sha256').update(contents).digest('hex')
}

function requireChecksum(contents, { name, sha256 }) {
  const checksum = checksumOf(contents)
  if (checksum !== sha256) {
    throw new Error(`${name} has the checksum ${checksum} instead of ${sha256}`)
  }
}

async function downloadOnce(url) {
  const response = await fetch(url)
  if (!response.ok) {
    throw new Error(`${url} answered ${response.status} ${response.statusText}`)
  }
  return Buffer.from(await response.arrayBuffer())
}

async function download(url, attemptsLeft = DOWNLOAD_ATTEMPTS) {
  try {
    return await downloadOnce(url)
  } catch (problem) {
    if (attemptsLeft === 1) {
      throw problem
    }
    return download(url, attemptsLeft - 1)
  }
}

async function archiveContents(item) {
  const savedFile = path.join(DOWNLOADS_FOLDER, path.basename(item.url))
  if (existsSync(savedFile)) {
    const savedContents = readFileSync(savedFile)
    requireChecksum(savedContents, item)
    return savedContents
  }
  console.log(`Downloading ${item.name} ${item.version}`)
  const contents = await download(item.url)
  requireChecksum(contents, item)
  mkdirSync(DOWNLOADS_FOLDER, { recursive: true })
  writeFileSync(savedFile, contents)
  return contents
}

function readZip(contents, isWanted) {
  return Object.entries(unzipSync(contents, { filter: ({ name }) => isWanted(name) }))
}

function readTar(contents, isWanted) {
  const files = []
  const filter = (name, entry) => entry.type === 'File' && isWanted(name)
  for (const entry of entriesSync(contents, { filter: filter, strict: true })) {
    files.push([entry.path, entry.bytes()])
  }
  return files
}

function destinationRules({ files = [], include = [], folder = '' }) {
  const exactRules = files.map(({ from, to }) => ({ pattern: from, destinationOf: () => to }))
  const patternRules = include.map((pattern) => ({
    pattern: pattern,
    destinationOf: (name) => path.posix.join(folder, name),
  }))
  return [...exactRules, ...patternRules]
}

function matches(name, { pattern }) {
  return path.posix.matchesGlob(name, pattern)
}

function requireEveryRuleMatched(rules, names, item) {
  const isUnmatched = (rule) => !names.some((name) => matches(name, rule))
  const missing = rules.filter(isUnmatched).map(({ pattern }) => pattern)
  if (missing.length > 0) {
    throw new Error(`${item.name} does not contain ${missing.join(', ')}`)
  }
}

function saveInside(folder, destination, contents) {
  const file = path.resolve(folder, destination)
  if (!file.startsWith(folder + path.sep)) {
    throw new Error(`${destination} would be written outside ${folder}`)
  }
  mkdirSync(path.dirname(file), { recursive: true })
  writeFileSync(file, contents, { mode: PROGRAM_MODE })
  return file
}

function keepOneArchitecture(program, architecture) {
  execFileSync('lipo', [program, '-thin', architecture, '-output', program])
  chmodSync(program, PROGRAM_MODE)
}

function saveMatching(entries, rule, folder) {
  return entries
    .filter(([name]) => matches(name, rule))
    .map(([name, contents]) => saveInside(folder, rule.destinationOf(name), contents))
}

async function unpack(item, folder) {
  const rules = destinationRules(item)
  const isWanted = (name) => rules.some((rule) => matches(name, rule))
  const readArchive = ARCHIVE_READERS[path.extname(item.url)]
  const entries = readArchive(await archiveContents(item), isWanted)
  const names = entries.map(([name]) => name)
  requireEveryRuleMatched(rules, names, item)
  const savedFiles = rules.flatMap((rule) => saveMatching(entries, rule, folder))
  if (item.architecture) {
    savedFiles.forEach((file) => keepOneArchitecture(file, item.architecture))
  }
}

function finishWindowsRuntime(folder, { patched_library: library }) {
  const libraryFile = path.join(packagingFolder, library.file)
  requireChecksum(readFileSync(libraryFile), { name: library.file, sha256: library.sha256 })
  copyFileSync(libraryFile, path.join(folder, library.to))
  saveInside(folder, 'fish/etc/fstab', MSYS_MOUNT_TABLE)
  mkdirSync(path.join(folder, 'fish', 'tmp'), { recursive: true })
}

async function assemble(platform, description) {
  const unfinishedFolder = path.join(runtimeFolder, `${platform}-unfinished`)
  const finishedFolder = path.join(runtimeFolder, platform)
  rmSync(unfinishedFolder, { recursive: true, force: true })
  mkdirSync(unfinishedFolder, { recursive: true })
  for (const item of description.downloads) {
    await unpack(item, unfinishedFolder)
  }
  FINISHING_STEPS[platform](unfinishedFolder, description)
  writeFileSync(path.join(unfinishedFolder, FINISHED_MARKER), descriptionChecksum(description))
  rmSync(finishedFolder, { recursive: true, force: true })
  renameSync(unfinishedFolder, finishedFolder)
}

function descriptionChecksum(description) {
  return checksumOf(JSON.stringify(description))
}

function isAlreadyAssembled(platform, description) {
  const marker = path.join(runtimeFolder, platform, FINISHED_MARKER)
  return existsSync(marker) && readFileSync(marker, 'utf8') === descriptionChecksum(description)
}

async function main() {
  const { values } = parseArgs({ options: { platform: { type: 'string', default: currentPlatform } } })
  const { platform } = values
  if (!PLATFORMS.includes(platform)) {
    throw new Error(`Choose --platform ${PLATFORMS.join(' or ')}`)
  }
  const description = readManifest()[platform]
  if (isAlreadyAssembled(platform, description)) {
    console.log(`runtime/${platform} is up to date`)
    return
  }
  await assemble(platform, description)
  console.log(`runtime/${platform} is ready`)
}

main().catch((problem) => {
  const reasons = [problem.message, problem.cause?.message].filter(Boolean)
  console.error(reasons.join(': '))
  process.exitCode = FAILURE_EXIT_CODE
})
