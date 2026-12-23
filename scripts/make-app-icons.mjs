import { mkdirSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { crc32, deflateSync } from 'node:zlib'

const ICONS_FOLDER = path.resolve(import.meta.dirname, '../packaging/icons')
const BACKGROUND = [0xf7, 0x93, 0x7f]
const LETTER = [0x3a, 0x0f, 0x12]
const FULLY_OPAQUE = 255
const CHANNELS = 4

const CENTRE = 0.5
const MAC_TILE_SIZE = 824 / 1024
const WINDOWS_TILE_SIZE = 1
const CORNER_SHARE = 0.225

const RING_CENTRE = { x: 0.5, y: 0.45 }
const RING_RADIUS = 0.205
const HALF_STROKE = 0.046
const HALF_OPENING_DEGREES = 32
const FOOT_LINE = 0.72
const FOOT_LENGTH = 0.125
const DEGREES_IN_HALF_TURN = 180

const PNG_SIGNATURE = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a])
const BITS_PER_CHANNEL = 8
const COLOUR_WITH_OPACITY = 6
const PNG_SIZE_BYTES = 13
const PNG_BIT_DEPTH_PLACE = 8
const PNG_COLOUR_TYPE_PLACE = 9
const WORD_BYTES = 4

const MAC_PICTURES = {
  icp4: 16,
  icp5: 32,
  ic07: 128,
  ic08: 256,
  ic09: 512,
  ic10: 1024,
  ic11: 32,
  ic12: 64,
  ic13: 256,
  ic14: 512,
}
const MAC_HEADER_BYTES = 8

const WINDOWS_SIZES = [16, 20, 24, 32, 40, 48, 64, 128, 256]
const WINDOWS_HEADER_BYTES = 6
const WINDOWS_ENTRY_BYTES = 16
const WINDOWS_ICON_TYPE = 1
const WINDOWS_BITS_PER_PIXEL = 32
const WINDOWS_SIZE_LIMIT = 256

function lengthOf(x, y) {
  return Math.hypot(x, y)
}

function distanceToTile(point, tileSize) {
  const radius = tileSize * CORNER_SHARE
  const straightHalf = tileSize / 2 - radius
  const beyondX = Math.abs(point.x - CENTRE) - straightHalf
  const beyondY = Math.abs(point.y - CENTRE) - straightHalf
  const outside = lengthOf(Math.max(beyondX, 0), Math.max(beyondY, 0))
  const inside = Math.min(Math.max(beyondX, beyondY), 0)
  return outside + inside - radius
}

function distanceToLine(point, { from, to }) {
  const line = { x: to.x - from.x, y: to.y - from.y }
  const offset = { x: point.x - from.x, y: point.y - from.y }
  const alongLine = (offset.x * line.x + offset.y * line.y) / (line.x ** 2 + line.y ** 2)
  const share = Math.min(1, Math.max(0, alongLine))
  return lengthOf(offset.x - line.x * share, offset.y - line.y * share)
}

function distanceToRing(point, halfOpening) {
  const x = Math.abs(point.x - RING_CENTRE.x)
  const y = point.y - RING_CENTRE.y
  const angleFromBottom = Math.atan2(x, y)
  if (angleFromBottom >= halfOpening) {
    return Math.abs(lengthOf(x, y) - RING_RADIUS)
  }
  return lengthOf(x - RING_RADIUS * Math.sin(halfOpening), y - RING_RADIUS * Math.cos(halfOpening))
}

function distanceToOmega(point) {
  const halfOpening = (HALF_OPENING_DEGREES * Math.PI) / DEGREES_IN_HALF_TURN
  const mirrored = { x: CENTRE + Math.abs(point.x - CENTRE), y: point.y }
  const ringEnd = {
    x: RING_CENTRE.x + RING_RADIUS * Math.sin(halfOpening),
    y: RING_CENTRE.y + RING_RADIUS * Math.cos(halfOpening),
  }
  const ankle = { x: ringEnd.x, y: FOOT_LINE }
  const toe = { x: ringEnd.x + FOOT_LENGTH, y: FOOT_LINE }
  const distance = Math.min(
    distanceToRing(point, halfOpening),
    distanceToLine(mirrored, { from: ringEnd, to: ankle }),
    distanceToLine(mirrored, { from: ankle, to: toe }),
  )
  return distance - HALF_STROKE
}

