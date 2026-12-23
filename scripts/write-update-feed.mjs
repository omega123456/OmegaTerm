import { readFileSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { parseArgs } from 'node:util'
import {
  FEED_FILE_NAME,
  SIGNATURE_EXTENSION,
  readAppVersion,
  updateFeed,
} from './app-packages.mjs'

const INDENTATION = 2

const { values } = parseArgs({ options: { folder: { type: 'string' } } })
const signatureOf = (name) =>
  readFileSync(path.join(values.folder, name + SIGNATURE_EXTENSION), 'utf8').trim()
const feed = updateFeed(readAppVersion(), signatureOf)
const feedFile = path.join(values.folder, FEED_FILE_NAME)
writeFileSync(feedFile, `${JSON.stringify(feed, null, INDENTATION)}\n`)
console.log(`Wrote ${feedFile}`)
