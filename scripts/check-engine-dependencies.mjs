import { spawnSync } from 'node:child_process'
import path from 'node:path'

const RUN_CARGO = path.join(import.meta.dirname, 'run-cargo.mjs')
const TREE_ARGUMENTS = [
  'tree',
  '--package=omegaterm-engine',
  '--edges=normal,build,dev',
  '--target=all',
  '--prefix=none',
  '--format={p}',
]
const WINDOW_LIBRARY = /^gpui/
const REPEATED_MARK = ' (*)'
const LARGEST_OUTPUT_BYTES = 64 * 1024 * 1024
const FAILURE_EXIT_CODE = 1

function engineDependencies() {
  const tree = spawnSync(process.execPath, [RUN_CARGO, ...TREE_ARGUMENTS], {
    encoding: 'utf8',
    maxBuffer: LARGEST_OUTPUT_BYTES,
    stdio: ['ignore', 'pipe', 'inherit'],
  })
  if (tree.status !== 0) {
    throw new Error('cargo tree could not list the dependencies of the engine')
  }
  const names = tree.stdout.split('\n').map((line) => line.replace(REPEATED_MARK, ''))
  return new Set(names.filter(Boolean))
}

function main() {
  const dependencies = [...engineDependencies()]
  const windowLibraries = dependencies.filter((dependency) => WINDOW_LIBRARY.test(dependency))
  if (windowLibraries.length === 0) {
    console.log(`The engine has ${dependencies.length} dependencies and none of them is GPUI`)
    return
  }
  console.error(`The engine must not depend on GPUI, but it uses: ${windowLibraries.join(', ')}`)
  process.exitCode = FAILURE_EXIT_CODE
}

main()
