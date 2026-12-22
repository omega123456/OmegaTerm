import { readFileSync } from 'node:fs'
import path from 'node:path'
import { parse } from 'smol-toml'

export const repositoryRoot = path.resolve(import.meta.dirname, '..')
export const packagingFolder = path.join(repositoryRoot, 'packaging', 'runtime')
export const runtimeFolder = path.join(repositoryRoot, 'runtime')

const PLATFORM_NAMES = { darwin: 'mac', win32: 'windows' }
const FISH_PROGRAMS = { mac: 'fish', windows: 'fish/usr/bin/fish.exe' }

export const currentPlatform = PLATFORM_NAMES[process.platform]

export function readManifest() {
  return parse(readFileSync(path.join(packagingFolder, 'manifest.toml'), 'utf8'))
}

export function fishProgramOf(platform) {
  return FISH_PROGRAMS[platform]
}

export function bundledFishVersion(platform) {
  const fish = readManifest()[platform].downloads.find((download) => download.name === 'fish')
  const [version] = fish.version.split('-')
  return version
}