function coverage(distance, size) {
  return Math.min(1, Math.max(0, 0.5 - distance * size))
}

function colourAt(point, { size, tileSize }) {
  const pointInTile = {
    x: CENTRE + (point.x - CENTRE) / tileSize,
    y: CENTRE + (point.y - CENTRE) / tileSize,
  }
  const letterShare = coverage(distanceToOmega(pointInTile) * tileSize, size)
  const colour = BACKGROUND.map((channel, place) =>
    Math.round(channel + (LETTER[place] - channel) * letterShare),
  )
  const opacity = Math.round(FULLY_OPAQUE * coverage(distanceToTile(point, tileSize), size))
  return [...colour, opacity]
}

function rowsOf(picture) {
  const places = Array.from({ length: picture.size }, (_, place) => (place + 0.5) / picture.size)
  return places.map((y) => {
    const pixels = places.flatMap((x) => colourAt({ x, y }, picture))
    return Buffer.from([0, ...pixels])
  })
}

function numberBytes(value) {
  const bytes = Buffer.alloc(WORD_BYTES)
  bytes.writeUInt32BE(value)
  return bytes
}

function pngPart(name, contents) {
  const named = Buffer.concat([Buffer.from(name), contents])
  return Buffer.concat([numberBytes(contents.length), named, numberBytes(crc32(named))])
}

function pngOf(picture) {
  const description = Buffer.alloc(PNG_SIZE_BYTES)
  description.writeUInt32BE(picture.size, 0)
  description.writeUInt32BE(picture.size, WORD_BYTES)
  description[PNG_BIT_DEPTH_PLACE] = BITS_PER_CHANNEL
  description[PNG_COLOUR_TYPE_PLACE] = COLOUR_WITH_OPACITY
  return Buffer.concat([
    PNG_SIGNATURE,
    pngPart('IHDR', description),
    pngPart('IDAT', deflateSync(Buffer.concat(rowsOf(picture)))),
    pngPart('IEND', Buffer.alloc(0)),
  ])
}

function macIcon() {
  const parts = Object.entries(MAC_PICTURES).map(([type, size]) => {
    const png = pngOf({ size, tileSize: MAC_TILE_SIZE })
    return Buffer.concat([Buffer.from(type), numberBytes(png.length + MAC_HEADER_BYTES), png])
  })
  const contents = Buffer.concat(parts)
  return Buffer.concat([
    Buffer.from('icns'),
    numberBytes(contents.length + MAC_HEADER_BYTES),
    contents,
  ])
}

function windowsEntry({ size, png, offset }) {
  const entry = Buffer.alloc(WINDOWS_ENTRY_BYTES)
  entry[0] = size % WINDOWS_SIZE_LIMIT
  entry[1] = size % WINDOWS_SIZE_LIMIT
  entry.writeUInt16LE(1, 4)
  entry.writeUInt16LE(WINDOWS_BITS_PER_PIXEL, 6)
  entry.writeUInt32LE(png.length, 8)
  entry.writeUInt32LE(offset, 12)
  return entry
}

function windowsIcon() {
  const header = Buffer.alloc(WINDOWS_HEADER_BYTES)
  header.writeUInt16LE(WINDOWS_ICON_TYPE, 2)
  header.writeUInt16LE(WINDOWS_SIZES.length, 4)
  const pngs = WINDOWS_SIZES.map((size) => pngOf({ size, tileSize: WINDOWS_TILE_SIZE }))
  let offset = WINDOWS_HEADER_BYTES + WINDOWS_ENTRY_BYTES * pngs.length
  const entries = pngs.map((png, place) => {
    const entry = windowsEntry({ size: WINDOWS_SIZES[place], png, offset })
    offset += png.length
    return entry
  })
  return Buffer.concat([header, ...entries, ...pngs])
}

mkdirSync(ICONS_FOLDER, { recursive: true })
writeFileSync(path.join(ICONS_FOLDER, 'omegaterm.icns'), macIcon())
writeFileSync(path.join(ICONS_FOLDER, 'omegaterm.ico'), windowsIcon())
