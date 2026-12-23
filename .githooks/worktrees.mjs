import { execFileSync, spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, readFileSync, statSync, symlinkSync, writeFileSync } from 'node:fs'
import path from 'node:path'

const SHARED_FOLDERS = ['.agent', '.claude', '.pi', 'runtime', 'node_modules']
const CLAUDE_WORKTREES = '.claude/worktrees'
const CLAUDE_SETTINGS = '.claude/settings.json'
const HOOKS_DIRECTORY = import.meta.dirname
const WORKTREE_RECORD_PREFIX = 'worktree '
const WORKTREE_BRANCH_PREFIX = 'worktree-'
const WORKTREE_NAME_PATTERN = /^[A-Za-z0-9][A-Za-z0-9._-]*$/
const NULL_HEAD_PATTERN = /^0+$/
const JSON_INDENT = 2

function gitOutput(directory, argumentsList) {
  return execFileSync('git', argumentsList, { cwd: directory, encoding: 'utf8' })
}

function worktreePaths(directory) {
  return gitOutput(directory, ['worktree', 'list', '--porcelain', '-z'])
    .split('\0')
    .filter((record) => record.startsWith(WORKTREE_RECORD_PREFIX))
    .map((record) => record.slice(WORKTREE_RECORD_PREFIX.length))
    .map((directory) => path.resolve(directory))
}

function linkFolder(mainCheckout, worktree, folder) {
  const source = path.join(mainCheckout, folder)
  if (!statSync(source, { throwIfNoEntry: false })?.isDirectory()) return
  const destination = path.join(worktree, folder)

  try {
    symlinkSync(source, destination, 'dir')
  } catch (error) {
    if (error.code === 'EEXIST') return
    const needsWindowsPermission = process.platform === 'win32' && error.code === 'EPERM'
    if (!needsWindowsPermission) throw error
    console.error(`Cannot link ${destination}. Enable Developer Mode on Windows to create symbolic links.`)
  }
}

function linkSharedFolders(mainCheckout, worktree) {
  if (mainCheckout === worktree) return

  for (const folder of SHARED_FOLDERS) {
    linkFolder(mainCheckout, worktree, folder)
  }
}

function afterCheckout(previousHead) {
  if (!NULL_HEAD_PATTERN.test(previousHead)) return
  const worktree = process.cwd()
  const [mainCheckout] = worktreePaths(worktree)
  linkSharedFolders(mainCheckout, worktree)
}

function branchExists(directory, branch) {
  const result = spawnSync('git', ['show-ref', '--verify', '--quiet', `refs/heads/${branch}`], {
    cwd: directory,
  })
  if (result.error) throw result.error
  return result.status === 0
}

function defaultBase(directory) {
  const result = spawnSync('git', ['symbolic-ref', '--quiet', '--short', 'refs/remotes/origin/HEAD'], {
    cwd: directory,
    encoding: 'utf8',
  })
  if (result.error) throw result.error
  if (result.status === 0) return result.stdout.trim()
  return 'HEAD'
}

function addWorktree(mainCheckout, worktree, branch) {
  const argumentsList = branchExists(mainCheckout, branch)
    ? ['worktree', 'add', worktree, branch]
    : ['worktree', 'add', '--no-track', '-b', branch, worktree, defaultBase(mainCheckout)]
  execFileSync('git', argumentsList, { cwd: mainCheckout, stdio: ['ignore', 2, 2] })
}

function isWorktreeName(name) {
  return typeof name === 'string' && WORKTREE_NAME_PATTERN.test(name) && !name.includes('..')
}

function createClaudeWorktree() {
  const { name, cwd } = JSON.parse(readFileSync(0, 'utf8'))
  if (!isWorktreeName(name)) throw new Error('Invalid Claude Code worktree name.')

  const worktrees = worktreePaths(cwd)
  const [mainCheckout] = worktrees
  const worktree = path.join(mainCheckout, CLAUDE_WORKTREES, name)
  if (!worktrees.includes(worktree)) {
    addWorktree(mainCheckout, worktree, WORKTREE_BRANCH_PREFIX + name)
  }
  linkSharedFolders(mainCheckout, worktree)
  console.log(worktree)
}

function installClaudeHook(mainCheckout) {
  const settingsPath = path.join(mainCheckout, CLAUDE_SETTINGS)
  const settings = existsSync(settingsPath) ? JSON.parse(readFileSync(settingsPath, 'utf8')) : {}
  const command = {
    type: 'command',
    command: 'node',
    args: [path.join(HOOKS_DIRECTORY, 'worktrees.mjs'), 'worktree-create'],
  }

  settings.hooks ??= {}
  const existing = settings.hooks.WorktreeCreate
  if (existing?.length) {
    const existingCommand = existing[0]?.hooks?.[0]
    const alreadyInstalled = JSON.stringify(existingCommand) === JSON.stringify(command)
    if (alreadyInstalled) return
    throw new Error(`A WorktreeCreate hook already exists in ${settingsPath}.`)
  }

  settings.hooks.WorktreeCreate = [{ hooks: [command] }]
  mkdirSync(path.dirname(settingsPath), { recursive: true })
  writeFileSync(settingsPath, JSON.stringify(settings, null, JSON_INDENT) + '\n')
}

function setup() {
  const [mainCheckout] = worktreePaths(import.meta.dirname)
  installClaudeHook(mainCheckout)
  gitOutput(mainCheckout, ['config', '--local', 'core.hooksPath', HOOKS_DIRECTORY])
  console.log('Installed Git and Claude Code worktree hooks.')
}

const actions = {
  'post-checkout': afterCheckout,
  'worktree-create': createClaudeWorktree,
  setup: setup,
}
const [action, ...argumentsList] = process.argv.slice(2)
actions[action](...argumentsList)
