# Arthur Studio

Arthur Studio is a local-first workspace for capturing thoughts, connecting ideas, and turning project knowledge into a brief you can build from. It runs on macOS and Windows, with companion apps for iOS and Android.

![Arthur Studio Home showing the capture composer and recent ideas](docs/guide/img/en/home.jpg)

## Arthur Studio workspace

- **Capture** text or voice into a project. Arthur saves the original capture first and can distill it into ideas linked to their source passages.
- **Explore** ideas in Connections, inspect the evidence behind a relationship, and follow changes over time in Evolution. Cognitive Graph v2.5 supports local Qwen3 or cloud OpenAI embeddings, depending on the project and build.
- **Review and ask** about your project. Review lets you inspect proposed changes before accepting them. Ask brings relevant project evidence into an answer.
- **Export** a project as a Master Markdown brief for sharing or handing off to another tool.

## Arthur Trinity workspace

On desktop builds with the Nexus integration, switch to **Arthur Trinity** to send a Master Markdown brief to Nexus Nova. Follow the run from submission through the Sentry review, inspect its history, and open the resulting Git workspace. The **Sentry models** page configures provider keys and agent models in the local Sentry app.

## Mobile, sync, and privacy

Use the iOS or Android app to capture text and voice away from your desk and browse Ideas, Connections, and Evolution in read-only views. Pair devices and use **Sync now** to move captures and project data between them.

Arthur stores workspace data in a local SQLite database. Voice capture supports system, local Whisper, and cloud transcription, depending on the platform and configuration. If you enable a cloud feature, Arthur can send the relevant content to the selected provider.

## User guides

| Platform | English | Български |
| --- | --- | --- |
| macOS (Apple Silicon) | [User guide](docs/guide/Arthur-guide-macos-arm64-en.pdf) | [Ръководство](docs/guide/Arthur-guide-macos-arm64-bg.pdf) |
| Windows (x64) | [User guide](docs/guide/Arthur-guide-windows-x64-en.pdf) | [Ръководство](docs/guide/Arthur-guide-windows-x64-bg.pdf) |

## Develop from source

The product app is in [`apps/arthur`](apps/arthur). It uses Tauri v2 and Rust for the native runtime and React with TypeScript for the interface. Use Node.js 22.12 or later and npm.

```bash
git clone https://github.com/Kaloyan3D/A.R.T.H.U.R.git
cd A.R.T.H.U.R
npm run arthur:install
npm run arthur:dev
```

This starts a browser preview with demo data. For the native app, install Rust and the [platform build dependencies](apps/arthur/README.md#native-toolchain), then run:

```bash
cd apps/arthur
npm run tauri -- dev
```

See the app documentation for [voice build dependencies](apps/arthur/README.md#voice-capture), [Android builds](apps/arthur/README.md#android), and [Apple builds](apps/arthur/README.md#apple-builds). Run `npm run arthur:check` from the repository root for the frontend tests, typecheck, and production build. To run the architecture tests, install the root dependencies with `npm ci`, then run `npm run test:architecture`.

Technical details live in [the app developer documentation](apps/arthur/README.md) and [the architecture notes](docs/architecture).
