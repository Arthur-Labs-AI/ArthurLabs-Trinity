# Native mobile voice qualification

26 November 2026 · `feature/native-mobile-voice-capture` · implementation `f774114` and iOS permission fix `0282f0d`

## Builds and automated checks

- iOS ARM64 simulator archive built with Tauri and Xcode 27.2. The installed app ran on an iPhone 17 simulator with iOS 27.2.
- Android ARM64 debug APK built with JDK 17, SDK Platform 37.0 for Arthur, SDK Platform 36 and Build-Tools 36.0.0 for Tauri, and NDK 27.1.12297006. The installed app ran on an ARM64 Android 17 emulator at API 37. The initial graphics backend hung during the permission UI exercise. Host rendering booted successfully and supported the native IPC checks.
- Frontend tests and production build passed with `npm --prefix apps/arthur run check` (664 tests). Repository architecture gates passed with `npm run test:architecture` (88 tests).
- Four focused, locked Rust test runs passed 97 tests. They covered voice capture and cleanup, loopback STT, distillation, and database reopen. The live distillation test remained ignored.

## Native device sessions

| Scenario | iOS simulator | Android emulator |
| --- | --- | --- |
| Permission | XCUITest verified denial and the settings action. A fresh OS permission grant on the follow-up build started recording without another tap. | Both real OS denial and grant were exercised in the installed app. The grant started recording without another tap. ADB permission control was also used for the native IPC run. |
| Recording, discard, repeat, foreground loss | Passed in the installed app UI. Backgrounding ended the in-progress recording, and another recording could start. | Passed through Tauri IPC in the installed app. After sending the activity to the background, the native recorder reported interruption and deleted the file. |
| Duration and metering | The UI reached 2:00 and stopped showing Listening. The finalized cache file was 119.868 seconds of 16 kHz mono AAC/M4A. The UI received native time through the typed telemetry response. | The native recorder reached the save-or-discard state at 120,000 ms before any upload. The typed native IPC returned normalized peaks from 0.0000 to 0.4883 with a synthetic 440 Hz emulator microphone input. The inspected clip was 9.152 seconds of 16 kHz mono AAC/M4A. |
| Stop, retry, and cleanup | The test removed its placeholder credential before Stop and reached the missing-key error after native finalization. Cache was empty after the run. | With no default network, Stop offered retry and kept one file. Retry used the same file. Discard removed it. |
| Voice capture persistence and organization | Offline Rust fixtures verified the transcript survived reopening SQLite and retry used the project chosen at Start. Frontend and Rust fixtures covered organization after durable save and organization failure. | Same shared offline coverage. |

No paid inference ran. A physical iPhone was unavailable, and ADB listed only the emulator. Hardware audio routes, calibrated iOS amplitude, live Bulgarian and English transcription and live organization remain unverified. Simulator and emulator device sessions used only qualification profiles and placeholder credentials.

## Implementation evidence

- iOS audio session, route handling, permission and native metering. [VoiceRecorder.swift](../../apps/arthur/src-tauri/gen/apple/Sources/arthur/VoiceRecorder.swift)
- Android permission, lifecycle, duration limit and peak amplitude. [AudioPlugin.kt](../../apps/arthur/src-tauri/gen/android/app/src/main/java/dev/kaloyan/arthur/AudioPlugin.kt)
- Project binding, cancel gate, retry deadline, cache cleanup and persistence. [voice_capture.rs](../../apps/arthur/src-tauri/src/audio/voice_capture.rs)
- Typed telemetry across both platforms and offline UI lifecycle checks. [capture.ts](../../packages/contracts/capture.ts), [runtime-hardening.test.tsx](../../apps/arthur/src/features/mobile/runtime-hardening.test.tsx)

The initial iOS simulator run exposed an encoder setup failure at 64 kb/s and 16 kHz. The shared format remains 16 kHz mono AAC/M4A and iOS now uses the encoder’s supported default bitrate. A separate first-grant run exposed a transient application deactivation during prompt dismissal. The corrected build waits for stable foreground activation and passed the first-grant test.
