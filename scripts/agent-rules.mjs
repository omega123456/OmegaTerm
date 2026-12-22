import { readFileSync, readdirSync } from 'node:fs'
import path from 'node:path'
import { parse } from 'smol-toml'

const repositoryRoot = path.resolve(import.meta.dirname, '..')
const agentsFolder = path.join(repositoryRoot, 'agents')
const RULE_FILE_NAME = /^[a-z0-9][a-z0-9-]*\.toml$/

export const rulesFolder = path.join(agentsFolder, 'rules')
export const noticeFile = path.join(agentsFolder, 'NOTICE')
export const projectKeyFile = path.join(repositoryRoot, 'packaging', 'update-key.pub')

export const BUNDLE_FILE_NAME = 'agent-rules.json'
export const SIGNATURE_FILE_NAME = 'agent-rules.json.sig'

export function isRuleFileName(name) {
  return RULE_FILE_NAME.test(name)
}

export function readRuleFiles() {
  const names = readdirSync(rulesFolder).filter(isRuleFileName).sort()
  return new Map(names.map((name) => [name, readFileSync(path.join(rulesFolder, name), 'utf8')]))
}

export function readCataloguedAgents() {
  const catalogue = parse(readFileSync(path.join(agentsFolder, 'catalogue.toml'), 'utf8'))
  return new Set(catalogue.agents.map((agent) => agent.id))
}
