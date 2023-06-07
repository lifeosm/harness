'use client'

import { useEffect, useRef } from 'react'
import { useReducedMotion } from './motion'

const CX = 300, CY = 300, RX = 250, RY = 92
// the moment of the orbit the server renders, and the still picture shows
const T0 = 2.6
const PACKETS = [0, 1].flatMap((i) => [
  ...[0, 0.33, 0.66].map((k) => ({ i, k, dir: 'in' })),
  { i, k: 0.5, dir: 'out' },
])

const r1 = (n) => Math.round(n * 10) / 10
const r2 = (n) => Math.round(n * 100) / 100

// Where everything is at second t: each body on the ellipse, its depth (behind
// the core when negative), and the packets travelling along its tether.
function frame(t) {
  const bodies = [0, 1].map((i) => {
    const a = t * 0.32 + i * Math.PI
    const depth = Math.sin(a)
    return { x: r1(CX + Math.cos(a) * RX), y: r1(CY + depth * RY), depth, scale: r2(0.78 + (depth + 1) * 0.2) }
  })
  const packets = PACKETS.map(({ i, k, dir }) => {
    const b = bodies[i]
    let f = (t * 0.45 + k) % 1
    if (dir === 'out') f = 1 - f
    return { x: r1(b.x + (CX - b.x) * f), y: r1(b.y + (CY - b.y) * f), opacity: r2(Math.sin(f * Math.PI) * 0.95) }
  })
  return { bodies, packets }
}

const bodyTransform = (b) => `translate(${b.x} ${b.y}) scale(${b.scale})`

