import Foundation
import Speech

private enum SpeechResult: Int32 {
    case ready, unavailable, unsupportedLanguage, permissionDenied, failed
}

private func recognizerFor(_ locale: String) -> Result<SFSpeechRecognizer, SpeechFailure> {
    let auth = SFSpeechRecognizer.authorizationStatus()
    guard auth != .denied, auth != .restricted else { return .failure(.permissionDenied) }
    guard let recognizer = SFSpeechRecognizer(locale: Locale(identifier: locale)),
          recognizer.supportsOnDeviceRecognition else { return .failure(.unsupportedLanguage) }
    guard recognizer.isAvailable else { return .failure(.unavailable) }
    return .success(recognizer)
}

private enum SpeechFailure: Error {
    case unavailable, unsupportedLanguage, permissionDenied

    var result: SpeechResult {
        switch self {
        case .unavailable: return .unavailable
        case .unsupportedLanguage: return .unsupportedLanguage
        case .permissionDenied: return .permissionDenied
        }
    }
}

private final class SystemSpeechRun {
    private let recognizer: SFSpeechRecognizer
    private var task: SFSpeechRecognitionTask?
    private var completion: ((SpeechResult, String) -> Void)?
    private var timeout: DispatchWorkItem?

    init(recognizer: SFSpeechRecognizer, completion: @escaping (SpeechResult, String) -> Void) {
        self.recognizer = recognizer
        self.completion = completion
    }

    func start(_ audio: URL) {
        guard recognizer.supportsOnDeviceRecognition else {
            finish(.unsupportedLanguage)
            return
        }
        let request = SFSpeechURLRecognitionRequest(url: audio)
        request.requiresOnDeviceRecognition = true
        request.shouldReportPartialResults = false
        let work = DispatchWorkItem { [self] in finish(.failed) }
        timeout = work
        DispatchQueue.main.asyncAfter(deadline: .now() + 65, execute: work)
        task = recognizer.recognitionTask(with: request) { [self] result, error in
            DispatchQueue.main.async {
                if let result, result.isFinal {
                    self.finish(.ready, result.bestTranscription.formattedString)
                } else if error != nil {
                    self.finish(.failed)
                }
            }
        }
    }

    private func finish(_ status: SpeechResult, _ text: String = "") {
        guard let completion else { return }
        self.completion = nil
        timeout?.cancel()
        timeout = nil
        task?.cancel()
        task = nil
        completion(status, text)
    }
}

@_cdecl("arthur_ios_system_speech")
func arthurIosSystemSpeech(
    _ locale: UnsafePointer<CChar>,
    _ path: UnsafePointer<CChar>?,
    _ context: UInt,
    _ completion: @escaping @convention(c) (UInt, Int32, UnsafePointer<CChar>?) -> Void
) {
    let language = String(cString: locale)
    let audio = path.map { URL(fileURLWithPath: String(cString: $0)) }
    DispatchQueue.main.async {
        let reply: (SpeechResult, String) -> Void = { status, text in
            text.withCString { completion(context, status.rawValue, $0) }
        }
        let recognize = {
            switch recognizerFor(language) {
            case let .failure(error):
                reply(error.result, "")
            case let .success(recognizer):
                if let audio {
                    SystemSpeechRun(recognizer: recognizer, completion: reply).start(audio)
                } else {
                    reply(.ready, "")
                }
            }
        }
        if audio != nil, SFSpeechRecognizer.authorizationStatus() == .notDetermined,
           case .success = recognizerFor(language) {
            SFSpeechRecognizer.requestAuthorization { _ in DispatchQueue.main.async(execute: recognize) }
        } else {
            recognize()
        }
    }
}
