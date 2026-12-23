import path from 'node:path'
import { parseArgs } from 'node:util'
import { BUNDLE_FILE_NAME, SIGNATURE_FILE_NAME, projectKeyFile } from './agent-rules.mjs'
import { isSignedWith } from './minisign.mjs'

const FAILURE_EXIT_CODE = 1

function main() {
  const { values } = parseArgs({
    options: {
      folder: { type: 'string' },
      key: { type: 'string', default: projectKeyFile },
    },
  })
  const signedRules = {
    keyFile: values.key,
    file: path.join(values.folder, BUNDLE_FILE_NAME),
    signatureFile: path.join(values.folder, SIGNATURE_FILE_NAME),
  }
  if (isSignedWith(signedRules)) {
    console.log('The agent rules are signed with the expected key')
    return
  }
  console.error('The agent rules are not signed with the expected key, so nobody would accept them')
  process.exitCode = FAILURE_EXIT_CODE
}

main()
