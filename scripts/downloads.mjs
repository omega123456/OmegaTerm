import { createHash } from 'node:crypto'
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { runtimeFolder } from './runtime-manifest.mjs'

const DOWNLOADS_FOLDER = path.join(runtimeFolder, 'downloads')
const DOWNLOAD_ATTEMPTS = 3

export function checksumOf(contents) {
  return createHash('sha256').update(contents).digest('hex')
}

export function requireChecksum(contents, { name, sha256 }) {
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

export async function archiveContents(item) {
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
