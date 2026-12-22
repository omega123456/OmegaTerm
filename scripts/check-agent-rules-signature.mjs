import { createHash, createPublicKey, verify } from 'node:crypto'
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { parseArgs } from 'node:util'
import { BUNDLE_FILE_NAME, SIGNATURE_FILE_NAME, projectKeyFile } from './agent-rules.mjs'

const LINE_WITH_DATA = 1
const KEY_ID_START = 2
const KEY_ID_END = 10
const HASHED_SIGNATURE_KIND = 'ED'
const FAILURE_EXIT_CODE = 1

function decodeMinisign(file) {
  const text = Buffer.from(readFileSync(file, 'utf8'), 'base64').toString('utf8')
  const contents = Buffer.from(text.split('\n')[LINE_WITH_DATA], 'base64')
  return {
    kind: contents.subarray(0, KEY_ID_START).toString('latin1'),
    keyId: contents.subarray(KEY_ID_START, KEY_ID_END),
    data: contents.subarray(KEY_ID_END),
  }
}

function toPublicKey(data) {
  const key = { kty: 'OKP', crv: 'Ed25519', x: data.toString('base64url') }
  return createPublicKey({ key: key, format: 'jwk' })
}

function isSignedWith(key, folder) {
  const signature = decodeMinisign(path.join(folder, SIGNATURE_FILE_NAME))
  const isSameKey = signature.keyId.equals(key.keyId)
  if (!isSameKey || signature.kind !== HASHED_SIGNATURE_KIND) {
    return false
  }
  const contents = readFileSync(path.join(folder, BUNDLE_FILE_NAME))
  const hash = createHash('blake2b512').update(contents).digest()
  return verify(null, hash, toPublicKey(key.data), signature.data)
}

function main() {
  const { values } = parseArgs({
    options: {
      folder: { type: 'string' },
      key: { type: 'string', default: projectKeyFile },
    },
  })
  if (isSignedWith(decodeMinisign(values.key), values.folder)) {
    console.log('The agent rules are signed with the expected key')
    return
  }
  console.error('The agent rules are not signed with the expected key, so nobody would accept them')
  process.exitCode = FAILURE_EXIT_CODE
}

main()
