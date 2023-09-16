import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { MANIFEST_PATH, checkManifest, checkPng, checkSvg } from './hub-kit.mjs'

// .github/card.json is what the tap shows about harness: brew-action reads it
// at the release tag, so a broken card ships with the release.
const card = JSON.parse(readFileSync(MANIFEST_PATH, 'utf8'))

test('the card is a valid manifest', () => {
  assert.deepEqual(checkManifest(card), [])
})

test('the icon and the social preview pass the checks of the hubs', () => {
  assert.deepEqual(checkSvg(readFileSync(card.icon, 'utf8')), [])
  assert.deepEqual(checkPng(readFileSync(card.og)), [])
})
