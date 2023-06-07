'use client'

import { useEffect, useRef } from 'react'
import { useReducedMotion } from './motion'

// A field of stars flying towards the viewer. Scrolling pushes it into warp,
// the pointer tilts it, and now and then a comet crosses. With reduced motion
// it draws one still frame.
export default function Starfield() {
  const ref = useRef(null)
  const still = useReducedMotion()

  useEffect(() => {
    const canvas = ref.current
    const ctx = canvas.getContext('2d')
    const palette = ['#ffffff', '#bfefff', '#ffd6f6', '#d9d2ff', '#9ff8ff']
    let w = 0, h = 0, dpr = 1, stars = [], comets = [], raf = 0
    let speed = 0.6, boost = 0, lastY = window.scrollY
    const tilt = { x: 0, y: 0, tx: 0, ty: 0 }

    const spawn = (s = {}) => {
      s.x = (Math.random() - 0.5) * 2
      s.y = (Math.random() - 0.5) * 2
      s.z = Math.random() * 0.9 + 0.1
      s.pz = s.z
      s.c = palette[(Math.random() * palette.length) | 0]
      s.t = Math.random() * Math.PI * 2
      return s
    }

    // A new sky only when the width changes: mobile browsers resize the
    // height while their address bar collapses during a scroll.
    const resize = () => {
      const width = canvas.clientWidth
      const fresh = width !== w
      dpr = Math.min(window.devicePixelRatio || 1, 1.5)
      w = width
      h = canvas.clientHeight
      canvas.width = w * dpr
      canvas.height = h * dpr
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0)
      ctx.lineCap = 'round'
      if (fresh || !stars.length) {
        const count = Math.round(Math.min(900, (w * h) / 1900))
        stars = Array.from({ length: count }, () => spawn())
      }
      ctx.fillStyle = '#04020c'
      ctx.fillRect(0, 0, w, h)
    }

    const frame = () => {
      const y = window.scrollY
      boost = Math.min(boost + Math.abs(y - lastY) * 0.0009, 0.05)
      lastY = y
      boost *= 0.94
      tilt.x += (tilt.tx - tilt.x) * 0.04
      tilt.y += (tilt.ty - tilt.y) * 0.04
      const v = (0.0009 + boost) * speed

      ctx.fillStyle = 'rgba(4, 2, 12, 0.34)'
      ctx.fillRect(0, 0, w, h)
      const cx = w / 2 + tilt.x * 60
      const cy = h / 2 + tilt.y * 40
      const scale = Math.max(w, h) * 0.5

      for (const s of stars) {
        s.pz = s.z
        if (!still) s.z -= v
        if (s.z <= 0.02) {
          spawn(s)
          s.z = s.pz = 1
          continue
        }
        const x = cx + (s.x / s.z) * scale
        const yy = cy + (s.y / s.z) * scale
        if (x < -40 || x > w + 40 || yy < -40 || yy > h + 40) {
          spawn(s)
          s.z = s.pz = 1
          continue
        }
        const px = cx + (s.x / s.pz) * scale
        const py = cy + (s.y / s.pz) * scale
        const near = 1 - s.z
        s.t += 0.03
        const a = Math.min(1, near * 1.4) * (0.75 + Math.sin(s.t) * 0.25)
        ctx.strokeStyle = s.c
        ctx.globalAlpha = a
        ctx.lineWidth = near * 2.2 + 0.25
        ctx.beginPath()
        ctx.moveTo(px, py)
        ctx.lineTo(x + 0.1, yy + 0.1)
        ctx.stroke()
      }

      if (!still && Math.random() < 0.004 && comets.length < 2) {
        const fromLeft = Math.random() < 0.5
        comets.push({ x: fromLeft ? -50 : w + 50, y: Math.random() * h * 0.6, vx: (fromLeft ? 1 : -1) * (7 + Math.random() * 5), vy: 2 + Math.random() * 2, life: 1 })
      }
      comets = comets.filter((c) => c.life > 0 && c.x > -100 && c.x < w + 100)
      for (const c of comets) {
        c.x += c.vx
        c.y += c.vy
        c.life -= 0.008
        const g = ctx.createLinearGradient(c.x, c.y, c.x - c.vx * 14, c.y - c.vy * 14)
        g.addColorStop(0, 'rgba(255,255,255,0.95)')
        g.addColorStop(0.3, 'rgba(255,43,214,0.5)')
        g.addColorStop(1, 'rgba(0,240,255,0)')
        ctx.globalAlpha = c.life
        ctx.strokeStyle = g
        ctx.lineWidth = 2
        ctx.beginPath()
        ctx.moveTo(c.x, c.y)
        ctx.lineTo(c.x - c.vx * 14, c.y - c.vy * 14)
        ctx.stroke()
      }
      ctx.globalAlpha = 1
      if (!still) raf = requestAnimationFrame(frame)
    }

    const onPointer = (e) => {
      tilt.tx = (e.clientX / window.innerWidth - 0.5) * -2
      tilt.ty = (e.clientY / window.innerHeight - 0.5) * -2
    }
    const onVisibility = () => {
      cancelAnimationFrame(raf)
      if (!document.hidden && !still) raf = requestAnimationFrame(frame)
    }

    const paintStill = () => {
      ctx.fillStyle = '#04020c'
      ctx.fillRect(0, 0, w, h)
      frame()
    }
    let pending = 0
    const onResize = () => {
      clearTimeout(pending)
      pending = setTimeout(() => {
        resize()
        if (still) paintStill()
      }, 120)
    }

    resize()
    if (still) paintStill()
    else raf = requestAnimationFrame(frame)
    window.addEventListener('resize', onResize)
    window.addEventListener('pointermove', onPointer, { passive: true })
    document.addEventListener('visibilitychange', onVisibility)
    return () => {
      cancelAnimationFrame(raf)
      clearTimeout(pending)
      window.removeEventListener('resize', onResize)
      window.removeEventListener('pointermove', onPointer)
      document.removeEventListener('visibilitychange', onVisibility)
    }
  }, [still])

  return <canvas ref={ref} className="starfield" aria-hidden="true" />
}
