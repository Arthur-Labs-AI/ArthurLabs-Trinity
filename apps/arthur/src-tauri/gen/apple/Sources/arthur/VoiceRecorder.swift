import AVFoundation
import Foundation
import OSLog
import UIKit

// These values are shared with src/audio/ios.rs. All session work runs on the main queue.
private enum Phase: Int32 {
    case idle, requestingPermission, starting, recording, ready, interrupted, failed, finalizing
}

private enum Failure: Int32 {
    case none, permission, busy, idle, interrupted, failed
}

private typealias Completion = (Failure, Int32, UInt32, Float) -> Void

private final class VoiceRecorder: NSObject, AVAudioRecorderDelegate {
    static let shared = VoiceRecorder()
    private static let duration: TimeInterval = 120

    private let log = Logger(subsystem: "dev.kaloyan.arthur", category: "VoiceCapture")
    private let session = AVAudioSession.sharedInstance()
    private var phase = Phase.idle
    private var recorder: AVAudioRecorder?
    private var file: URL?
    private var activated = false
    private var inputs = [String]()
    private var afterActivation: (() -> Void)?
    private var activationWork: DispatchWorkItem?
    private var activationTimeout: DispatchWorkItem?
    private var elapsed: UInt32 = 0

    private override init() {
        super.init()
        let notifications = NotificationCenter.default
        notifications.addObserver(self, selector: #selector(willResignActive), name: UIApplication.willResignActiveNotification, object: nil)
        notifications.addObserver(self, selector: #selector(didEnterBackground), name: UIApplication.didEnterBackgroundNotification, object: nil)
        notifications.addObserver(self, selector: #selector(didBecomeActive), name: UIApplication.didBecomeActiveNotification, object: nil)
        notifications.addObserver(self, selector: #selector(interruption(_:)), name: AVAudioSession.interruptionNotification, object: session)
        notifications.addObserver(self, selector: #selector(routeChanged), name: AVAudioSession.routeChangeNotification, object: session)
        notifications.addObserver(self, selector: #selector(mediaReset), name: AVAudioSession.mediaServicesWereResetNotification, object: session)
    }

    var permission: Int32 {
        if #available(iOS 17.0, *) {
            let status = AVAudioApplication.shared.recordPermission
            if status == .granted { return 1 }
            if status == .denied { return 2 }
        } else {
            let status = session.recordPermission
            if status == .granted { return 1 }
            if status == .denied { return 2 }
        }
        return 0
    }

    func start(_ path: String?, reply: @escaping Completion) {
        guard phase != .recording, phase != .ready, phase != .requestingPermission, phase != .starting else {
            reply(.busy, 0, 0, 0)
            return
        }
        elapsed = 0
        phase = .starting
        guard UIApplication.shared.applicationState == .active else {
            phase = .interrupted
            reply(.interrupted, 0, 0, 0)
            return
        }
        guard let path, let url = cacheFile(path) else {
            log.error("Recorder rejected a path outside the app cache")
            phase = .failed
            reply(.failed, 0, 0, 0)
            return
        }
        if permission == 1 {
            begin(url, reply: reply)
        } else if permission == 2 {
            phase = .idle
            reply(.permission, 0, 0, 0)
        } else {
            phase = .requestingPermission
            requestPermission { granted in
                DispatchQueue.main.async {
                    guard self.phase == .requestingPermission else {
                        reply(.interrupted, 0, 0, 0)
                        return
                    }
                    guard granted else {
                        self.phase = .idle
                        reply(.permission, 0, 0, 0)
                        return
                    }
                    self.waitForPermissionSheetToClose(url, reply: reply)
                }
            }
        }
    }

    private func waitForPermissionSheetToClose(_ url: URL, reply: @escaping Completion) {
        afterActivation = {
            guard self.phase == .requestingPermission else {
                reply(.interrupted, 0, 0, 0)
                return
            }
            self.begin(url, reply: reply)
        }
        let timeout = DispatchWorkItem { [weak self] in
            self?.reset(.interrupted, delete: true)
        }
        activationTimeout = timeout
        DispatchQueue.main.asyncAfter(deadline: .now() + 2, execute: timeout)
        scheduleActivation()
    }

    private func scheduleActivation() {
        guard afterActivation != nil, UIApplication.shared.applicationState == .active else { return }
        activationWork?.cancel()
        let work = DispatchWorkItem { [weak self] in
            guard UIApplication.shared.applicationState == .active else { return }
            self?.flushActivation()
        }
        activationWork = work
        // UIKit can briefly reactivate the app before the system permission sheet has finished dismissing.
        DispatchQueue.main.asyncAfter(deadline: .now() + .milliseconds(300), execute: work)
    }

    private func requestPermission(_ completion: @escaping (Bool) -> Void) {
        if #available(iOS 17.0, *) {
            AVAudioApplication.requestRecordPermission(completionHandler: completion)
        } else {
            session.requestRecordPermission(completion)
        }
    }

    private func cacheFile(_ path: String) -> URL? {
        guard let cache = FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask).first else { return nil }
        let file = URL(fileURLWithPath: path).standardizedFileURL
        // The file does not exist yet. Resolve its existing parent to check the actual destination.
        let directory = file.deletingLastPathComponent().resolvingSymlinksInPath()
        let url = directory.appendingPathComponent(file.lastPathComponent)
        let root = cache.standardizedFileURL.resolvingSymlinksInPath()
        return url.path.hasPrefix(root.path + "/") ? url : nil
    }

    private func begin(_ url: URL, reply: Completion) {
        guard UIApplication.shared.applicationState == .active else {
            phase = .interrupted
            reply(.interrupted, 0, 0, 0)
            return
        }
        phase = .starting
        file = url
        do {
            try session.setCategory(.record, mode: .default)
            try session.setActive(true)
            activated = true
            let audio = try AVAudioRecorder(url: url, settings: [
                AVFormatIDKey: kAudioFormatMPEG4AAC,
                AVSampleRateKey: 16_000,
                AVNumberOfChannelsKey: 1,
            ])
            recorder = audio
            audio.delegate = self
            audio.isMeteringEnabled = true
            guard audio.prepareToRecord() else {
                log.error("AVAudioRecorder could not prepare the recording")
                reset(.failed, delete: true)
                reply(.failed, 0, 0, 0)
                return
            }
            guard audio.record(forDuration: Self.duration) else {
                log.error("AVAudioRecorder did not start recording")
                reset(.failed, delete: true)
                reply(.failed, 0, 0, 0)
                return
            }
            inputs = inputIDs()
            phase = .recording
            reply(.none, 0, 0, 0)
        } catch {
            let failure = error as NSError
            log.error("Could not initialize AVFoundation recording (domain \(failure.domain, privacy: .public), code \(failure.code))")
            reset(.failed, delete: true)
            reply(.failed, 0, 0, 0)
        }
    }

    func stop() -> Failure {
        switch phase {
        case .recording, .ready:
            reset(.idle, delete: false)
            return .none
        case .interrupted:
            phase = .idle
            return .interrupted
        case .failed:
            phase = .idle
            return .failed
        default:
            return .idle
        }
    }

    func cancel() {
        reset(.idle, delete: true)
    }

    func status() -> (Int32, UInt32, Float) {
        guard phase == .recording, let audio = recorder else { return (phase.rawValue, elapsed, 0) }
        // A stopped recorder can precede its delegate callback. Do not display Listening in that gap.
        guard audio.isRecording else { return (Phase.finalizing.rawValue, elapsed, 0) }
        elapsed = UInt32(max(0, min(audio.currentTime, Self.duration)) * 1000)
        audio.updateMeters()
        let peak = min(0, max(-160, audio.peakPower(forChannel: 0)))
        return (phase.rawValue, elapsed, powf(10, peak / 20))
    }

    private func closeRecorder() {
        recorder?.delegate = nil
        recorder?.stop()
        recorder = nil
        if activated {
            try? session.setActive(false, options: .notifyOthersOnDeactivation)
            activated = false
        }
    }

    private func reset(_ next: Phase, delete: Bool) {
        phase = next
        closeRecorder()
        if delete, let file { try? FileManager.default.removeItem(at: file) }
        file = nil
        flushActivation()
    }

    private func inputIDs() -> [String] { session.currentRoute.inputs.map(\.uid) }

    private func flushActivation() {
        activationWork?.cancel()
        activationWork = nil
        activationTimeout?.cancel()
        activationTimeout = nil
        let resume = afterActivation
        afterActivation = nil
        resume?()
    }

    @objc private func didBecomeActive() { scheduleActivation() }

    @objc private func willResignActive() {
        activationWork?.cancel()
        activationWork = nil
        interruptRecording()
    }

    private func interruptRecording() {
        if phase == .recording || phase == .ready { reset(.interrupted, delete: true) }
    }

    @objc private func didEnterBackground() {
        if phase == .requestingPermission || phase == .starting {
            reset(.interrupted, delete: true)
        }
    }

    @objc private func interruption(_ notification: Notification) {
        let type = notification.userInfo?[AVAudioSessionInterruptionTypeKey] as? UInt
        guard type == AVAudioSession.InterruptionType.began.rawValue else { return }
        DispatchQueue.main.async { self.interruptRecording() }
    }

    @objc private func routeChanged() {
        DispatchQueue.main.async {
            if self.phase == .recording, self.inputIDs() != self.inputs {
                self.reset(.interrupted, delete: true)
            }
        }
    }

    @objc private func mediaReset() {
        DispatchQueue.main.async {
            if self.phase == .recording { self.reset(.failed, delete: true) }
        }
    }

    func audioRecorderDidFinishRecording(_ audio: AVAudioRecorder, successfully flag: Bool) {
        guard recorder === audio, phase == .recording else { return }
        if flag {
            elapsed = UInt32(Self.duration * 1000)
            phase = .ready
            closeRecorder()
        } else {
            reset(.failed, delete: true)
        }
    }

    func audioRecorderEncodeErrorDidOccur(_ audio: AVAudioRecorder, error: Error?) {
        guard recorder === audio, phase == .recording else { return }
        reset(.failed, delete: true)
    }
}

@_cdecl("arthur_ios_audio")
func arthurIosAudio(
    _ command: Int32,
    _ path: UnsafePointer<CChar>?,
    _ context: UInt,
    _ completion: @escaping @convention(c) (UInt, Int32, Int32, UInt32, Float) -> Void
) {
    let copied = path.map { String(cString: $0) }
    DispatchQueue.main.async {
        let recorder = VoiceRecorder.shared
        let reply: Completion = { failure, value, elapsed, level in
            completion(context, failure.rawValue, value, elapsed, level)
        }
        switch command {
        case 0:
            recorder.start(copied, reply: reply)
        case 1:
            reply(recorder.stop(), 0, 0, 0)
        case 2:
            recorder.cancel()
            reply(.none, 0, 0, 0)
        case 3:
            reply(.none, recorder.permission, 0, 0)
        case 4:
            guard let url = URL(string: UIApplication.openSettingsURLString) else {
                reply(.failed, 0, 0, 0)
                return
            }
            UIApplication.shared.open(url) { opened in reply(opened ? .none : .failed, 0, 0, 0) }
        case 5:
            let (phase, elapsed, level) = recorder.status()
            reply(.none, phase, elapsed, level)
        default:
            reply(.failed, 0, 0, 0)
        }
    }
}
