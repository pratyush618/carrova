import '@fontsource-variable/atkinson-hyperlegible-next';
import '@fontsource-variable/atkinson-hyperlegible-mono';
import '../styles.css';
import { StrictMode, type ReactNode } from 'react';
import { createRoot } from 'react-dom/client';
import { Footer } from '../sections/Footer';
import { Nav } from '../sections/Nav';

export const REPO = 'https://github.com/pratyush618/carrova';

/** The one public contact for privacy and legal questions. */
export const Contact = () => <a href="mailto:hello@byteveda.org">hello@byteveda.org</a>;

/** Mounts one legal page. `updated` changes whenever the meaning of its text does. */
export function mountLegal(title: string, updated: string, body: ReactNode) {
  const root = document.getElementById('root');
  if (!root) return;
  createRoot(root).render(
    <StrictMode>
      <a className="skip" href="#main">
        Skip to content
      </a>
      <Nav />
      <main id="main" className="legal">
        <h1>{title}</h1>
        <p className="fine">Last updated {updated}</p>
        {body}
      </main>
      <Footer />
    </StrictMode>,
  );
}
