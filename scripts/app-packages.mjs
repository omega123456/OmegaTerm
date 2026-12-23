import { readFileSync } from 'node:fs'
import path from 'node:path'
import { parse } from 'smol-toml'
import { repositoryRoot } from './runtime-manifest.mjs'

const PRODUCT = 'omegaTerm'

export function readAppVersion() {
  const manifest = readFileSync(path.join(repositoryRoot, 'Cargo.toml'), 'utf8')
  return parse(manifest).workspace.package.version
}

export function appPackageNames(version) {
  const macName = `${PRODUCT}_${version}_aarch64`
  const windowsInstaller = `${PRODUCT}_${version}_x64-setup.exe`
  return {
    mac: {
      product: PRODUCT,
      installer: `${macName}.dmg`,
      updatePackage: `${macName}.app.tar.gz`,
    },
    windows: {
      product: PRODUCT,
      installer: windowsInstaller,
      updatePackage: windowsInstaller,
    },
  }
}

export const FEED_FILE_NAME = 'latest.json'
export const SIGNATURE_EXTENSION = '.sig'
export const RELEASES_ADDRESS = 'https://github.com/omega123456/OmegaTerm/releases'

const FEED_PLATFORMS = {
  mac: { name: 'macos-aarch64', format: 'app' },
  windows: { name: 'windows-x86_64', format: 'nsis' },
}

export function sourceArchiveName(version) {
  return `${PRODUCT}_${version}_sources.tar`
}

export function licenceArchiveName(version) {
  return `${PRODUCT}_${version}_licences.zip`
}

export function updateFeed(version, signatureOf) {
  const names = appPackageNames(version)
  const platforms = Object.entries(FEED_PLATFORMS).map(([system, { name, format }]) => {
    const { updatePackage } = names[system]
    const url = `${RELEASES_ADDRESS}/download/v${version}/${updatePackage}`
    return [name, { url, signature: signatureOf(updatePackage), format }]
  })
  return { version, platforms: Object.fromEntries(platforms) }
}

export function releaseFileNames(version) {
  const { mac, windows } = appPackageNames(version)
  const updatePackages = [mac.updatePackage, windows.updatePackage]
  return [
    mac.installer,
    ...updatePackages,
    ...updatePackages.map((name) => name + SIGNATURE_EXTENSION),
    FEED_FILE_NAME,
    licenceArchiveName(version),
    sourceArchiveName(version),
  ]
}
