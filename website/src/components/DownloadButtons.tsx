'use client';
import { downloadLinks, type DownloadPlatform, type DownloadProductId } from '@/lib/download-links';
import { useId } from 'react';
import { useDownloadPlatform } from './DownloadPreferences';
import styles from './DownloadButtons.module.css';

export function DownloadButtons({ product, compact = false, surface = 'dark' }: {
  product: DownloadProductId;
  compact?: boolean;
  surface?: 'dark' | 'light';
}) {
  const links = downloadLinks[product];
  const { platform, select } = useDownloadPlatform(product);
  const release = links.platforms[platform]!;
  const platforms = Object.keys(links.platforms) as DownloadPlatform[];
  const id = useId();
  const description = `${release.label} · ${release.architecture} · ${release.version}${release.prerelease ? ' · Release candidate' : ''}`;
  return <div className={styles.group} data-download-links={product} data-compact={compact} data-surface={surface} data-placeholder={links.placeholder} data-platform={platform}>
    {!compact && platforms.length > 1 && <div className={styles.platforms} role="group" aria-label={`${links.name} download platform`}>
      {platforms.map(key => <button key={key} type="button" className={styles.platformChoice} aria-pressed={platform === key} onClick={() => select(key)}>
        {key === 'windows' ? 'Windows' : key === 'macos' ? 'macOS' : 'Android'}
      </button>)}
    </div>}
    <div className={styles.buttons} role="group" aria-label={`${links.name} download sources`}>
      <a className={`${styles.button} ${styles.drive}`} href={release.googleDrive ?? undefined} aria-disabled={!release.googleDrive} tabIndex={release.googleDrive ? undefined : -1} aria-describedby={!compact ? id : undefined} target="_blank" rel="noopener noreferrer" aria-label={`${links.name} — Google Drive — ${release.label}${!release.googleDrive ? ' (not available yet)' : ''}`} title={release.googleDrive ? description : release.note}>
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinejoin="round" aria-hidden="true"><path d="m9 3 6 0 7 12-3 6H5l-3-6L9 3Z"/><path d="m9 3 10 18M15 3 5 21M2 15h20"/></svg>
        Google Drive
      </a>
      <a className={`${styles.button} ${styles.github}`} href={release.githubRelease} aria-describedby={!compact ? id : undefined} target="_blank" rel="noopener noreferrer" aria-label={`${links.name} — GitHub Release — ${release.label}`} title={description}>
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="M9 19c-4.3 1.3-4.3-2.2-6-2.7M15 22v-3.5c0-1 .1-1.6-.5-2.2 3.1-.3 6.4-1.5 6.4-6.8 0-1.5-.5-2.7-1.4-3.7.1-.4.6-1.8-.2-3.6 0 0-1.2-.4-3.8 1.4a13 13 0 0 0-7 0C5.9 1.8 4.7 2.2 4.7 2.2c-.8 1.8-.3 3.2-.2 3.6C3.6 6.8 3.1 8 3.1 9.5c0 5.3 3.3 6.5 6.4 6.8-.4.5-.5 1.2-.5 2.2V22"/></svg>
        GitHub Release
      </a>
    </div>
    {!compact && <div id={id} className={styles.details}><p className={styles.note}>{description}</p>{release.note && <p className={styles.note}>{release.note}</p>}</div>}
  </div>;
}
