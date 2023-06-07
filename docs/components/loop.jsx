'use client'

import { useEffect, useRef, useState } from 'react'
import { loop } from '../content.mjs'
import { useReducedMotion } from './motion'

const R = 190, C = 260
// long enough to read the longest stage; the bar in globals.css takes it as --step
const STEP_MS = 6500
const r2 = (n) => Math.round(n * 100) / 100

const point = (i, r = R) => {
  const a = (i / loop.length) * Math.PI * 2 - Math.PI / 2
  return [r2(C + Math.cos(a) * r), r2(C + Math.sin(a) * r)]
}
const TAIL = [r2(C - R * Math.sin(0.9)), r2(C - R * Math.cos(0.9))]

// The five stages of the loop on a ring. A comet runs around it and lights
// each stage as it passes. Pointing at it pauses the run; choosing a stage,
// or the Pause button, stops it until Resume. The button stays in place, so
// keyboard focus never falls off it.
export default function Loop() {
  // a counter that only grows, so the comet never runs backwards to wrap
  const [tick, setTick] = useState(0)
  const [held, setHeld] = useState(false)
  const [seen, setSeen] = useState(false)
  const [hover, setHover] = useState(false)
  const [mounted, setMounted] = useState(false)
  const still = useReducedMotion()
  const box = useRef(null)
  const running = seen && !still
  const moving = running && !held && !hover

  useEffect(() => {
    setMounted(true)
    const io = new IntersectionObserver(([e]) => setSeen(e.isIntersecting), { threshold: 0.3 })
    io.observe(box.current)
    return () => io.disconnect()
  }, [])

  useEffect(() => {
    if (!moving) return undefined
    const id = setInterval(() => setTick((t) => t + 1), STEP_MS)
    return () => clearInterval(id)
  }, [moving])

  const n = loop.length
  const active = tick % n
  const choose = (i) => {
    setTick((t) => t + ((i - (t % n) + n) % n))
    setHeld(true)
  }

  const angle = (tick / n) * 360
  const step = loop[active]

  return (
    <div
      className="loop"
      ref={box}
      style={{ '--step': `${STEP_MS}ms` }}
      onPointerEnter={() => setHover(true)}
      onPointerLeave={() => setHover(false)}
    >
      <div className="loop-stage">
        <svg viewBox="0 0 520 520" className="loop-svg" aria-hidden="true">
          <defs>
            <linearGradient id="loop-stroke" x1="0" y1="0" x2="1" y2="1">
              <stop offset="0" stopColor="#00f0ff" />
              <stop offset="0.5" stopColor="#ff2bd6" />
              <stop offset="1" stopColor="#d4ff3a" />
            </linearGradient>
            <filter id="loop-bloom" x="-50%" y="-50%" width="200%" height="200%">
              <feGaussianBlur stdDeviation="5" result="b" />
              <feMerge><feMergeNode in="b" /><feMergeNode in="SourceGraphic" /></feMerge>
            </filter>
          </defs>
          <circle cx={C} cy={C} r={R + 36} className="loop-ring-faint" />
          <circle cx={C} cy={C} r={R} className="loop-ring" stroke="url(#loop-stroke)" />
          <circle cx={C} cy={C} r={R - 34} className="loop-ring-ticks" />
          <g className="loop-comet" style={{ transform: `rotate(${angle}deg)` }} filter="url(#loop-bloom)">
            <path d={`M ${C} ${C - R} A ${R} ${R} 0 0 0 ${TAIL[0]} ${TAIL[1]}`} className="loop-tail" />
            <circle cx={C} cy={C - R} r="7" className="loop-head" />
          </g>
          {loop.map((s, i) => {
            const [x, y] = point(i)
            return (
              <g key={s.key} className={`loop-node${i === active ? ' on' : ''}`}>
                <circle cx={x} cy={y} r="30" className="loop-node-disc" />
                <text x={x} y={y + 5} textAnchor="middle" className="loop-node-n">{String(i + 1).padStart(2, '0')}</text>
              </g>
            )
          })}
          <text x={C} y={C - 6} textAnchor="middle" className="loop-center">PRACTICE</text>
          <text x={C} y={C + 22} textAnchor="middle" className="loop-center loop-center-b">→ IMPROVEMENT</text>
        </svg>
        <ol className="loop-tabs">
          {loop.map((s, i) => {
            const [x, y] = point(i, R)
            return (
              <li key={s.key} style={{ left: `${(x / 520) * 100}%`, top: `${(y / 520) * 100}%` }}>
                <button type="button" className={i === active ? 'on' : ''} aria-pressed={i === active} onClick={() => choose(i)}>
                  <span>{s.title}</span>
                </button>
              </li>
            )
          })}
        </ol>
      </div>
      <div className="loop-text" aria-live={held ? 'polite' : 'off'}>
        <p className="eyebrow">STAGE {String(active + 1).padStart(2, '0')} / {String(loop.length).padStart(2, '0')}</p>
        <h3 key={step.key} className="loop-title">{step.title}</h3>
        <p key={`${step.key}-t`} className="loop-copy">{step.text}</p>
        <div className="loop-bar"><span key={`${tick}-${moving}`} className={moving ? 'run' : ''} /></div>
        {mounted && !still && (
          <button type="button" className="loop-resume" onClick={() => setHeld((h) => !h)}>
            {held ? 'Resume the loop' : 'Pause the loop'}
          </button>
        )}
      </div>
    </div>
  )
}
