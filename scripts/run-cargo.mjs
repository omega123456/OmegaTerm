import { spawnSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { parse } from 'smol-toml'
import { removeOlderTestPrograms } from './coverage-programs.mjs'

const repositoryRoot = path.resolve(import.meta.dirname, '..')
const FAILURE_EXIT_CODE = 1
const COVERAGE_COMMAND = 'llvm-cov'
const OLDEST_COVERAGE_TOOL = process.platform === 'win32' ? '0.9.1' : '0.8.6'

function pinnedToolchain() {
  const toolchainFile = path.join(repositoryRoot, 'rust-toolchain.toml')
  return parse(readFileSync(toolchainFile, 'utf8')).toolchain.channel
}

function cargoOf(toolchain) {
  const search = spawnSync('rustup', ['which', '--toolchain', toolchain, 'cargo'], {
    encoding: 'utf8',
  })
  if (search.error) {
    throw new Error('rustup is missing. Install it from https://rustup.rs')
  }
  if (search.status !== 0) {
    throw new Error(`Run "rustup toolchain install" first. ${search.stderr}`)
  }
  return search.stdout.trim()
}

function useToolsBeside(cargo) {
  process.env.PATH = [path.dirname(cargo), process.env.PATH].join(path.delimiter)
}

function isOlder(version, otherVersion) {
  return version.localeCompare(otherVersion, 'en', { numeric: true }) < 0
}

function refuseOldCoverageTool(cargo) {
  const answer = spawnSync(cargo, [COVERAGE_COMMAND, '--version'], { encoding: 'utf8' })
  const version = /\d+\.\d+\.\d+/.exec(answer.stdout)?.[0]
  if (version && isOlder(version, OLDEST_COVERAGE_TOOL)) {
    throw new Error(
      `cargo-llvm-cov ${version} cannot read the build folders of the pinned Rust version. ` +
        `It must be ${OLDEST_COVERAGE_TOOL} or newer. Run "node scripts/run-cargo.mjs install --locked cargo-llvm-cov"`,
    )
  }
}

function main() {
  const toolchain = pinnedToolchain()
  const cargo = cargoOf(toolchain)
  useToolsBeside(cargo)
  process.env.RUSTUP_TOOLCHAIN = toolchain
  const cargoArguments = process.argv.slice(2)
  if (cargoArguments[0] === COVERAGE_COMMAND) {
    refuseOldCoverageTool(cargo)
    removeOlderTestPrograms(repositoryRoot)
  }
  const run = spawnSync(cargo, cargoArguments, { stdio: 'inherit' })
  process.exitCode = run.status ?? FAILURE_EXIT_CODE
}

main()
