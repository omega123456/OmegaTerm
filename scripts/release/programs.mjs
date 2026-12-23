import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { text } from 'node:stream/consumers'
import { repositoryRoot } from '../runtime-manifest.mjs'
import { requireNoInterruption } from './interruption.mjs'

const FORWARDED_SIGNALS = ['SIGTERM', 'SIGHUP']

export async function answerOf(program, programArguments, options = {}) {
  const child = spawn(program, programArguments, {
    cwd: repositoryRoot,
    stdio: ['ignore', 'pipe', 'pipe'],
    ...options,
  })
  const [output, problem, [exitCode]] = await Promise.all([
    text(child.stdout),
    text(child.stderr),
    once(child, 'close'),
  ])
  requireNoInterruption()
  return { succeeded: exitCode === 0, output: output.trimEnd(), problem: problem.trim() }
}

export async function requireAnswer(program, programArguments) {
  const { succeeded, output, problem } = await answerOf(program, programArguments)
  if (!succeeded) {
    throw new Error(`${program} ${programArguments.join(' ')} failed. ${problem}`)
  }
  return output
}

function forwardSignals(child) {
  const forward = (signal) => child.kill(signal)
  for (const signal of FORWARDED_SIGNALS) {
    process.on(signal, forward)
  }
  return () => {
    for (const signal of FORWARDED_SIGNALS) {
      process.off(signal, forward)
    }
  }
}

async function runVisibly(command, options) {
  const child = spawn(...command, { cwd: repositoryRoot, stdio: 'inherit', ...options })
  const stopForwarding = forwardSignals(child)
  const [exitCode] = await once(child, 'close').finally(stopForwarding)
  return exitCode === 0
}

export function programWorks(program, programArguments) {
  return runVisibly([program, programArguments], {})
}

export function shellCommandWorks(commandLine) {
  return runVisibly([commandLine], { shell: true })
}
