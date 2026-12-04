import { DownloadButtons } from '../DownloadButtons';
import type { PackageId } from './releases';
import styles from './launch.module.css';

export function DownloadOption({ id, name }: { id: PackageId; name: string }) {
  return <div className={styles.releaseRow}>
    <div><strong>{name}</strong><span>Choose your download source</span></div>
    <DownloadButtons product={id}/>
  </div>;
}
