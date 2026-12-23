import { mkdirSync, writeFileSync } from 'node:fs'
import path from 'node:path'

const SOUNDS_FOLDER = path.resolve(import.meta.dirname, '../assets/sounds')
const SAMPLES_PER_SECOND = 44_100
const BYTES_PER_SAMPLE = 2
const LARGEST_SAMPLE = 32_767
const HEADER_BYTES = 44
const FORMAT_BLOCK_BYTES = 16
const BYTES_BEFORE_FILE_LENGTH_ENDS = 8
const UNCOMPRESSED = 1
const ONE_CHANNEL = 1
const BITS_PER_BYTE = 8

const NOTE_SECONDS = 0.14
const LAST_NOTE_SECONDS = 0.42
const LOUDNESS = 0.32
const OVERTONE_SHARE = 0.22
const SECONDS_TO_SWELL = 0.006
const FADING_SPEED = 9

const TUNES = {
  needs_you: [660, 880],
  done: [520, 660],
  failed: [440, 330],
}

function loudnessAt(second, noteSeconds) {
  const swell = Math.min(1, second / SECONDS_TO_SWELL)
  const release = Math.min(1, (noteSeconds - second) / SECONDS_TO_SWELL)
  return LOUDNESS * swell * release * Math.exp(-second * FADING_SPEED)
}

function samplesOfNote(frequency, noteSeconds) {
  const sampleCount = Math.round(noteSeconds * SAMPLES_PER_SECOND)
  return Array.from({ length: sampleCount }, (_, position) => {
    const second = position / SAMPLES_PER_SECOND
    const angle = 2 * Math.PI * frequency * second
    const wave = Math.sin(angle) + OVERTONE_SHARE * Math.sin(2 * angle)
    return wave * loudnessAt(second, noteSeconds)
  })
}

function samplesOfTune(frequencies) {
  const lastPosition = frequencies.length - 1
  return frequencies.flatMap((frequency, position) =>
    samplesOfNote(frequency, position === lastPosition ? LAST_NOTE_SECONDS : NOTE_SECONDS),
  )
}

function waveFile(samples) {
  const soundBytes = samples.length * BYTES_PER_SAMPLE
  const file = Buffer.alloc(HEADER_BYTES + soundBytes)
  file.write('RIFF', 0)
  file.writeUInt32LE(file.length - BYTES_BEFORE_FILE_LENGTH_ENDS, 4)
  file.write('WAVEfmt ', 8)
  file.writeUInt32LE(FORMAT_BLOCK_BYTES, 16)
  file.writeUInt16LE(UNCOMPRESSED, 20)
  file.writeUInt16LE(ONE_CHANNEL, 22)
  file.writeUInt32LE(SAMPLES_PER_SECOND, 24)
  file.writeUInt32LE(SAMPLES_PER_SECOND * BYTES_PER_SAMPLE, 28)
  file.writeUInt16LE(BYTES_PER_SAMPLE, 32)
  file.writeUInt16LE(BYTES_PER_SAMPLE * BITS_PER_BYTE, 34)
  file.write('data', 36)
  file.writeUInt32LE(soundBytes, 40)
  samples.forEach((sample, position) => {
    file.writeInt16LE(
      Math.round(sample * LARGEST_SAMPLE),
      HEADER_BYTES + position * BYTES_PER_SAMPLE,
    )
  })
  return file
}

mkdirSync(SOUNDS_FOLDER, { recursive: true })
for (const [name, frequencies] of Object.entries(TUNES)) {
  writeFileSync(path.join(SOUNDS_FOLDER, `${name}.wav`), waveFile(samplesOfTune(frequencies)))
}
