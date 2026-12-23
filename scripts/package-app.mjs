import { spawnSync } from 'node:child_process'
import {
  cpSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  renameSync,
  rmSync,
  statSync,
  writeFileSync,
} from 'node:fs'
import path from 'node:path'
import { parseArgs } from 'node:util'
import { parse } from 'smol-toml'
import { appPackageNames, readAppVersion } from './app-packages.mjs'
import { writeLibraryLicences } from './library-licences.mjs'
import { currentPlatform, repositoryRoot, runtimeFolder } from './runtime-manifest.mjs'

const PACKAGES_FOLDER = path.join(repositoryRoot, 'target', 'packages')
const RESOURCES_FOLDER = path.join(repositoryRoot, 'target', 'app-resources')
const PACKAGING_FOLDER = path.join(repositoryRoot, 'packaging')
const LICENCE_FILES = ['LICENSE', 'THIRD-PARTY.md']
const EMPTY_FOLDER_MARKER = '.keep'
const LARGEST_DOWNLOAD_MEGABYTES = 50
const BYTES_IN_MEGABYTE = 1_000_000
const FAILURE_EXIT_CODE = 1
const WINDOWS_INSTALLER_ENDING = '-setup.exe'
const REMOVING_APP_FOLDERS = path.join(PACKAGING_FOLDER, 'windows', 'remove-app-folders.nsh')
const FINISHING_STEPS = { mac: archiveMacApp, windows: nameWindowsInstaller }
const FORMATS = { mac: ['app', 'dmg'], windows: ['nsis'] }

function run(program, programArguments, folder) {
  const { status, error } = spawnSync(program, programArguments, { cwd: folder, stdio: 'inherit' })
  if (status !== 0) {
    throw new Error(`${program} failed: ${error?.message ?? `exit code ${status}`}`)
  }
}

function isVisible(source) {
  return !path.basename(source).startsWith('.')
}

function keepEmptyFolders(folder) {
  const entries = readdirSync(folder, { withFileTypes: true })
  if (entries.length === 0) {
    writeFileSync(path.join(folder, EMPTY_FOLDER_MARKER), '')
  }
  entries
    .filter((entry) => entry.isDirectory())
    .forEach((entry) => keepEmptyFolders(path.join(folder, entry.name)))
}

function collectRuntime() {
  const fetched = path.join(runtimeFolder, currentPlatform)
  if (!existsSync(fetched)) {
    throw new Error('Run "pnpm runtime:fetch" first')
  }
  const collected = path.join(RESOURCES_FOLDER, 'runtime', currentPlatform)
  cpSync(fetched, collected, { recursive: true, filter: isVisible })
  keepEmptyFolders(collected)
}

function collectLicences() {
  const folder = path.join(RESOURCES_FOLDER, 'licences')
  cpSync(path.join(PACKAGING_FOLDER, 'licences'), folder, { recursive: true })
  LICENCE_FILES.forEach((name) => cpSync(path.join(repositoryRoot, name), path.join(folder, name)))
  writeLibraryLicences(path.join(folder, 'Rust-libraries.txt'))
}

function packagerConfiguration(signingIdentity) {
  const configuration = parse(readFileSync(path.join(PACKAGING_FOLDER, 'Packager.toml'), 'utf8'))
  const preinstallSection = readFileSync(REMOVING_APP_FOLDERS, 'utf8')
  return {
    ...configuration,
    version: readAppVersion(),
    formats: FORMATS[currentPlatform],
    macos: { ...configuration.macos, signingIdentity },
    nsis: { ...configuration.nsis, preinstallSection },
  }
}

function buildPackages(signingIdentity) {
  const configuration = JSON.stringify(packagerConfiguration(signingIdentity))
  run('cargo-packager', ['packager', '--config', configuration], PACKAGING_FOLDER)
}

function nameWindowsInstaller(names) {
  const [installer] = readdirSync(PACKAGES_FOLDER).filter(isWindowsInstaller)
  renameSync(path.join(PACKAGES_FOLDER, installer), path.join(PACKAGES_FOLDER, names.installer))
}

function isWindowsInstaller(name) {
  return name.endsWith(WINDOWS_INSTALLER_ENDING)
}

function archiveMacApp(names) {
  run(
    '/usr/bin/tar',
    ['--no-mac-metadata', '-czf', names.updatePackage, `${names.product}.app`],
    PACKAGES_FOLDER,
  )
}

function requireSmallDownload(name) {
  const { size } = statSync(path.join(PACKAGES_FOLDER, name))
  const megabytes = size / BYTES_IN_MEGABYTE
  console.log(`${name}: ${megabytes.toFixed(1)} MB`)
  if (megabytes > LARGEST_DOWNLOAD_MEGABYTES) {
    throw new Error(`${name} is larger than ${LARGEST_DOWNLOAD_MEGABYTES} MB`)
  }
}

function main() {
  const { values } = parseArgs({ options: { identity: { type: 'string' } } })
  const names = appPackageNames(readAppVersion())[currentPlatform]
  rmSync(PACKAGES_FOLDER, { recursive: true, force: true })
  rmSync(RESOURCES_FOLDER, { recursive: true, force: true })
  mkdirSync(PACKAGES_FOLDER, { recursive: true })
  collectRuntime()
  collectLicences()
  buildPackages(values.identity)
  FINISHING_STEPS[currentPlatform](names)
  new Set([names.installer, names.updatePackage]).forEach(requireSmallDownload)
}

try {
  main()
} catch (problem) {
  console.error(problem.message)
  process.exitCode = FAILURE_EXIT_CODE
}
