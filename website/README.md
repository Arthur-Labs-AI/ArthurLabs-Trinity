# ArthurLabs Trinity website

The shared product website for **Arthur Trinity**, **Arthur Studio**, **Nexus**, **Sentry**, and **Hardware**. This is a self-contained Next.js App Router application; run the commands below from `website/`. The native applications do not need to be running for website development.

Repository: [Arthur-Labs-AI/ArthurLabs-Trinity](https://github.com/Arthur-Labs-AI/ArthurLabs-Trinity). Instagram: [@arthurlabs.eu](https://www.instagram.com/arthurlabs.eu/).

## Local development

Requires Node.js 20.9+ and npm. The project pins Next.js **16.4.6** and uses React 19, TypeScript, Tailwind CSS, GSAP, and Playwright.

```sh
npm ci
npm run dev
```

Open [localhost:3000](http://localhost:3000). Live reload is enabled. The dev script binds to `0.0.0.0`, so a phone on the same local network can open `http://<computer-LAN-IP>:3000`. Use the computer's current LAN address; `localhost` on a phone refers to the phone itself.

## Pages and branding

| Route | Content |
| --- | --- |
| `/` | Product introduction, preview windows, workflow, application showcases, and hardware overview |
| `/suite` | **Arthur Trinity**: the three applications, workflow, and download-source list |
| `/studio` | Arthur Studio: Infinite Desk, editable sample thoughts, object inspectors, and download sources |
| `/studio/privacy` | Arthur Studio privacy policy |
| `/nexus` | Nexus: Native Core, planned Nova, context compaction, registry, and download sources |
| `/sentry` | Sentry: independent review process, sample reports, and download sources |
| `/hardware` | Hardware research foundation |
| `/studio/concept`, `/nexus/concept`, `/sentry/concept`, `/suite/concept` | Preserved concept/reference experiences |

Arthur Trinity replaces the old **Full Suite** display name; `/suite` remains the route. Product names and descriptions are HTML text. `LogoMark` displays the supplied ArthurLabs, Nexus, Studio, and Sentry symbols independently from that text.

The shared navigation uses each page's palette, including dropdown and mobile menus: warm light Studio, purple Nexus, green Sentry, and graphite/mint Trinity. The footer includes Instagram, GitHub, and the Studio privacy-policy link.

## Download sources and platforms

Every product has **Google Drive** and **GitHub Release** destinations. They appear in product heroes, desktop navigation, Nexus's local navigation, individual download sections, and the Trinity download list.

The live destinations and file availability were checked on **5 December 2026**. Google Drive opens the relevant platform folder; GitHub opens an exact published release page, including its assets and installation notes.

| Application | Windows | macOS (Apple Silicon) | Android |
| --- | --- | --- | --- |
| Arthur Studio | 0.2.0 | 0.2.0 | 0.2.0 ARM64 APK |
| Nexus | 1.0.0-rc.2 | 1.0.0-rc.1 | Not listed |
| Sentry | 2.0.5 | 2.0.4 | Not listed |
| Arthur Trinity setup | 1.0.0 | Not listed | Not listed |

Nexus is labeled as a release candidate. The published Studio Android APK is debug-signed according to its release notes. The site does not relabel signing status or claim to have rebuilt or installed these packages.

### Source differences and missing uploads

- Nexus Windows has RC2 on GitHub and the earlier RC1 installer in Drive; the buttons display a note about this difference.
- Nexus macOS 1.0.0-rc.1 for Apple Silicon is available from both Google Drive and GitHub.
- The Trinity GitHub release contains the all-in-one Windows setup. Its Drive destination is the supplied collection of individual application folders. The UI explains that these are individual downloads, not a Drive mirror of the combined installer.

The files in Drive and GitHub were identified through provider metadata and release listings. Matching version labels are not a claim that two packages are byte-identical.

### Maintain the download map

Edit [`src/lib/download-links.ts`](src/lib/download-links.ts). Each `studio`, `nexus`, `sentry`, and `suite` record contains the product collection/default links and a `platforms` map. Platform entries include a label, architecture, version, Google Drive destination, and GitHub release URL. `prerelease` and `note` preserve relevant release status and source differences. A `null` Drive URL means that installer is unavailable there.

[`DownloadPreferences.tsx`](src/components/DownloadPreferences.tsx) detects an initial supported platform and shares each product's choice across its buttons. All-in-one Trinity setup stays on Windows because no other bundle platform is listed. There is no browser sniffing that fabricates platform support or substitutes another application's download.

[`DownloadButtons.tsx`](src/components/DownloadButtons.tsx) renders visible Windows/macOS platform buttons (plus Android for Studio) and paired source buttons, with compact copies in navigation. Platform selection updates every instance of that product. External links open a new tab with `noopener noreferrer`; missing Drive installers cannot be clicked. Narrow mobile layouts stack the main buttons, while desktop generally keeps them side by side. Colors follow the application and its light/dark surface.

Historical release catalogs and validation utilities are retained under `src/lib/` and the product release modules. They are distinct from the current download map and may describe older artifacts.

## Desktop and mobile behavior

Desktop keeps the GSAP scroll-driven homepage and Trinity workflow, Studio inspections, and Nexus/Sentry demonstrations. Homepage copy, preview canvas, and chapter metadata have separate layout space to keep controls clear of the images. Chapter controls support keyboard navigation.

**Mobile uses a static experience by default**, independently of the operating system's reduced-motion preference. The rules apply at widths up to 900px and on coarse touch devices, including phones in landscape:

- Homepage previews are stacked rather than overlapping in a pinned viewport.
- Studio objects form a readable collection; inspectors open and close instantly and preserve sample editing and focus restoration.
- Trinity presents the workflow as readable sections instead of a long scroll film.
- Nexus and Sentry examples change only when the user selects a step, chapter, or result.
- Scroll animation controllers and Nexus playback timelines are not started.
- CSS animation, transitions, parallax, smooth scrolling, backdrop blur, and the fixed noise overlay are disabled.

Reduced motion also disables desktop playback where applicable. Resizing reinitializes the appropriate experience. Runtime queries live in [`src/lib/motion.ts`](src/lib/motion.ts); shared static layout rules are in [`src/app/mobile.css`](src/app/mobile.css).

Navigation includes visible keyboard focus, a skip link, mobile menu dismissal, and product links. Product screenshots have descriptions, while decorative logo symbols are hidden from assistive technology because the accompanying product names provide their labels.

## Production build and verification

```sh
npm run typecheck
npm run build
```

The configuration exports a static site into `out/`. Serve that export rather than using `next start`:

```sh
python3 artifacts/phase-4b/serve-export.py
```

That helper serves the export at [localhost:3004](http://localhost:3004), including extensionless application routes. In another terminal:

```sh
npx playwright install chromium
PLAYWRIGHT_BASE_URL=http://localhost:3004 npm run test:e2e
```

For checks focused on navigation, platform-specific download destinations, and static mobile layouts:

```sh
PLAYWRIGHT_BASE_URL=http://localhost:3004 npx playwright test \
  tests/download-links.spec.ts tests/header.spec.ts tests/mobile-static.spec.ts
```

Tests also cover desktop scroll state, keyboard interaction, product inspectors, and retained release-validation logic. Run checks appropriate to the files being changed. A passing Chromium run is not evidence of physical-phone performance or Safari/Firefox verification.

Next.js's security upgrade policy is set to `security` in [`next.config.ts`](next.config.ts). For a future security update, run the installed upgrade workflow from this directory and verify its selected target:

```sh
npx next upgrade --agent=security
```

## Source map

| Location | Purpose |
| --- | --- |
| `src/app` | Routes, metadata, global styles, homepage layout, and static mobile rules |
| `src/components/Brand.tsx`, `LogoMark.tsx` | Shared HTML wordmark and supplied product symbols |
| `src/components/Navbar.tsx`, `Footer.tsx` | Route-aware navigation, product menu, social links, and privacy link |
| `src/components/DownloadButtons.tsx`, `DownloadButtons.module.css` | Shared provider buttons, platform selection, and availability notes |
| `src/lib/download-links.ts` | Per-product/platform Google Drive and GitHub Release destinations |
| `src/components/DownloadPreferences.tsx` | Shared platform selection and initial device detection |
| `src/lib/products.ts` | Product descriptions and screenshot metadata |
| `src/lib/motion.ts` | Shared desktop/static media queries |
| `src/components/studio-concept` | Studio page and its sample object collection |
| `src/components/nexus-*` | Nexus product sections, examples, and download presentation |
| `src/components/sentry-*` | Sentry review explanation, report examples, and download presentation |
| `src/components/suite-launch` | Arthur Trinity page and shared product download list |
| `public/images`, `public/fonts` | Product screenshots, supplied logo artwork, and local font assets |
| `tests` | Playwright browser checks and release-data assertions |
| `docs`, `artifacts` | Implementation records, historical reviews, and reproduction helpers |

Historical artifact reports describe the code and verification at their own milestones. They may predate the current branding, static mobile layout, and current download-source UI. Generated screenshots, recordings, test results, and build outputs stay local and are ignored by Git.
