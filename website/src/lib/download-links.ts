import type { ProductId } from './products';

export type DownloadProductId = ProductId | 'suite';
export type DownloadPlatform = 'windows' | 'macos' | 'android';
export type PlatformDownload = {
  label: string;
  architecture: string;
  version: string;
  googleDrive: string | null;
  githubRelease: string;
  prerelease?: boolean;
  note?: string;
};
export type ProductDownloads = {
  name: string;
  /** Product collection and default Windows release, also useful without JS. */
  googleDrive: string;
  githubRelease: string;
  placeholder: false;
  platforms: Partial<Record<DownloadPlatform, PlatformDownload>>;
};

/** Release assets and Drive folder contents checked on 2026-12-05.
 * Link to release pages (including setup notes), not guessed installer URLs.
 * A null Drive destination means that platform's folder has no installer yet. */
export const downloadLinks: Record<DownloadProductId, ProductDownloads> = {
  studio: {
    name: 'Arthur Studio',
    googleDrive: 'https://drive.google.com/drive/folders/14QKqME2g46QR2MM2vsWULaBVBMXl5cHS',
    githubRelease: 'https://github.com/Arthur-Labs-AI/ArthurLabs-Trinity/releases/tag/arthur-v0.2.0-windows',
    placeholder: false,
    platforms: {
      windows: {
        label: 'Windows 11', architecture: 'x64', version: '0.2.0',
        googleDrive: 'https://drive.google.com/drive/folders/1fcOJncDRnljOCHI-0DyQYAvfBvSeytO4',
        githubRelease: 'https://github.com/Arthur-Labs-AI/ArthurLabs-Trinity/releases/tag/arthur-v0.2.0-windows',
      },
      macos: {
        label: 'macOS', architecture: 'Apple Silicon', version: '0.2.0',
        googleDrive: 'https://drive.google.com/drive/folders/1MWWX5FGOWO5Oy6PCatz6DIlJ1GII3P9f',
        githubRelease: 'https://github.com/Arthur-Labs-AI/ArthurLabs-Trinity/releases/tag/arthur-v0.2.0',
      },
      android: {
        label: 'Android', architecture: 'ARM64 APK', version: '0.2.0',
        googleDrive: 'https://drive.google.com/drive/folders/1GMBTYEq12z9Gx4K7rz1SXIZFPJ3md3ZF',
        githubRelease: 'https://github.com/Arthur-Labs-AI/ArthurLabs-Trinity/releases/tag/arthur-v0.2.0',
        note: 'The Android APK is in the GitHub release assets. The published release describes it as debug-signed.',
      },
    },
  },
  nexus: {
    name: 'Nexus',
    googleDrive: 'https://drive.google.com/drive/folders/16AkATAcXG15v-vVVmhDgkV11fVytf6F9',
    githubRelease: 'https://github.com/Arthur-Labs-AI/ArthurLabs-Trinity/releases/tag/nexus-v1.0.0-rc.2-windows',
    placeholder: false,
    platforms: {
      windows: {
        label: 'Windows 11', architecture: 'x64', version: '1.0.0-rc.2', prerelease: true,
        googleDrive: 'https://drive.google.com/drive/folders/1ZN3kubEpE1QWz1L7obYc7AA56mvmx0Ku',
        githubRelease: 'https://github.com/Arthur-Labs-AI/ArthurLabs-Trinity/releases/tag/nexus-v1.0.0-rc.2-windows',
        note: 'GitHub has RC2. Google Drive currently contains the earlier RC1 installer.',
      },
      macos: {
        label: 'macOS 13+', architecture: 'Apple Silicon', version: '1.0.0-rc.1', prerelease: true,
        googleDrive: 'https://drive.google.com/drive/folders/1fFWOH3y2gIXhGG5zNBoRa-Y5UtYFFMbs',
        githubRelease: 'https://github.com/Arthur-Labs-AI/ArthurLabs-Trinity/releases/tag/nexus/v1.0.0-rc.1',
      },
    },
  },
  sentry: {
    name: 'Sentry',
    googleDrive: 'https://drive.google.com/drive/folders/1q2C4PWnMeMjgCNUSZWApIe2Omun4GHG4',
    githubRelease: 'https://github.com/Arthur-Labs-AI/ArthurLabs-Trinity/releases/tag/sentry-v2.0.5-windows',
    placeholder: false,
    platforms: {
      windows: {
        label: 'Windows 11', architecture: 'x64', version: '2.0.5',
        googleDrive: 'https://drive.google.com/drive/folders/1GfKAebPTqel7jnk6FjThhQCoMxdWjyjt',
        githubRelease: 'https://github.com/Arthur-Labs-AI/ArthurLabs-Trinity/releases/tag/sentry-v2.0.5-windows',
      },
      macos: {
        label: 'macOS', architecture: 'Apple Silicon', version: '2.0.4',
        googleDrive: 'https://drive.google.com/drive/folders/1usAUckwCJfqO1zV3uLyny_BVYJ-1yYRh',
        githubRelease: 'https://github.com/Arthur-Labs-AI/ArthurLabs-Trinity/releases/tag/sentry-v2.0.4-macos',
      },
    },
  },
  suite: {
    name: 'Arthur Trinity',
    googleDrive: 'https://drive.google.com/drive/folders/1CACMcPL1C9LaOy_Gr9ZHEQVN2NgMGM7_',
    githubRelease: 'https://github.com/Arthur-Labs-AI/ArthurLabs-Trinity/releases/tag/trinity-v1.0.0-windows',
    placeholder: false,
    platforms: {
      windows: {
        label: 'Windows 11', architecture: 'x64', version: '1.0.0',
        googleDrive: 'https://drive.google.com/drive/folders/1CACMcPL1C9LaOy_Gr9ZHEQVN2NgMGM7_',
        githubRelease: 'https://github.com/Arthur-Labs-AI/ArthurLabs-Trinity/releases/tag/trinity-v1.0.0-windows',
        note: 'GitHub provides the all-in-one Windows setup. Google Drive opens the collection of individual applications.',
      },
    },
  },
};

export function defaultDownloadPlatform(product: DownloadProductId, preferred: DownloadPlatform): DownloadPlatform {
  return downloadLinks[product].platforms[preferred] ? preferred : 'windows';
}
