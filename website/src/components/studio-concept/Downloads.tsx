import Link from 'next/link';
import type { Artifact } from '@/lib/release-types';
import { DownloadButtons } from '../DownloadButtons';
import styles from './studio.module.css';

export function StudioDownloads(_props: { catalog?: readonly Artifact[] }) {
  return <section id="studio-downloads" className={styles.downloads} aria-labelledby="studio-download-title">
    <div><span className={styles.kicker}>DOWNLOAD ARTHUR STUDIO</span><h2 id="studio-download-title" tabIndex={-1}>Make room<br/><em>for your ideas.</em></h2><p>Get Arthur Studio independently. Choose Google Drive for the download folder or GitHub Release for release files and notes.</p></div>
    <div className={styles.downloadPanel}>
      <span className={styles.availability}>TWO WAYS TO DOWNLOAD</span>
      <h3>Your ideas. Your workspace.</h3>
      <p>Arthur Studio 0.2.0 is available for Windows, macOS on Apple Silicon, and Android ARM64. Choose your platform and download source.</p>
      <DownloadButtons product="studio" surface="light"/>
      <Link className={styles.suiteDownload} href="/suite">Explore Studio within Arthur Trinity <span aria-hidden="true">↗</span></Link>
    </div>
  </section>;
}
