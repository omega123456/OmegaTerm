import { existsSync, readdirSync, rmSync, statSync } from 'node:fs'
import path from 'node:path'

const ENGINE_BUILDS = path.join('target', 'llvm-cov-target', 'debug', 'build', 'omegaterm-engine')
const TEST_PROGRAM_PATTERN = /^integration-[0-9a-f]+(\.exe)?$/

function namesIn(folder) {
  return existsSync(folder) ? readdirSync(folder) : []
}

function testProgramsIn(buildFolder) {
  const outputFolder = path.join(buildFolder, 'out')
  return namesIn(outputFolder)
    .filter((name) => TEST_PROGRAM_PATTERN.test(name))
    .map((name) => ({ buildFolder, builtAt: statSync(path.join(outputFolder, name)).mtimeMs }))
}

export function removeOlderTestPrograms(repositoryRoot) {
  const builds = path.join(repositoryRoot, ENGINE_BUILDS)
  const newestFirst = namesIn(builds)
    .flatMap((name) => testProgramsIn(path.join(builds, name)))
    .toSorted((program, otherProgram) => otherProgram.builtAt - program.builtAt)
  for (const { buildFolder } of newestFirst.slice(1)) {
    rmSync(buildFolder, { recursive: true })
  }
}
