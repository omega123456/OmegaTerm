import { spawnSync } from 'node:child_process'
import { readdirSync, readFileSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { repositoryRoot } from './runtime-manifest.mjs'

const RUST_SYSTEMS = { darwin: 'aarch64-apple-darwin', win32: 'x86_64-pc-windows-msvc' }
const LICENCE_FILE = /^(licen[cs]e|copying|copyright|notice|unlicense)/i
const LARGEST_ANSWER_BYTES = 200_000_000
const SEPARATOR = '='.repeat(80)

function cargoMetadata() {
  const system = RUST_SYSTEMS[process.platform]
  const answer = spawnSync(
    'cargo',
    ['metadata', '--locked', '--format-version', '1', '--filter-platform', system],
    { cwd: repositoryRoot, encoding: 'utf8', maxBuffer: LARGEST_ANSWER_BYTES },
  )
  if (answer.status !== 0) {
    throw new Error(`cargo metadata failed: ${answer.stderr ?? answer.error?.message}`)
  }
  return JSON.parse(answer.stdout)
}

function isLinked(dependency) {
  return dependency.dep_kinds.some(({ kind }) => kind === null)
}

function linkedPackageIds({ resolve, packages }) {
  const nodes = new Map(resolve.nodes.map((node) => [node.id, node]))
  const app = packages.find(({ name }) => name === 'omegaterm-app')
  const found = new Set([app.id])
  for (const id of found) {
    nodes
      .get(id)
      .deps.filter(isLinked)
      .forEach((dependency) => found.add(dependency.pkg))
  }
  return found
}

function licenceTexts({ manifest_path: manifestPath }) {
  const folder = path.dirname(manifestPath)
  return readdirSync(folder, { withFileTypes: true })
    .filter((entry) => entry.isFile() && LICENCE_FILE.test(entry.name))
    .map((entry) => readFileSync(path.join(folder, entry.name), 'utf8').trim())
}

function chapterOf(library) {
  const title = `${library.name} ${library.version} (${library.license ?? 'see below'})`
  const place = library.repository ?? `https://crates.io/crates/${library.name}`
  return [SEPARATOR, title, place, '', ...licenceTexts(library)].join('\n')
}

export function writeLibraryLicences(file) {
  const metadata = cargoMetadata()
  const linked = linkedPackageIds(metadata)
  const chapters = metadata.packages
    .filter(({ id, source }) => linked.has(id) && source !== null)
    .sort((first, second) => first.name.localeCompare(second.name))
    .map(chapterOf)
  writeFileSync(file, `${chapters.join('\n\n')}\n`)
}
