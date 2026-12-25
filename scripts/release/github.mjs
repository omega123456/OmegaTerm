import { readFileSync } from 'node:fs'
import path from 'node:path'
import { RELEASES_ADDRESS } from '../app-packages.mjs'
import { repositoryRoot } from '../runtime-manifest.mjs'
import { note, ok, warning } from './findings.mjs'
import { answerOf } from './programs.mjs'
import { tagOf } from './versions.mjs'

const GITHUB_ADDRESS = 'https://github.com/'
const GITHUB_NAME = RELEASES_ADDRESS.slice(GITHUB_ADDRESS.length).replace('/releases', '')
const GIT_SUFFIX_PATTERN = /\.git$/
const RELEASE_WORKFLOW = 'release.yml'
const SECRET_PATTERN = /secrets\.(\w+)/g
const GH_TIMEOUT_MILLISECONDS = 20_000
const OTHER_LOGIN_HINT = 'GH_CONFIG_DIR chooses another login'

export const RELEASE_RUNS_ADDRESS = `${GITHUB_ADDRESS}${GITHUB_NAME}/actions/workflows/${RELEASE_WORKFLOW}`

function isOnGitHub(originAddress) {
  const name = originAddress.replace(GIT_SUFFIX_PATTERN, '').toLowerCase()
  return name.endsWith(GITHUB_NAME.toLowerCase())
}

async function runGh(ghArguments) {
  try {
    return await answerOf('gh', [...ghArguments, '--repo', GITHUB_NAME], {
      env: { ...process.env, GH_PROMPT_DISABLED: '1' },
      timeout: GH_TIMEOUT_MILLISECONDS,
    })
  } catch (problem) {
    if (problem.code !== 'ENOENT') {
      throw problem
    }
    return { succeeded: false, output: '', problem: 'gh is not installed' }
  }
}

function firstLineOf(text) {
  return text.split('\n').at(0)
}

function unknownBecause(subject, problem) {
  return note(`${subject} is unknown. ${firstLineOf(problem)} (${OTHER_LOGIN_HINT})`)
}

function neededSecrets() {
  const workflow = path.join(repositoryRoot, '.github', 'workflows', RELEASE_WORKFLOW)
  const mentions = readFileSync(workflow, 'utf8').matchAll(SECRET_PATTERN)
  return [...new Set([...mentions].map(([, name]) => name))]
}

async function checkSecrets() {
  const { succeeded, output, problem } = await runGh(['secret', 'list', '--json', 'name'])
  if (!succeeded) {
    return unknownBecause(`If GitHub has the secrets ${neededSecrets().join(', ')}`, problem)
  }
  const existingNames = JSON.parse(output).map(({ name }) => name)
  const missingNames = neededSecrets().filter((name) => !existingNames.includes(name))
  if (missingNames.length > 0) {
    return warning(`GitHub lacks the secrets ${missingNames.join(', ')}. The release would fail`)
  }
  return ok(`GitHub has the secrets ${neededSecrets().join(', ')}`)
}

export async function checkGitHub(repository) {
  const { address } = repository.origin
  if (!address || !isOnGitHub(address)) {
    return [note(`origin is not ${GITHUB_NAME}, so GitHub was not asked about secrets`)]
  }
  return [await checkSecrets()]
}
