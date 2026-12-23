import { parseArgs } from 'node:util'
import { guideRelease } from './release/guided-release.mjs'
import { listenForInterruptions } from './release/interruption.mjs'
import { cancel, prepare, publish, showChecks } from './release/release-steps.mjs'

const FAILURE_EXIT_CODE = 1

const USAGE = `pnpm release                 asks every question and publishes after a yes
pnpm release check           shows the checks, the possible versions and the new commits
pnpm release prepare --version <major|minor|patch|current|0.4.0> --notes-file <path>
                             writes the version and the notes, and runs all checks
    --allow-branch <name>    after a person agreed to release from another branch than main
    --allow-unmeasured       after a person agreed to notes with "NOT MEASURED YET"
pnpm release publish --confirm <version>
                             commits, tags and pushes the prepared release
pnpm release cancel          puts the files of a prepared release back`

function guideInTerminal() {
  if (!process.stdin.isTTY) {
    throw new Error(`The questions need a terminal. Without one, use these commands:\n${USAGE}`)
  }
  return guideRelease()
}

const COMMANDS = { guide: guideInTerminal, check: showChecks, prepare, publish, cancel }

function parseCommand() {
  return parseArgs({
    allowPositionals: true,
    options: {
      version: { type: 'string' },
      'notes-file': { type: 'string' },
      'allow-branch': { type: 'string' },
      'allow-unmeasured': { type: 'boolean' },
      confirm: { type: 'string' },
      help: { type: 'boolean' },
    },
  })
}

async function main() {
  const { values, positionals } = parseCommand()
  const [commandName = 'guide'] = positionals
  const command = COMMANDS[commandName]
  if (values.help) {
    console.log(USAGE)
    return
  }
  if (!command) {
    throw new Error(`"${commandName}" is not a command. Use one of these:\n${USAGE}`)
  }
  await command(values)
}

listenForInterruptions()
main().catch((problem) => {
  console.error(`\nSTOPPED ${problem.message}`)
  process.exitCode = FAILURE_EXIT_CODE
})
