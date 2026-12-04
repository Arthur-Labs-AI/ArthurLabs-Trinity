import type { ProductId } from './products';

export type DownloadProductId = ProductId | 'suite';

/** Replace each product's URLs here when its actual folder and release are ready.
 * These temporary destinations open the provider, not a fabricated file URL. */
export const downloadLinks: Record<DownloadProductId, {
  name: string;
  googleDrive: string;
  githubRelease: string;
  placeholder: boolean;
}> = {
  studio: {
    name: 'Arthur Studio',
    googleDrive: 'https://drive.google.com/',
    githubRelease: 'https://github.com/Arthur-Labs-AI/ArthurLabs-Trinity/releases',
    placeholder: true,
  },
  nexus: {
    name: 'Nexus',
    googleDrive: 'https://drive.google.com/',
    githubRelease: 'https://github.com/Arthur-Labs-AI/ArthurLabs-Trinity/releases',
    placeholder: true,
  },
  sentry: {
    name: 'Sentry',
    googleDrive: 'https://drive.google.com/',
    githubRelease: 'https://github.com/Arthur-Labs-AI/ArthurLabs-Trinity/releases',
    placeholder: true,
  },
  suite: {
    name: 'Arthur Trinity',
    googleDrive: 'https://drive.google.com/',
    githubRelease: 'https://github.com/Arthur-Labs-AI/ArthurLabs-Trinity/releases',
    placeholder: true,
  },
};
