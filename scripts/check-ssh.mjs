import { spawnSync } from 'node:child_process'
import path from 'node:path'

const REPOSITORY_ROOT = path.resolve(import.meta.dirname, '..')
const RUN_CARGO = path.join(import.meta.dirname, 'run-cargo.mjs')
const TRIAL_BY_HAND = [
  'test',
  '--locked',
  '--package=omegaterm-engine',
  '--test=integration',
  '--',
  '--exact',
  '--ignored',
  '--nocapture',
  'engine::live_checks::passage::by_hand::a_person_answers_the_login_questions',
]
const FAILURE_EXIT_CODE = 1

function main() {
  const server = process.argv[2]
  if (!server) {
    console.error('Name the server as you would for ssh, for example: pnpm check:ssh me@web1')
    process.exitCode = FAILURE_EXIT_CODE
    return
  }
  const run = spawnSync(process.execPath, [RUN_CARGO, ...TRIAL_BY_HAND], {
    cwd: REPOSITORY_ROOT,
    env: { ...process.env, OMEGATERM_CHECK_SERVER: server },
    stdio: 'inherit',
  })
  process.exitCode = run.status ?? FAILURE_EXIT_CODE
}

main()
