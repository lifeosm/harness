import Starfield from '../components/starfield'
import { basePath } from '../site.mjs'

export const metadata = { title: 'Lost in space · harness' }

export default function NotFound() {
  return (
    <main className="lost">
      <Starfield />
      <p className="eyebrow">ERR_SESSION_LOST · 404</p>
      <h1 className="glitch" data-text="404">404</h1>
      <p>This page drifted out of orbit, like a session after its folder was renamed.</p>
      <div className="hero-cta">
        <a className="btn btn-primary" href={`${basePath}/`}><span>Back to the harness</span></a>
      </div>
    </main>
  )
}
