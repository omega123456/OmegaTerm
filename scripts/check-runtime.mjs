import { execFileSync } from 'node:child_process'
import { cpSync, mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import path from 'node:path'
import { checksumOf, requireChecksum } from './downloads.mjs'
import {
  bundledFishVersion,
  currentPlatform,
  fishProgramOf,
  readManifest,
  runtimeFolder,
} from './runtime-manifest.mjs'

const FAILURE_EXIT_CODE = 1

function fishAnswerFrom(folder) {
  const copiedRuntime = path.join(folder, 'runtime')
  cpSync(path.join(runtimeFolder, currentPlatform), copiedRuntime, { recursive: true })
  const fish = path.join(copiedRuntime, fishProgramOf(currentPlatform))
  const environment = {
    HOME: folder,
    PATH: path.dirname(fish),
    SystemRoot: process.env.SystemRoot,
  }
  return execFileSync(fish, ['--version'], {
    cwd: folder,
    encoding: 'utf8',
    env: environment,
  }).trim()
}

function requirePatchedLibrary({ to: file, sha256 }) {
  const contents = readFileSync(path.join(runtimeFolder, currentPlatform, file))
  console.log(`${file} has the checksum ${checksumOf(contents)}`)
  requireChecksum(contents, { name: file, sha256: sha256 })
}

function main() {
  const { patched_library: patchedLibrary } = readManifest()[currentPlatform]
  if (patchedLibrary) {
    requirePatchedLibrary(patchedLibrary)
  }
  const expectedAnswer = `fish, version ${bundledFishVersion(currentPlatform)}`
  const emptyFolder = mkdtempSync(path.join(tmpdir(), 'omegaterm-runtime-'))
  try {
    const answer = fishAnswerFrom(emptyFolder)
    console.log(answer)
    if (answer !== expectedAnswer) {
      throw new Error(`The bundled fish should answer "${expectedAnswer}"`)
    }
  } finally {
    rmSync(emptyFolder, { recursive: true, force: true })
  }
}

try {
  main()
} catch (problem) {
  console.error(problem.message)
  process.exitCode = FAILURE_EXIT_CODE
}
