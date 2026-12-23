import { spawnSync } from 'node:child_process'
import { cpSync, mkdirSync, rmSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { parseArgs } from 'node:util'
import { readAppVersion, sourceArchiveName } from '../scripts/app-packages.mjs'
import { archiveContents } from '../scripts/downloads.mjs'
import { packagingFolder, readManifest, repositoryRoot } from '../scripts/runtime-manifest.mjs'

const COLLECTING_FOLDER = path.join(repositoryRoot, 'target', 'sources')
const BUILD_FILES = ['manifest.toml', 'wake-on-key-press.patch', 'build-runtime.sh']
const FAILURE_EXIT_CODE = 1

async function collectSources(sources) {
  for (const source of sources) {
    const savedFile = path.join(COLLECTING_FOLDER, path.basename(source.url))
    writeFileSync(savedFile, await archiveContents(source))
  }
}

function writeArchive(folder) {
  const archive = path.resolve(folder, sourceArchiveName(readAppVersion()))
  mkdirSync(path.dirname(archive), { recursive: true })
  const { status, error } = spawnSync('tar', ['-cf', archive, '-C', COLLECTING_FOLDER, '.'], {
    stdio: 'inherit',
  })
  if (status !== 0) {
    throw new Error(`The source archive was not written: ${error?.message ?? status}`)
  }
  return archive
}

async function main() {
  const { values } = parseArgs({ options: { folder: { type: 'string', default: 'target' } } })
  rmSync(COLLECTING_FOLDER, { recursive: true, force: true })
  mkdirSync(COLLECTING_FOLDER, { recursive: true })
  await collectSources(readManifest().sources)
  BUILD_FILES.forEach((name) =>
    cpSync(path.join(packagingFolder, name), path.join(COLLECTING_FOLDER, name)),
  )
  console.log(`Wrote ${writeArchive(values.folder)}`)
}

main().catch((problem) => {
  console.error(problem.message)
  process.exitCode = FAILURE_EXIT_CODE
})
