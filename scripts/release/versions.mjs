const VERSION_PATTERN = /^(\d+)\.(\d+)\.(\d+)$/
const TEST_VERSION_PREFIX = '0.0.'
const TAG_PREFIX = 'v'

const CURRENT_VERSION_CHOICE = 'current'

const NEXT_VERSIONS = {
  major: ([major]) => [major + 1, 0, 0],
  minor: ([major, minor]) => [major, minor + 1, 0],
  patch: ([major, minor, patch]) => [major, minor, patch + 1],
}

export function tagOf(version) {
  return TAG_PREFIX + version
}

export function versionOfTag(tag) {
  return tag.slice(TAG_PREFIX.length)
}

export function isVersionTag(tag) {
  return tag.startsWith(TAG_PREFIX) && VERSION_PATTERN.test(versionOfTag(tag))
}

export function isTestVersion(version) {
  return version.startsWith(TEST_VERSION_PREFIX)
}

function compareVersions(version, otherVersion) {
  return version.localeCompare(otherVersion, 'en', { numeric: true })
}

function isNewer(version, otherVersion) {
  return compareVersions(version, otherVersion) > 0
}

export function newestVersionOf(tags) {
  return tags.map(versionOfTag).sort(compareVersions).at(-1)
}

function numbersOf(version) {
  const match = VERSION_PATTERN.exec(version)
  if (!match) {
    throw new Error('Name a version such as 0.4.0, or one of major, minor, patch and current')
  }
  return match.slice(1).map(Number)
}

export function wantedVersion(choice, currentVersion) {
  if (choice === CURRENT_VERSION_CHOICE) {
    return currentVersion
  }
  const next = NEXT_VERSIONS[choice]
  const numbers = next ? next(numbersOf(currentVersion)) : numbersOf(choice)
  return numbers.join('.')
}

export function versionChoices({ currentVersion, versionTags }) {
  const choices = Object.keys(NEXT_VERSIONS)
  const isCurrentReleased = versionTags.includes(tagOf(currentVersion))
  const names = isCurrentReleased ? choices : [...choices, CURRENT_VERSION_CHOICE]
  return names.map((name) => ({ name, version: wantedVersion(name, currentVersion) }))
}

export function versionProblem(version, repository) {
  const { currentVersion, localVersionTags, originVersionTags, versionTags } = repository
  const tag = tagOf(version)
  if (originVersionTags.includes(tag)) {
    return `The tag ${tag} already exists on origin`
  }
  if (localVersionTags.includes(tag)) {
    return (
      `The tag ${tag} already exists on this computer, but not on origin. ` +
      `"git tag --delete ${tag}" removes it`
    )
  }
  if (isNewer(currentVersion, version)) {
    return `${version} is older than ${currentVersion}, the version in Cargo.toml`
  }
  const newestVersion = newestVersionOf(versionTags)
  if (newestVersion && !isNewer(version, newestVersion)) {
    return `${version} is not newer than ${newestVersion}, which has a tag already`
  }
  return null
}
