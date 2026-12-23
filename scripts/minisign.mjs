import { createHash, createPublicKey, verify } from 'node:crypto'
import { readFileSync } from 'node:fs'

const LINE_WITH_DATA = 1
const LINE_WITH_SIGNED_COMMENT = 2
const NAME_LABEL = 'file:'
const KEY_ID_START = 2
const KEY_ID_END = 10
const HASHED_SIGNATURE_KIND = 'ED'

function linesOf(file) {
  return Buffer.from(readFileSync(file, 'utf8'), 'base64').toString('utf8').split('\n')
}

function decodeMinisign(file) {
  const contents = Buffer.from(linesOf(file)[LINE_WITH_DATA], 'base64')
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

export function signedNameOf(signatureFile) {
  return linesOf(signatureFile)[LINE_WITH_SIGNED_COMMENT].split(NAME_LABEL).at(-1).trim()
}

export function isSignedWith({ keyFile, file, signatureFile }) {
  const key = decodeMinisign(keyFile)
  const signature = decodeMinisign(signatureFile)
  const isSameKey = signature.keyId.equals(key.keyId)
  if (!isSameKey || signature.kind !== HASHED_SIGNATURE_KIND) {
    return false
  }
  const hash = createHash('blake2b512').update(readFileSync(file)).digest()
  return verify(null, hash, toPublicKey(key.data), signature.data)
}
