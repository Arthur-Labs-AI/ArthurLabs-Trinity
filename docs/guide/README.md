# Arthur Studio guides (English and Bulgarian)

| Document               | Source          | PDF                               | Screenshots |
| ---------------------- | --------------- | --------------------------------- | ----------- |
| User guide, English    | `guide.en.html` | `Arthur-guide-windows-x64-en.pdf` | `img/en/`   |
| User guide, Bulgarian  | `guide.bg.html` | `Arthur-guide-windows-x64-bg.pdf` | `img/bg/`   |
| macOS user guide, EN   | `macos.en.html` | `Arthur-guide-macos-arm64-en.pdf` | `img/en/`   |
| macOS user guide, BG   | `macos.bg.html` | `Arthur-guide-macos-arm64-bg.pdf` | `img/bg/`   |

```
node docs/guide/make-macos.mjs       # after editing guide.en.html or guide.bg.html
node docs/guide/build.mjs            # every PDF
node docs/guide/build.mjs en         # one of them: en, bg, macos-en or macos-bg
```

The build prints the pages with headless Chrome or Edge (set `CHROME` to use another browser). The layout
and `annotate.js` follow the Sentry guides. `layout.js` packs the chapters into pages, and the colours are the app's own
(`apps/arthur/src/app/styles/tokens.css`); only the numbered circles keep their gold.

- Most screenshots are from the Windows app (a development build of `dev` at 2×) with made-up demo data in a
  separate profile. Account names in paths are replaced with `you`.
- Suggestions, written answers, key and sync states, recording and every phone screen come from the app's
  built-in preview mode with stand-in data. The captions or the chapter text say so for suggestions, answers,
  sync and the phone.
- `img/setup-welcome.png` is the Windows setup program's first page.
- The macOS guides are generated from the Windows ones by `make-macos.mjs`; only installation and the places where
  a Mac differs are rewritten. Those parts come from the code and documentation and have not been run on a Mac.
  Their screenshots are the Windows ones, which the guide says.
