import { spawnSync } from 'node:child_process'
import { readFileSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { readAppVersion } from './app-packages.mjs'
import { repositoryRoot } from './runtime-manifest.mjs'

const MANIFEST = path.join(repositoryRoot, 'Cargo.toml')
const VERSION_PATTERN = /^(\d+)\.(\d+)\.(\d+)$/
const FAILURE_EXIT_CODE = 1

const NEXT_VERSIONS = {
  major: ([major]) => [major + 1, 0, 0],
  minor: ([major, minor]) => [major, minor + 1, 0],
  patch: ([major, minor, patch]) => [major, minor, patch + 1],
}

function numbersOf(version) {
  const match = VERSION_PATTERN.exec(version)
  if (!match) {
    throw new Error('Name a version such as 0.4.0, or one of major, minor and patch')
  }
  return match.slice(1).map(Number)
}

function wantedVersion(choice, currentVersion) {
  const next = NEXT_VERSIONS[choice]
  const numbers = next ? next(numbersOf(currentVersion)) : numbersOf(choice ?? '')
  return numbers.join('.')
}

function requireNewer(version, currentVersion) {
  const isNewer = version.localeCompare(currentVersion, 'en', { numeric: true }) > 0
  if (!isNewer) {
    throw new Error(`${version} is not newer than ${currentVersion}`)
  }
}

function run(program, programArguments) {
  const { status } = spawnSync(program, programArguments, { cwd: repositoryRoot, stdio: 'inherit' })
  if (status !== 0) {
    throw new Error(`${program} ${programArguments.join(' ')} failed`)
  }
}

function main() {
  const currentVersion = readAppVersion()
  const version = wantedVersion(process.argv[2], currentVersion)
  requireNewer(version, currentVersion)
  const manifest = readFileSync(MANIFEST, 'utf8')
  const updated = manifest.replace(`version = "${currentVersion}"`, `version = "${version}"`)
  writeFileSync(MANIFEST, updated)
  run(process.execPath, ['scripts/run-cargo.mjs', 'update', '--workspace'])
  console.log(`
The version is ${version} now. Next:
1. Write what changed in packaging/release-notes.md
2. pnpm check && pnpm test
3. git commit --all --message "Release ${version}"
4. git push
5. git tag v${version} && git push origin v${version}`)
}

try {
  main()
} catch (problem) {
  console.error(problem.message)
  process.exitCode = FAILURE_EXIT_CODE
}
