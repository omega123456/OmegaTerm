import { spawnSync } from 'node:child_process'
import path from 'node:path'

const RUN_CARGO = path.join(import.meta.dirname, 'run-cargo.mjs')
const SCREENSHOT_TESTS = ['nextest', 'run', '--package', 'omegaterm-app', '--test', 'screenshots']
const FAILURE_EXIT_CODE = 1

process.env.OMEGATERM_ACCEPT_SCREENSHOTS = '1'
const run = spawnSync(process.execPath, [RUN_CARGO, ...SCREENSHOT_TESTS], { stdio: 'inherit' })
process.exitCode = run.status ?? FAILURE_EXIT_CODE
