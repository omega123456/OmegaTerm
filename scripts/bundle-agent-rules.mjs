import { mkdirSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { parseArgs } from 'node:util'
import { BUNDLE_FILE_NAME, readRuleFiles } from './agent-rules.mjs'

const DEFAULT_FOLDER = 'test-results/agent-rules'

function main() {
  const { values } = parseArgs({ options: { folder: { type: 'string', default: DEFAULT_FOLDER } } })
  const files = Object.fromEntries(readRuleFiles())
  const bundleFile = path.join(values.folder, BUNDLE_FILE_NAME)
  mkdirSync(values.folder, { recursive: true })
  writeFileSync(bundleFile, JSON.stringify({ files: files }))
  console.log(`${bundleFile} holds the rules in ${Object.keys(files).length} files`)
}

main()
