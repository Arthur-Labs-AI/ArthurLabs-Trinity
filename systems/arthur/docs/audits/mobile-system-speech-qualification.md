# System speech recognition qualification

## Android

**English passed offline.** The Android 17 API 37 ARM64 emulator routes `createOnDeviceSpeechRecognizer` to Google's `com.google.android.as` Android System Intelligence speech recognition service (`AiAiSpeechRecognitionService`). A standalone API probe requested the `en-US` pack with `triggerModelDownload`. The Android prompt showed 62.06 MB. After confirmation, the download callback succeeded and `getInstalledOnDeviceLanguages()` returned `[en-US]`.

With airplane mode on, Wi-Fi and mobile data off, and no active default network, the same recognizer read a regular file descriptor carrying 16 kHz mono signed PCM. It emitted a segment with “Arthur Studio records a new idea for the competition” and then `onEndOfSegmentedSession()`. Arthur's installed APK passed the full path with the same phrase injected into the emulator microphone. The native recorder captured AAC/M4A, Rust converted it to PCM, and the selected System mode returned and saved the expected voice capture in **0.42 seconds** from Stop. Reading the saved capture by ID succeeded and the recording cache was empty. [Android API contract](https://developer.android.com/reference/android/speech/RecognizerIntent#EXTRA_AUDIO_SOURCE) · [Arthur Android bridge](../../apps/arthur/src-tauri/gen/android/app/src/main/java/dev/kaloyan/arthur/SystemSpeech.kt)

**Bulgarian was unavailable on the tested recognizer.** Its `bg-BG` query returned no Bulgarian locale in its installed, pending or downloadable lists. Arthur reported `unsupported_language`. A handset can have a different OEM recognition service, so use its actual list and an offline trial to qualify Bulgarian. [Android recognition support API](https://developer.android.com/reference/android/speech/RecognitionSupport)

## iOS

**The iPhone 17 simulator's English model failed to initialize.** In Arthur, Apple Speech reported `kAFAssistantErrorDomain/1101` after authorization. Apple documents 1101 as an invalidated connection to the speech process. The same run's `localspeechrecognition` log shows the cause in this environment. The daemon failed to open the Siri Understanding model's `AssetData/mini.json` and returned no recognizer. The referenced file was absent from the simulator filesystem. [Apple error reference](https://developer.apple.com/documentation/speech/sfspeechrecognitiontask/error) · [Arthur Swift bridge](../../apps/arthur/src-tauri/gen/apple/Sources/arthur/SystemSpeech.swift)

A standalone probe used only `SFSpeechURLRecognitionRequest` with `requiresOnDeviceRecognition = true`. It reproduced `kLSRErrorDomain/300` (recognizer initialization failure) with the same missing model path for both 16 kHz mono AAC-LC/M4A and an equivalent 16-bit PCM WAV. AVFoundation decoded 58,245 frames from each file. The M4A matches Arthur's native recorder settings. `supportsOnDeviceRecognition` and `isAvailable` both returned true for `en-US`, while the legacy recognition service still failed to load its model. English Dictation was enabled in simulator Settings. Apple's public Dictation asset inventory listed English and returned no installation request. The legacy model file remained absent. A Dictation task hint reproduced the same error. Neither the legacy locale list nor Dictation asset inventory supported `bg-BG` on this simulator. [Arthur native iOS recorder](../../apps/arthur/src-tauri/gen/apple/Sources/arthur/VoiceRecorder.swift)

The standalone reproduction isolates the observed error to Apple Speech provisioning in the tested simulator. A second simulator runtime failed its initial data migration and yielded no recognition result. Physical qualification is still required. Neither physical device was accessible during this run. No new engine, production code change, or paid inference was used.

## Physical-device qualification

### iPhone

1. Connect and unlock the iPhone, trust the Mac, and enable **Settings → Privacy & Security → Developer Mode** when prompted for a development build. Verify that `xcrun devicectl list devices` shows it connected.
2. Install the signed Arthur Studio MVP build via TestFlight or use a development signing team that provisions this iPhone. From `apps/arthur`, build and install a bundled development build so the app can run without a development server.

   ```bash
   APPLE_DEVELOPMENT_TEAM="$ARTHUR_APPLE_TEAM_ID" npm run tauri -- ios build --debug --target aarch64 --export-method debugging
   xcrun devicectl device install app --device "$ARTHUR_IOS_UDID" \
     "src-tauri/gen/apple/build/arthur_iOS.xcarchive/Products/Applications/Arthur Studio.app"
   ```

3. While connected to Wi-Fi, check **Settings → General → Keyboard**, add the **English (US)** keyboard if needed and turn on **Enable Dictation**. In Notes, select English (US) and check that the keyboard can dictate a sentence. This is a device setup check for the English speech assets.
4. In Arthur, set the app language to **English** and choose **System** in **Settings → AI & Voice**. Record and stop once while online to grant both **Microphone** and **Speech Recognition** when prompted. If permission was denied, enable the permissions under **Settings → Privacy & Security** and start a fresh recording. If the first attempt fails while the system provisions assets, allow provisioning while on Wi-Fi and retry.
5. Enable airplane mode and verify Wi-Fi is off. Record “Arthur Studio records a new idea for the competition,” tap **Stop and save**, and verify that the new voice capture contains the phrase. Relaunch Arthur and check that the capture is still visible. Record the iPhone model, iOS build, and Stop-to-save time. If it fails, collect the device logs from Console for `Arthur Studio` and `localspeechrecognition`, including any `kAFAssistantErrorDomain` or `kLSRErrorDomain` event. [Apple Dictation setup](https://support.apple.com/en-gb/guide/iphone/iph2c0651d2/ios)

### Android handset

1. Use Android 13/API 33 or later with an on-device recognizer. For a Pixel, connect to Wi-Fi and go to **Settings → Accessibility → Live Caption → Languages & translation**. Download **English (United States)** if it is offered and missing. Other manufacturers may expose their offline pack under voice input settings. Verify Arthur actually reports readiness, since the pack must belong to the device's on-device recognizer. [Google language pack setup](https://support.google.com/accessibility/answer/9350862?hl=en)
2. Enable USB debugging, connect the handset, and authorize the Mac. From `apps/arthur`, with the repo's Android toolchain configured, build and install the bundled debug APK.

   ```bash
   scripts/android-build.sh --debug --target aarch64 --apk
   adb -d install -r src-tauri/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk
   ```

3. Choose **English** and **System** in Arthur, grant **Microphone**, and confirm **AI & Voice** reports on-device recognition ready. Turn on airplane mode and turn Wi-Fi off. Repeat the same phrase and verify that the voice capture persists after relaunch. Record the handset, Android build, recognizer, and Stop-to-save time. For Bulgarian, change the app language to **Български** and repeat only if the recognizer reports readiness. If the engine reports unsupported, record that result for this handset.
