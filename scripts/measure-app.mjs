import { spawn, spawnSync } from 'node:child_process'
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { setTimeout as wait } from 'node:timers/promises'
import { parseArgs } from 'node:util'
import { parse, stringify } from 'smol-toml'
import { repositoryRoot } from './runtime-manifest.mjs'

const PROGRAMS = {
  darwin: 'target/packages/omegaTerm.app/Contents/MacOS/omegaterm',
  win32: 'target/release/omegaterm.exe',
}
const PERSONAL_FOLDERS = ['.omegaterm', '.omegaterm-dev']
const START_MESSAGE = /The first command line was ready after (\d+) ms/g
const MANY_PANES = 8
const MILLISECONDS_BETWEEN_LOOKS = 20
const LONGEST_START = 20_000
const SETTLING_TIME = 6_000
const IDLE_TIME = 20_000
const MILLISECONDS_IN_SECOND = 1_000
const BYTES_IN_MEGABYTE = 1_000_000
const KILOBYTE = 1_024
const LARGEST_ANSWER_BYTES = 20_000_000

const PROCESS_LISTS = { darwin: macProcesses, win32: windowsProcesses }

function outputOf(program, programArguments) {
  return spawnSync(program, programArguments, {
    encoding: 'utf8',
    maxBuffer: LARGEST_ANSWER_BYTES,
  }).stdout
}

function secondsIn(clockText) {
  return clockText
    .split(':')
    .map(Number)
    .reduce((total, part) => total * 60 + part, 0)
}

function macProcesses() {
  const lines = outputOf('ps', ['-axo', 'pid=,ppid=,rss=,time=']).trim().split('\n')
  return lines.map((line) => {
    const [id, parent, kilobytes, time] = line.trim().split(/\s+/)
    return {
      id: Number(id),
      parent: Number(parent),
      bytes: Number(kilobytes) * KILOBYTE,
      seconds: secondsIn(time),
    }
  })
}

function windowsProcesses() {
  const command =
    'Get-CimInstance Win32_Process | Select-Object ProcessId,ParentProcessId,WorkingSetSize,KernelModeTime,UserModeTime | ConvertTo-Json -Compress'
  const timeUnitsInSecond = 10_000_000
  const answer = JSON.parse(outputOf('powershell', ['-NoProfile', '-Command', command]))
  return answer.map((entry) => ({
    id: entry.ProcessId,
    parent: entry.ParentProcessId,
    bytes: entry.WorkingSetSize,
    seconds: (entry.KernelModeTime + entry.UserModeTime) / timeUnitsInSecond,
  }))
}

function familyOf(appId) {
  const processes = PROCESS_LISTS[process.platform]()
  const family = new Set([appId])
  for (const id of family) {
    processes.filter(({ parent }) => parent === id).forEach(({ id: child }) => family.add(child))
  }
  return processes.filter(({ id }) => family.has(id))
}

function usageOf(appId) {
  const family = familyOf(appId)
  const app = family.find(({ id }) => id === appId)
  const sum = (values) => values.reduce((total, value) => total + value, 0)
  return {
    appMegabytes: app.bytes / BYTES_IN_MEGABYTE,
    allMegabytes: sum(family.map(({ bytes }) => bytes)) / BYTES_IN_MEGABYTE,
    seconds: sum(family.map(({ seconds }) => seconds)),
  }
}

function personalFolder(home) {
  const folders = PERSONAL_FOLDERS.map((name) => path.join(home, name))
  return folders.find((folder) => existsSync(folder)) ?? home
}

function startTimes(home) {
  const logs = path.join(personalFolder(home), 'data', 'logs')
  if (!existsSync(logs)) {
    return []
  }
  const text = readdirSync(logs)
    .map((name) => readFileSync(path.join(logs, name), 'utf8'))
    .join('\n')
  return [...text.matchAll(START_MESSAGE)].map(([, milliseconds]) => Number(milliseconds))
}

async function launch({ program, home }) {
  const startsBefore = startTimes(home).length
  const environment = { ...process.env, HOME: home, USERPROFILE: home }
  const app = spawn(program, { env: environment, stdio: 'ignore' })
  const giveUp = Date.now() + LONGEST_START
  while (startTimes(home).length === startsBefore) {
    if (Date.now() > giveUp) {
      app.kill()
      throw new Error('The app showed no command line')
    }
    await wait(MILLISECONDS_BETWEEN_LOOKS)
  }
  return { app, milliseconds: startTimes(home).at(-1) }
}

async function stop(app) {
  const hasEnded = new Promise((resolve) => app.once('exit', resolve))
  app.kill()
  await hasEnded
  await wait(MILLISECONDS_IN_SECOND)
}

function openManyTabs(home) {
  const file = path.join(personalFolder(home), 'layout.toml')
  const layout = parse(readFileSync(file, 'utf8'))
  const [tab] = layout.tabs
  layout.tabs = Array.from({ length: MANY_PANES }, (_, place) => {
    const pane = { ...tab.splits.pane, id: 2 * place + 1 }
    return { ...tab, id: 2 * place + 2, focused_pane: pane.id, splits: { pane } }
  })
  layout.active_tab = layout.tabs[0].id
  writeFileSync(file, stringify(layout))
}

async function idleUse(appId) {
  await wait(SETTLING_TIME)
  const before = usageOf(appId)
  await wait(IDLE_TIME)
  const after = usageOf(appId)
  return { ...after, seconds: after.seconds - before.seconds }
}

function report(name, { milliseconds, use }) {
  console.log(`${name}:`)
  console.log(`  first command line after ${milliseconds} ms`)
  console.log(
    `  memory ${use.appMegabytes.toFixed(0)} MB, with shells ${use.allMegabytes.toFixed(0)} MB`,
  )
  console.log(
    `  ${use.seconds.toFixed(2)} s of processor time in ${IDLE_TIME / MILLISECONDS_IN_SECOND} idle seconds`,
  )
}

async function measure(name, place) {
  const { app, milliseconds } = await launch(place)
  try {
    report(name, { milliseconds, use: await idleUse(app.pid) })
  } finally {
    await stop(app)
  }
}

async function main() {
  const standardProgram = path.join(repositoryRoot, PROGRAMS[process.platform])
  const { values } = parseArgs({
    options: { program: { type: 'string', default: standardProgram } },
  })
  const home = mkdtempSync(path.join(os.tmpdir(), 'omegaterm-measure-'))
  const place = { program: values.program, home }
  try {
    const first = await launch(place)
    await wait(SETTLING_TIME)
    await stop(first.app)
    console.log(`First launch: command line after ${first.milliseconds} ms`)
    await measure('Second launch, one tab', place)
    openManyTabs(home)
    await measure(`${MANY_PANES} idle panes`, place)
  } finally {
    rmSync(home, { recursive: true, force: true })
  }
}

await main()