// Claude Code and Codex circle the harness knot on one tilted orbit. Sessions
// flow down their tethers into the core as magenta packets, lessons flow back
// out as lime ones. A planet passes behind the core on the far side: each is
// drawn in both layers, and only the copy on its current side is shown.
export default function Orbit() {
  const svg = useRef(null)
  const still = useReducedMotion()
  const first = frame(T0)

  useEffect(() => {
    const root = svg.current
    const uses = [0, 1].map((i) => ({
      back: root.querySelector(`[data-slot="back-${i}"]`),
      front: root.querySelector(`[data-slot="front-${i}"]`),
      tether: root.querySelector(`[data-tether="${i}"]`),
    }))
    const dots = [...root.querySelectorAll('[data-packet]')]

    const paint = (t) => {
      const { bodies, packets } = frame(t)
      bodies.forEach((b, i) => {
        const u = uses[i]
        const tr = bodyTransform(b)
        u.back.setAttribute('transform', tr)
        u.front.setAttribute('transform', tr)
        u.back.style.visibility = b.depth < 0 ? 'visible' : 'hidden'
        u.front.style.visibility = b.depth < 0 ? 'hidden' : 'visible'
        u.tether.setAttribute('x2', b.x)
        u.tether.setAttribute('y2', b.y)
        u.tether.style.opacity = r2(0.35 + (b.depth + 1) * 0.3)
      })
      packets.forEach((p, j) => {
        dots[j].setAttribute('cx', p.x)
        dots[j].setAttribute('cy', p.y)
        dots[j].style.opacity = p.opacity
      })
    }

    if (still) {
      paint(T0)
      return undefined
    }
    let raf = 0
    const start = performance.now() - T0 * 1000
    const loop = (now) => {
      paint((now - start) / 1000)
      raf = requestAnimationFrame(loop)
    }
    const io = new IntersectionObserver(([e]) => {
      cancelAnimationFrame(raf)
      if (e.isIntersecting) raf = requestAnimationFrame(loop)
    })
    io.observe(root)
    return () => {
      io.disconnect()
      cancelAnimationFrame(raf)
    }
  }, [still])

  const slot = (layer, i) => {
    const b = first.bodies[i]
    const shown = layer === 'back' ? b.depth < 0 : b.depth >= 0
    return <use key={`${layer}-${i}`} href={`#orbit-body-${i}`} data-slot={`${layer}-${i}`} transform={bodyTransform(b)} style={{ visibility: shown ? 'visible' : 'hidden' }} />
  }

  return (
    <svg ref={svg} className="orbit" viewBox="0 0 600 600" role="img" aria-label="Claude Code and Codex orbit the harness core, exchanging sessions and lessons">
      <defs>
        <radialGradient id="core-glow">
          <stop offset="0" stopColor="#ff2bd6" stopOpacity="0.9" />
          <stop offset="0.45" stopColor="#7b5cff" stopOpacity="0.35" />
          <stop offset="1" stopColor="#04020c" stopOpacity="0" />
        </radialGradient>
        <radialGradient id="claude-fill" cx="0.35" cy="0.35">
          <stop offset="0" stopColor="#ffe2b8" />
          <stop offset="0.5" stopColor="#ff9a3c" />
          <stop offset="1" stopColor="#7a2a00" />
        </radialGradient>
        <radialGradient id="codex-fill" cx="0.35" cy="0.35">
          <stop offset="0" stopColor="#e6fdff" />
          <stop offset="0.5" stopColor="#2fe3ff" />
          <stop offset="1" stopColor="#00384a" />
        </radialGradient>
        <filter id="bloom" x="-50%" y="-50%" width="200%" height="200%">
          <feGaussianBlur stdDeviation="4" result="b" />
          <feMerge><feMergeNode in="b" /><feMergeNode in="SourceGraphic" /></feMerge>
        </filter>
        <g id="orbit-body-0" className="body body-claude">
          <circle r="30" fill="url(#claude-fill)" />
          <ellipse rx="46" ry="11" className="body-ring" />
          <text y="58" textAnchor="middle" className="body-label">CLAUDE CODE</text>
        </g>
        <g id="orbit-body-1" className="body body-codex">
          <circle r="27" fill="url(#codex-fill)" />
          <circle r="38" className="body-ring" />
          <text y="56" textAnchor="middle" className="body-label">CODEX</text>
        </g>
      </defs>

      <circle cx={CX} cy={CY} r="210" fill="url(#core-glow)" className="orbit-halo" />
      <g className="orbit-rings">
        <ellipse cx={CX} cy={CY} rx={RX + 34} ry={RY + 14} className="ring ring-faint" />
        <ellipse cx={CX} cy={CY} rx={RX} ry={RY} className="ring ring-main" />
        <ellipse cx={CX} cy={CY} rx={RX - 70} ry={RY - 26} className="ring ring-dash" />
      </g>

      <g>{[0, 1].map((i) => slot('back', i))}</g>

      <g filter="url(#bloom)">
        {first.bodies.map((b, i) => (
          <line key={i} data-tether={i} x1={CX} y1={CY} x2={b.x} y2={b.y} className={`tether tether-${i ? 'codex' : 'claude'}`} style={{ opacity: r2(0.35 + (b.depth + 1) * 0.3) }} />
        ))}
        {PACKETS.map((p, j) => (
          <circle key={j} data-packet r={p.dir === 'out' ? 3.6 : 2.8} cx={first.packets[j].x} cy={first.packets[j].y} style={{ opacity: first.packets[j].opacity }} className={`packet packet-${p.dir}`} />
        ))}
      </g>

      <g className="core" filter="url(#bloom)">
        <circle cx={CX} cy={CY} r="46" className="core-disc" />
        <g className="knot" transform={`translate(${CX} ${CY})`}>
          <path d="M-22 0 C -22 -22, 8 -22, 8 0 S 38 22, 38 0" className="knot-a" />
          <path d="M22 0 C 22 22, -8 22, -8 0 S -38 -22, -38 0" className="knot-b" />
          <circle r="5" className="knot-eye" />
        </g>
        <circle cx={CX} cy={CY} r="58" className="core-pulse" />
        <circle cx={CX} cy={CY} r="58" className="core-pulse core-pulse-late" />
      </g>

      <g>{[0, 1].map((i) => slot('front', i))}</g>
    </svg>
  )
}
