import { downloadLinks, type DownloadProductId } from '@/lib/download-links';
import styles from './DownloadButtons.module.css';

export function DownloadButtons({ product, compact = false, surface = 'dark' }: {
  product: DownloadProductId;
  compact?: boolean;
  surface?: 'dark' | 'light';
}) {
  const links = downloadLinks[product];
  return <div className={styles.group} data-download-links={product} data-compact={compact} data-surface={surface} data-placeholder={links.placeholder}>
    <div className={styles.buttons} role="group" aria-label={`${links.name} download sources`}>
      <a className={`${styles.button} ${styles.drive}`} href={links.googleDrive} target="_blank" rel="noopener noreferrer" aria-label={`${links.name} — Google Drive${links.placeholder ? ' (placeholder link)' : ''}`} title={links.placeholder ? 'Temporary destination — the product folder will be added soon.' : undefined}>
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinejoin="round" aria-hidden="true"><path d="m9 3 6 0 7 12-3 6H5l-3-6L9 3Z"/><path d="m9 3 10 18M15 3 5 21M2 15h20"/></svg>
        Google Drive
      </a>
      <a className={`${styles.button} ${styles.github}`} href={links.githubRelease} target="_blank" rel="noopener noreferrer" aria-label={`${links.name} — GitHub Release${links.placeholder ? ' (placeholder link)' : ''}`} title={links.placeholder ? 'Temporary destination — the product release will be added soon.' : undefined}>
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="M9 19c-4.3 1.3-4.3-2.2-6-2.7M15 22v-3.5c0-1 .1-1.6-.5-2.2 3.1-.3 6.4-1.5 6.4-6.8 0-1.5-.5-2.7-1.4-3.7.1-.4.6-1.8-.2-3.6 0 0-1.2-.4-3.8 1.4a13 13 0 0 0-7 0C5.9 1.8 4.7 2.2 4.7 2.2c-.8 1.8-.3 3.2-.2 3.6C3.6 6.8 3.1 8 3.1 9.5c0 5.3 3.3 6.5 6.4 6.8-.4.5-.5 1.2-.5 2.2V22"/></svg>
        GitHub Release
      </a>
    </div>
    {links.placeholder && !compact && <p className={styles.note}>Temporary links · product downloads will be added soon.</p>}
  </div>;
}
