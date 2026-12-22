import { readFileSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { parse } from 'smol-toml'
import {
  isRuleFileName,
  noticeFile,
  readCataloguedAgents,
  readRuleFiles,
  rulesFolder,
} from './agent-rules.mjs'

const DATA_ADDRESS = 'https://api.github.com/repos/herdrdev/herdr'
const TEXT_ADDRESS = 'https://raw.githubusercontent.com/herdrdev/herdr'
const SOURCE_FOLDER = 'distribution/agent-detection'
const SOURCE_INDEX_NAME = 'index.toml'
const SUPPORTED_ENGINE_VERSION = 3
const COMMIT = /^[0-9a-f]{40}$/
const COMMIT_IN_NOTICE = /(Commit:\s+)[0-9a-f]{40}/
const PLAIN_VERSION = /^[0-9.]+$/
const REQUEST_TIME_LIMIT_MILLISECONDS = 30_000
const FAILURE_EXIT_CODE = 1

const HEADINGS = {
  added: 'New',
  changed: 'Changed',
  changedWithoutNewVersion: 'Changed without a new version, so installed copies keep the old rules',
  needsNewerEngine: 'Not copied, because omegaTerm cannot read them yet',
  unknownAgent: 'Not copied, because the agent is not in catalogue.toml',
  removed: 'No longer in herdr, but still here',
}
const COPIED_KINDS = ['added', 'changed', 'changedWithoutNewVersion']

function dataHeaders() {
  const headers = { Accept: 'application/vnd.github+json' }
  const token = process.env.GITHUB_TOKEN
  if (token) {
    headers.Authorization = `Bearer ${token}`
  }
  return headers
}

async function ask(address, headers = {}) {
  const response = await fetch(address, {
    headers: headers,
    signal: AbortSignal.timeout(REQUEST_TIME_LIMIT_MILLISECONDS),
  })
  if (!response.ok) {
    throw new Error(`${address} answered ${response.status} ${response.statusText}`)
  }
  return response
}

async function askForData(address) {
  const response = await ask(`${DATA_ADDRESS}/${address}`, dataHeaders())
  return response.json()
}

async function askForText(address) {
  const response = await ask(`${TEXT_ADDRESS}/${address}`)
  return response.text()
}

async function newestCommit() {
  const [commit] = await askForData(`commits?path=${SOURCE_FOLDER}&per_page=1`)
  if (!COMMIT.test(commit?.sha)) {
    throw new Error(`herdr has no commit that touches ${SOURCE_FOLDER}`)
  }
  return commit.sha
}

async function downloadRuleFiles(commit) {
  const entries = await askForData(`contents/${SOURCE_FOLDER}?ref=${commit}`)
  const names = entries
    .map((entry) => entry.name)
    .filter((name) => isRuleFileName(name) && name !== SOURCE_INDEX_NAME)
  if (names.length === 0) {
    throw new Error(`herdr has no rule files in ${SOURCE_FOLDER}`)
  }
  const download = (name) => askForText(`${commit}/${SOURCE_FOLDER}/${name}`)
  const texts = await Promise.all(names.map(download))
  return names.map((name, position) => describeRuleFile(name, texts[position]))
}

function describeRuleFile(name, text) {
  const { id, aliases = [], version = '', min_engine_version: neededEngine = 1 } = parse(text)
  return {
    name: name,
    text: text,
    agentIds: [id, ...aliases],
    version: PLAIN_VERSION.test(version) ? version : 'without a version',
    neededEngine: neededEngine,
  }
}

function kindOf(file, { currentFiles, agents }) {
  const currentText = currentFiles.get(file.name)
  if (currentText === file.text) {
    return 'unchanged'
  }
  if (!file.agentIds.some((id) => agents.has(id))) {
    return 'unknownAgent'
  }
  if (file.neededEngine > SUPPORTED_ENGINE_VERSION) {
    return 'needsNewerEngine'
  }
  if (currentText === undefined) {
    return 'added'
  }
  const hasSameVersion = describeRuleFile(file.name, currentText).version === file.version
  return hasSameVersion ? 'changedWithoutNewVersion' : 'changed'
}

function removedFiles(files, currentFiles) {
  const names = new Set(files.map((file) => file.name))
  return [...currentFiles]
    .filter(([name]) => !names.has(name))
    .map(([name, text]) => ({ ...describeRuleFile(name, text), kind: 'removed' }))
}

function compareWithCurrent(files) {
  const currentFiles = readRuleFiles()
  const known = { currentFiles: currentFiles, agents: readCataloguedAgents() }
  const compared = files.map((file) => ({ ...file, kind: kindOf(file, known) }))
  return [...compared, ...removedFiles(files, currentFiles)]
}

function copyIntoRepository(files, commit) {
  files.forEach((file) => writeFileSync(path.join(rulesFolder, file.name), file.text))
  const notice = readFileSync(noticeFile, 'utf8')
  writeFileSync(noticeFile, notice.replace(COMMIT_IN_NOTICE, `$1${commit}`))
}

function sectionAbout(kind, files) {
  const lines = files
    .filter((file) => file.kind === kind)
    .map((file) => `- \`${file.name}\` (${file.version})`)
  return lines.length > 0 ? [`**${HEADINGS[kind]}**`, '', ...lines, ''] : []
}

function summaryOf(files, commit) {
  const sections = Object.keys(HEADINGS).flatMap((kind) => sectionAbout(kind, files))
  const introduction = `Compared with herdr's rule files at commit \`${commit}\`.`
  return [introduction, '', ...sections].join('\n').trim()
}

async function main() {
  const commit = await newestCommit()
  const files = compareWithCurrent(await downloadRuleFiles(commit))
  const filesToCopy = files.filter((file) => COPIED_KINDS.includes(file.kind))
  if (filesToCopy.length > 0) {
    copyIntoRepository(filesToCopy, commit)
  }
  console.log(summaryOf(files, commit))
}

main().catch((problem) => {
  const reasons = [problem.message, problem.cause?.message].filter(Boolean)
  console.error(reasons.join(': '))
  process.exitCode = FAILURE_EXIT_CODE
})
