const INTERRUPTING_SIGNALS = ['SIGINT', 'SIGTERM', 'SIGHUP']

let receivedSignal = null

export class Cancelled extends Error {
  constructor() {
    super('Cancelled')
  }
}

export function listenForInterruptions() {
  for (const signal of INTERRUPTING_SIGNALS) {
    process.on(signal, () => {
      receivedSignal = signal
    })
  }
}

export function wasInterrupted() {
  return receivedSignal !== null
}

export function requireNoInterruption() {
  if (wasInterrupted()) {
    throw new Cancelled()
  }
}
