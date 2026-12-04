import Link from 'next/link';
import type { SentryRelease } from './releases';
import { DownloadButtons } from '../DownloadButtons';
import styles from './chamber.module.css';

export function SentryDownloads(_props: { releases: readonly SentryRelease[] }) {
  return <section className={`${styles.section} ${styles.downloads}`} id="sentry-downloads" tabIndex={-1} aria-labelledby="sentry-download-title">
    <span className={styles.eyebrow}>08 / DOWNLOAD SENTRY</span>
    <div className={styles.editorial}><h2 id="sentry-download-title">Independent review.<br/><em>On your machine.</em></h2><p>Get Sentry independently from Google Drive or GitHub Release. Choose the source you prefer.</p></div>
    <div className={styles.releaseCard}>
      <div><span className={styles.eyebrow}>SENTRY / DOWNLOAD SOURCES</span><h3>Choose your download.</h3><p>Two destinations. The same independent verification workspace.</p><DownloadButtons product="sentry"/></div>
      <div><span className={styles.eyebrow}>FIND THE RIGHT FILES</span><h4>Google Drive</h4><p>Open the download folder for application files.</p><h4>GitHub Release</h4><p>Find release assets, version notes and installation instructions together.</p></div>
    </div>
    <div className={styles.inlineLinks}><Link href="/suite">Explore Sentry within Arthur Trinity ↗</Link></div>
  </section>;
}
