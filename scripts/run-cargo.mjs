import { spawnSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { parse } from 'smol-toml'

const repositoryRoot = path.resolve(import.meta.dirname, '..')
const FAILURE_EXIT_CODE = 1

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

function main() {
  const toolchain = pinnedToolchain()
  const cargo = cargoOf(toolchain)
  useToolsBeside(cargo)
  process.env.RUSTUP_TOOLCHAIN = toolchain
  const run = spawnSync(cargo, process.argv.slice(2), { stdio: 'inherit' })
  process.exitCode = run.status ?? FAILURE_EXIT_CODE
}

main()
