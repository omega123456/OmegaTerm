import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import path from 'node:path'
import { createInterface } from 'node:readline/promises'
import { Cancelled, requireNoInterruption } from './interruption.mjs'
import { shellCommandWorks } from './programs.mjs'

const YES = 'yes'
const LAST_LINE = '.'
const DEFAULT_EDITORS = { win32: 'notepad' }
const FALLBACK_EDITOR = 'vi'

async function answerWithin(conversation) {
  requireNoInterruption()
  const terminal = createInterface({ input: process.stdin, output: process.stdout })
  const closing = new AbortController()
  terminal.on('SIGINT', () => terminal.close())
  terminal.on('close', () => closing.abort())
  try {
    return await conversation(terminal, closing.signal)
  } catch (problem) {
    throw closing.signal.aborted ? new Cancelled() : problem
  } finally {
    terminal.close()
  }
}

export async function ask(prompt) {
  const answer = await answerWithin((terminal, signal) => terminal.question(prompt, { signal }))
  return answer.trim()
}

export async function askForYes(prompt) {
  const answer = await ask(`${prompt} Type ${YES} to go on: `)
  return answer.toLowerCase() === YES
}

export async function askNumber(prompt, options) {
  options.forEach((option, position) => console.log(`  ${position + 1} = ${option}`))
  const answer = await ask(prompt)
  const position = options.findIndex((option, candidate) => `${candidate + 1}` === answer)
  if (position >= 0) {
    return position
  }
  console.log(`Enter a number from 1 to ${options.length}`)
  return askNumber(prompt, options)
}

async function readLines(terminal) {
  const lines = []
  for await (const line of terminal) {
    if (line === LAST_LINE) {
      return lines.join('\n')
    }
    lines.push(line)
  }
  throw new Cancelled()
}

export function askLines(introduction) {
  console.log(`${introduction} End with a line that has only a "${LAST_LINE}"`)
  return answerWithin(readLines)
}

function editorCommand() {
  const { VISUAL, EDITOR } = process.env
  return VISUAL || EDITOR || DEFAULT_EDITORS[process.platform] || FALLBACK_EDITOR
}

export async function editText(text, fileName) {
  const folder = mkdtempSync(path.join(tmpdir(), 'omegaterm-release-'))
  const file = path.join(folder, fileName)
  try {
    writeFileSync(file, text)
    const works = await shellCommandWorks(`${editorCommand()} "${file}"`)
    requireNoInterruption()
    if (!works) {
      console.log('The editor reported a problem, so the text stays as it was')
      return text
    }
    return readFileSync(file, 'utf8')
  } finally {
    rmSync(folder, { recursive: true, force: true })
  }
}
