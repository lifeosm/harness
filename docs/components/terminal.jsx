'use client'

import { useEffect, useRef, useState } from 'react'
import { terminal } from '../content.mjs'
import { useReducedMotion } from './motion'

const TYPE_MS = 38, LINE_MS = 260

// Types the sketch of the planned CLI once, when it first scrolls into view,
// and keeps the result on screen. One button stops the typing and shows it
// all, or types it again; it stays in place, so keyboard focus stays on it.
// With reduced motion it shows the whole session at once.
export default function Terminal() {
  const still = useReducedMotion()
  const [run, setRun] = useState(0)
  const [lines, setLines] = useState(terminal.length)
  const [chars, setChars] = useState(0)
  const [done, setDone] = useState(true)
  const [mounted, setMounted] = useState(false)
  const stop = useRef(() => {})
  const box = useRef(null)

  useEffect(() => setMounted(true), [])

  useEffect(() => {
    if (still) {
      setLines(terminal.length)
      setDone(true)
      return undefined
    }
    let timer = 0, line = 0, ch = 0
    setLines(0)
    setChars(0)
    setDone(false)

    const step = () => {
      if (line >= terminal.length) {
        setDone(true)
        return
      }
      const item = terminal[line]
      if (item.cmd && ch < item.cmd.length) {
        ch += 1
        setLines(line)
        setChars(ch)
        timer = setTimeout(step, TYPE_MS + Math.random() * 40)
        return
      }
      line += 1
      ch = 0
      setLines(line)
      setChars(0)
      timer = setTimeout(step, item.cmd ? LINE_MS * 2 : LINE_MS)
    }

    stop.current = () => {
      clearTimeout(timer)
      io.disconnect()
      setLines(terminal.length)
      setDone(true)
    }
    const io = new IntersectionObserver(([e]) => {
      if (!e.isIntersecting) return
      io.disconnect()
      step()
    }, { threshold: 0.35 })
    io.observe(box.current)
    return () => {
      io.disconnect()
      clearTimeout(timer)
    }
  }, [still, run])

  const typing = !done && lines < terminal.length && terminal[lines]?.cmd
  return (
    <div className="term" ref={box} data-tilt>
      <div className="term-bar">
        <i /><i /><i />
        <span>harness — sketch of the planned CLI</span>
        <b>PREVIEW</b>
      </div>
      <div className="term-body" role="region" aria-label="A sketch of the planned harness command line on made-up sessions" tabIndex={0}>
        {terminal.slice(0, lines).map((l, i) => (
          <div key={i} className={l.cmd ? 'term-cmd' : `term-out ${l.tone ?? ''}`}>
            {l.cmd ? <><span className="term-ps" aria-hidden="true">❯</span> {l.cmd}</> : l.out}
          </div>
        ))}
        {typing && (
          <div className="term-cmd" aria-hidden="true"><span className="term-ps">❯</span> {terminal[lines].cmd.slice(0, chars)}<span className="term-caret" /></div>
        )}
        {done && (
          <div className="term-cmd" aria-hidden="true">
            <span className="term-ps">❯</span> <span className="term-caret" />
          </div>
        )}
      </div>
      <div className="term-foot">
        {mounted && !still && (
          <button type="button" className="term-replay" onClick={() => (done ? setRun((r) => r + 1) : stop.current())}>
            {done ? 'Replay' : 'Show all'}
          </button>
        )}
      </div>
    </div>
  )
}
