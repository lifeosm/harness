'use client'

import { useState } from 'react'
import screens from './screens.json'
import styles from './browser-demo.module.css'

const examples = [
  ['sessions', 'Sessions', 'Read the Logbook verdict next to each title. The selected session is still in progress.'],
  ['preview', 'Preview · o', 'Compare similar titles by reading the request and reply. Scroll with j and k.'],
  ['rename', 'Rename · n', 'Clear the old title with Ctrl+U. Enter saves your name in the Logbook.'],
  ['verdict', 'Verdict · m', 'Press s to select success, then Enter to save. Esc cancels.'],
  ['hidden', 'Hidden · Tab', 'The search for “review” matches one delegated task. Press Tab to show it and keep the search.'],
  ['filters', 'Filters · f', 'Set Verdict to wip. The list updates while you change filters. Enter returns to the matching row.'],
  ['agent', 'Agent work · Tab × 2', 'From Personal, press Tab twice to see delegated work. Press b on this review to select its parent.'],
  ['archive', 'Archive · v', 'From Active, press v to browse archived sessions. Press a to restore this one in harness.'],
]

function Frame({ name, size }) {
  const rows = screens[name][size].split('\n')
  return (
    <pre className={styles[size]} aria-label="Sample terminal output" tabIndex={0}>
      {rows.map((row, i) => {
        const start = name === 'filters' ? row.indexOf(' > Verdict') : row.startsWith('│ > ') ? 1 : -1
        const end = row.indexOf('│', start)
        const style = i === 0 ? styles.heading : i === 1 ? styles.chips : undefined
        return (
          <span key={i} className={style}>
            {start < 0 ? row : <>{row.slice(0, start)}<span className={styles.selected}>{row.slice(start, end)}</span>{row.slice(end)}</>}
            {i === rows.length - 1 ? null : '\n'}
          </span>
        )
      })}
    </pre>
  )
}

export default function BrowserDemo() {
  const [current, setCurrent] = useState(0)
  const [name, , caption] = examples[current]
  return (
    <figure className={styles.demo}>
      <div role="group" aria-label="Terminal examples" className={styles.controls}>
        {examples.map(([id, label], i) => (
          <button key={id} type="button" aria-pressed={current === i} onClick={() => setCurrent(i)}>{label}</button>
        ))}
      </div>
      <Frame name={name} size="wide" />
      <Frame name={name} size="compact" />
      <figcaption aria-live="polite"><b>Sample project.</b> {caption}</figcaption>
    </figure>
  )
}
