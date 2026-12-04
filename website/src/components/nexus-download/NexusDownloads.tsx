import Link from 'next/link';
import type { NexusRelease } from './releases';
import { DownloadButtons } from '../DownloadButtons';
import styles from './downloads.module.css';

export function NexusDownloads(_props: { releases: readonly NexusRelease[] }) {
 return <section id="nexus-downloads" tabIndex={-1} className={styles.downloads} aria-labelledby="nexus-download-title" data-nexus-downloads>
  <div className={styles.heading}>
   <div><span className={styles.eyebrow}>DOWNLOAD NEXUS</span><h2 id="nexus-download-title">The engine.<br/><em>On your terms.</em></h2><p>Your independent desktop and command-line workspace. Choose Google Drive or GitHub Release for your download.</p></div>
   <div className={styles.availability}><span>TWO WAYS TO DOWNLOAD</span><strong>Choose your source.</strong><p>Windows and macOS releases are published. Select your platform below.</p></div>
  </div>
  <div className={styles.releaseArea}><DownloadButtons product="nexus"/></div>
  <div className={styles.installation}>
   <div><h3>Google Drive or GitHub.</h3><p>Use Google Drive for the application folder, or GitHub Release for versioned assets and release notes. Read the selected release’s platform and installation requirements before installing.</p></div>
   <div><h3>Independent. Connected.</h3><p>Nexus is available independently from Arthur Studio and Sentry.</p><Link href="/suite">Explore Nexus within Arthur Trinity ↗</Link></div>
  </div>
 </section>;
}
export function NexusDownloadNav(){return <nav className={styles.localNav} aria-label="Nexus concept navigation"><a href="#nexus-concept-title" className={styles.wordmark}>NEXUS <span>Independent desktop / CLI</span></a><div><a href="#inside-engine" className={styles.explore}>Explore the Engine</a><DownloadButtons product="nexus" compact/></div></nav>;}
