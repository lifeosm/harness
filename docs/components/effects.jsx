'use client'

import { useEffect } from 'react'
import { useReducedMotion } from './motion'

const GLYPHS = '!<>-_\\/[]{}—=+*^?#01ABCDEFXZ'

// Decodes the text of an element from noise, left to right. The element is
// laid over a transparent copy of the text, so its noise never moves the page.
// Returns a function that stops it and puts the real text back.
function scramble(el) {
  const target = el.dataset.text || el.textContent
  el.dataset.text = target
  let frame = 0, raf = 0
  const total = Math.max(18, target.length * 1.6)
  const tick = () => {
    const done = Math.floor((frame / total) * target.length)
    let out = ''
    for (let i = 0; i < target.length; i++) {
      const ch = target[i]
      if (i < done || ch === ' ') out += ch
      else out += GLYPHS[(Math.random() * GLYPHS.length) | 0]
    }
    el.textContent = out
    if (frame++ < total) raf = requestAnimationFrame(tick)
    else el.textContent = target
  }
  tick()
  return () => {
    cancelAnimationFrame(raf)
    el.textContent = target
  }
}

// The page-wide motion: elements that rise into view, headings that decode,
// the scroll progress beam, the glow that follows the pointer, the tilt of
// cards, and CSS animations paused while their part of the page is off screen.
export default function Effects() {
  const still = useReducedMotion()

  useEffect(() => {
    const doc = document.documentElement
    // set before paint by the inline script of the layout, which takes it back
    // unless this flag tells it the bundle is running
    window.__harnessEffects = true
    doc.classList.add('js')
    const decoding = new Set()

    const seen = new IntersectionObserver((entries) => {
      for (const e of entries) {
        if (!e.isIntersecting) continue
        const el = e.target
        el.classList.add('in')
        if (!still && el.hasAttribute('data-scramble')) decoding.add(scramble(el))
        seen.unobserve(el)
      }
    }, { rootMargin: '0px 0px -12% 0px', threshold: 0.12 })
    document.querySelectorAll('[data-reveal]:not(.in), [data-scramble]:not(.in)').forEach((el) => seen.observe(el))

    const idle = new IntersectionObserver((entries) => {
      for (const e of entries) e.target.classList.toggle('idle', !e.isIntersecting)
    }, { rootMargin: '120px 0px' })
    document.querySelectorAll('[data-idle]').forEach((el) => idle.observe(el))

    const progress = document.querySelector('.progress')
    const glow = document.querySelector('.glow')
    let ticking = false
    const onScroll = () => {
      if (ticking) return
      ticking = true
      requestAnimationFrame(() => {
        const max = doc.scrollHeight - window.innerHeight
        progress?.style.setProperty('--progress', max > 0 ? (window.scrollY / max).toFixed(4) : '0')
        ticking = false
      })
    }
    const onPointer = (e) => {
      glow?.style.setProperty('--mx', `${e.clientX}px`)
      glow?.style.setProperty('--my', `${e.clientY}px`)
    }
    onScroll()
    window.addEventListener('scroll', onScroll, { passive: true })
    if (!still) window.addEventListener('pointermove', onPointer, { passive: true })

    const tilts = [...document.querySelectorAll('[data-tilt]')]
    const onTilt = (e) => {
      const el = e.currentTarget
      const r = el.getBoundingClientRect()
      const x = (e.clientX - r.left) / r.width - 0.5
      const y = (e.clientY - r.top) / r.height - 0.5
      el.style.setProperty('--rx', `${(-y * 10).toFixed(2)}deg`)
      el.style.setProperty('--ry', `${(x * 14).toFixed(2)}deg`)
      el.style.setProperty('--gx', `${((x + 0.5) * 100).toFixed(1)}%`)
      el.style.setProperty('--gy', `${((y + 0.5) * 100).toFixed(1)}%`)
    }
    const onLeave = (e) => {
      e.currentTarget.style.setProperty('--rx', '0deg')
      e.currentTarget.style.setProperty('--ry', '0deg')
    }
    if (!still) {
      for (const el of tilts) {
        el.addEventListener('pointermove', onTilt)
        el.addEventListener('pointerleave', onLeave)
      }
    }

    return () => {
      seen.disconnect()
      idle.disconnect()
      for (const stop of decoding) stop()
      window.removeEventListener('scroll', onScroll)
      window.removeEventListener('pointermove', onPointer)
      for (const el of tilts) {
        el.removeEventListener('pointermove', onTilt)
        el.removeEventListener('pointerleave', onLeave)
        el.style.removeProperty('--rx')
        el.style.removeProperty('--ry')
      }
    }
  }, [still])

  return null
}
