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
