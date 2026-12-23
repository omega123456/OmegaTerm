import { Cancelled } from './interruption.mjs'

const Status = {
  ok: 'OK',
  note: 'NOTE',
  warning: 'WARN',
  question: 'ASK',
  stop: 'STOP',
}

const STATUS_WIDTH = 5

export function ok(message) {
  return { status: Status.ok, message }
}

export function note(message) {
  return { status: Status.note, message }
}

export function warning(message) {
  return { status: Status.warning, message }
}

export function question(message, approval) {
  return { status: Status.question, message, approval }
}

export function stop(message) {
  return { status: Status.stop, message }
}

export function printFindings(findings) {
  for (const { status, message } of findings) {
    console.log(`${status.padEnd(STATUS_WIDTH)}${message}`)
  }
}

export function approveFrom(approvals) {
  return ({ message, approval }) => {
    if (!approvals.includes(approval)) {
      throw new Error(`${message}. Ask the person. After a yes, add ${approval}`)
    }
    console.log(`A person agreed to this with ${approval}: ${message}`)
    return true
  }
}

function requireNoStops(findings) {
  const stops = findings.filter(({ status }) => status === Status.stop)
  if (stops.length > 0) {
    throw new Error('A check failed. See the lines with STOP')
  }
}

export async function settleFindings(findings, isApproved) {
  printFindings(findings)
  requireNoStops(findings)
  const questions = findings.filter(({ status }) => status === Status.question)
  for (const finding of questions) {
    const approved = await isApproved(finding)
    if (!approved) {
      throw new Cancelled()
    }
  }
  return questions.map(({ approval }) => approval)
}
