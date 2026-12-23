import { spawnSync } from 'node:child_process'
import path from 'node:path'
import { repositoryRoot } from './runtime-manifest.mjs'

const MEASUREMENTS = [
  ['scripts/check-runtime.mjs'],
  [
    'scripts/run-cargo.mjs',
    'bench',
    '--locked',
    '--package',
    'omegaterm-app',
    '--bench',
    'typing_and_drawing',
  ],
]

function hasSucceeded([script, ...scriptArguments]) {
  const command = [path.join(repositoryRoot, script), ...scriptArguments]
  const { status } = spawnSync(process.execPath, command, { cwd: repositoryRoot, stdio: 'inherit' })
  return status === 0
}

process.exitCode = MEASUREMENTS.every(hasSucceeded) ? 0 : 1
