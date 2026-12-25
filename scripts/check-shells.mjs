import { spawn, spawnSync } from 'node:child_process'
import { mkdirSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { createInterface } from 'node:readline'

const REPOSITORY_ROOT = path.resolve(import.meta.dirname, '..')
const RUN_CARGO = path.join(import.meta.dirname, 'run-cargo.mjs')
const RESULTS_FOLDER = path.join(REPOSITORY_ROOT, 'test-results')
const LOG_FILE = path.join(RESULTS_FOLDER, 'shell-checks.log')
const LIVE_CHECKS = [
  'nextest',
  'run',
  '--locked',
  '--package=omegaterm-engine',
  '--no-fail-fast',
  '--color=never',
  '--success-output=immediate',
  '--ignore-default-filter',
  '--filterset=test(engine::live_checks::) | test(newer_bash)',
]
const RESULT_LINE = /^\s*(PASS|FAIL|TIMEOUT|ABORT)\s.*::integration (?:engine::live_checks::)?(.+)::(\w+)$/
const REMARK_LINE = /^\s*(left out|remark): (.+)$/
const LEFT_OUT = 'left out'
const PASSED = 'passed'
const FAILED = 'FAILED'
const FAILURE_EXIT_CODE = 1
const SERVER_VARIABLE = 'OMEGATERM_CHECK_SERVER'
const LONGEST_START_OF_LINUX = 60_000

class CheckResults {
  checks = new Map()
  current = null

  read(line) {
    const result = RESULT_LINE.exec(line)
    if (result) {
      this.start(result)
      return
    }
    const remark = REMARK_LINE.exec(line)
    if (remark && this.current) {
      this.addRemark(remark)
    }
  }

  start([, outcome, shell, name]) {
    const title = `${shell.replaceAll('_', ' ')}: ${name.replaceAll('_', ' ')}`
    const status = outcome === 'PASS' ? PASSED : FAILED
    const remarks = this.checks.get(title)?.remarks ?? []
    this.current = { title, status, remarks }
    this.checks.set(title, this.current)
  }

  addRemark([, kind, text]) {
    this.current.remarks.push(text)
    if (kind === LEFT_OUT) {
      this.current.status = LEFT_OUT
    }
  }

  sorted() {
    return [...this.checks.values()].sort((one, other) => one.title.localeCompare(other.title))
  }

  count(status) {
    return this.sorted().filter((check) => check.status === status).length
  }

  print() {
    for (const { title, status, remarks } of this.sorted()) {
      const details = remarks.length > 0 ? ` (${remarks.join('; ')})` : ''
      console.log(`${status.padEnd(LEFT_OUT.length)}  ${title}${details}`)
    }
    const counts = [PASSED, FAILED, LEFT_OUT].map((status) => `${this.count(status)} ${status}`)
    console.log(`\n${counts.join(', ')}`)
  }
}

async function linesOfLiveChecks(readLine) {
  const run = spawn(process.execPath, [RUN_CARGO, ...LIVE_CHECKS], {
    cwd: REPOSITORY_ROOT,
    stdio: ['ignore', 'pipe', 'pipe'],
  })
  const finished = new Promise((resolve) => run.on('close', resolve))
  createInterface({ input: run.stdout }).on('line', readLine)
  createInterface({ input: run.stderr }).on('line', readLine)
  return finished
}

function wakeLinuxOnWindows() {
  if (process.platform !== 'win32') {
    return
  }
  spawnSync('wsl.exe', ['--exec', 'true'], { stdio: 'ignore', timeout: LONGEST_START_OF_LINUX })
}

function explainServerChecks() {
  if (process.env[SERVER_VARIABLE]) {
    return
  }
  console.log(`${SERVER_VARIABLE} can name a server that lets you in without a question.`)
  console.log('For any other server, run: pnpm check:ssh <server>')
}

async function main() {
  const lines = []
  const results = new CheckResults()
  console.log('Checking every shell on this computer. This takes a minute or two.')
  explainServerChecks()
  wakeLinuxOnWindows()
  const exitCode = await linesOfLiveChecks((line) => {
    lines.push(line)
    results.read(line)
  })
  mkdirSync(RESULTS_FOLDER, { recursive: true })
  writeFileSync(LOG_FILE, `${lines.join('\n')}\n`)
  results.print()
  console.log(`Details are in ${LOG_FILE}`)
  if (exitCode !== 0 || results.checks.size === 0) {
    process.exitCode = FAILURE_EXIT_CODE
  }
}

await main()
