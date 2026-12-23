import { existsSync, readFileSync } from 'node:fs'
import path from 'node:path'
import { setTimeout as wait } from 'node:timers/promises'
import { isDeepStrictEqual, parseArgs } from 'node:util'
import { projectKeyFile } from './agent-rules.mjs'
import {
  FEED_FILE_NAME,
  RELEASES_ADDRESS,
  SIGNATURE_EXTENSION,
  appPackageNames,
  readAppVersion,
  releaseFileNames,
  updateFeed,
} from './app-packages.mjs'
import { isSignedWith, signedNameOf } from './minisign.mjs'

const PUBLISHED_ATTEMPTS = 10
const MILLISECONDS_BETWEEN_ATTEMPTS = 15_000
const FAILURE_EXIT_CODE = 1

function requireFiles(folder, version) {
  const missing = releaseFileNames(version).filter((name) => !existsSync(path.join(folder, name)))
  if (missing.length > 0) {
    throw new Error(`The release has no ${missing.join(', ')}`)
  }
}

function requireSignature(folder, name) {
  const signatureFile = path.join(folder, name + SIGNATURE_EXTENSION)
  const signed = { keyFile: projectKeyFile, file: path.join(folder, name), signatureFile }
  if (!isSignedWith(signed)) {
    throw new Error(`${name} is not signed with the project's key`)
  }
  if (signedNameOf(signatureFile) !== name) {
    throw new Error(`${name} was signed under another name, so omegaTerm would refuse it`)
  }
}

function requireFeed(folder, version) {
  const signatureOf = (name) =>
    readFileSync(path.join(folder, name + SIGNATURE_EXTENSION), 'utf8').trim()
  const feed = JSON.parse(readFileSync(path.join(folder, FEED_FILE_NAME), 'utf8'))
  if (!isDeepStrictEqual(feed, updateFeed(version, signatureOf))) {
    throw new Error(`${FEED_FILE_NAME} does not describe the files of version ${version}`)
  }
}

function checkFolder(folder, version) {
  requireFiles(folder, version)
  const { mac, windows } = appPackageNames(version)
  requireSignature(folder, mac.updatePackage)
  requireSignature(folder, windows.updatePackage)
  requireFeed(folder, version)
}

async function requireAnswer(address, options) {
  const response = await fetch(address, options)
  if (!response.ok) {
    throw new Error(`${address} answered ${response.status}`)
  }
  return response
}

async function checkPublished(version) {
  const latest = `${RELEASES_ADDRESS}/latest/download/${FEED_FILE_NAME}`
  const feed = await (await requireAnswer(latest)).json()
  if (feed.version !== version) {
    throw new Error(`${latest} describes version ${feed.version} instead of ${version}`)
  }
  for (const name of releaseFileNames(version)) {
    await requireAnswer(`${RELEASES_ADDRESS}/download/v${version}/${name}`, { method: 'HEAD' })
  }
}

async function checkPublishedPatiently(version, attemptsLeft = PUBLISHED_ATTEMPTS) {
  try {
    await checkPublished(version)
  } catch (problem) {
    if (attemptsLeft === 1) {
      throw problem
    }
    console.log(`${problem.message}. Trying again`)
    await wait(MILLISECONDS_BETWEEN_ATTEMPTS)
    await checkPublishedPatiently(version, attemptsLeft - 1)
  }
}

async function main() {
  const { values } = parseArgs({
    options: { folder: { type: 'string' }, published: { type: 'boolean', default: false } },
  })
  const version = readAppVersion()
  if (values.folder) {
    checkFolder(values.folder, version)
  }
  if (values.published) {
    await checkPublishedPatiently(version)
  }
  console.log(`Version ${version} is complete`)
}

main().catch((problem) => {
  console.error(problem.message)
  process.exitCode = FAILURE_EXIT_CODE
})
