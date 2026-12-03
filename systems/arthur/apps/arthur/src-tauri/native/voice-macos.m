#import <AppKit/AppKit.h>
#import <AVFoundation/AVFoundation.h>
#import <Speech/Speech.h>
#include <math.h>
#include <stdint.h>

// The response values are shared with audio/apple.rs and stt/system.rs.
typedef void (*AudioCompletion)(uintptr_t, int32_t, int32_t, uint32_t, float);
typedef void (*SpeechCompletion)(uintptr_t, int32_t, const char *);
typedef void (^AudioReply)(int32_t, int32_t, uint32_t, float);
typedef NS_ENUM(int32_t, RecordingPhase) {
    Idle, RequestingPermission, Starting, Recording, Ready, Interrupted, Failed, Finalizing
};
typedef NS_ENUM(int32_t, RecordingError) {
    AudioOK, PermissionDenied, Busy, NotRecording, AudioInterrupted, AudioFailed
};
static const NSTimeInterval recordingLimit = 120;

@interface ArthurMacRecorder : NSObject <AVAudioRecorderDelegate>
@property RecordingPhase phase;
@property uint32_t elapsed;
@property (strong) AVAudioRecorder *recorder;
@property (strong) NSURL *file;
@property (copy) NSString *input;
- (void)start:(NSString *)path reply:(AudioReply)reply;
- (RecordingError)stop;
- (void)reset:(RecordingPhase)phase discard:(BOOL)discard;
- (void)status:(AudioReply)reply;
@end

static int32_t microphonePermission(void) {
    switch ([AVCaptureDevice authorizationStatusForMediaType:AVMediaTypeAudio]) {
        case AVAuthorizationStatusAuthorized: return 1;
        case AVAuthorizationStatusDenied:
        case AVAuthorizationStatusRestricted: return 2;
        default: return 0;
    }
}

@implementation ArthurMacRecorder

- (void)start:(NSString *)path reply:(AudioReply)reply {
    if (self.phase == Recording || self.phase == Ready || self.phase == RequestingPermission ||
        self.phase == Starting) {
        reply(Busy, 0, 0, 0);
        return;
    }
    if (path.length == 0) {
        reply(AudioFailed, 0, 0, 0);
        return;
    }
    self.elapsed = 0;
    NSURL *url = [NSURL fileURLWithPath:path];
    int32_t permission = microphonePermission();
    if (permission == 1) {
        [self begin:url reply:reply];
    } else if (permission == 2) {
        self.phase = Idle;
        reply(PermissionDenied, 0, 0, 0);
    } else {
        self.phase = RequestingPermission;
        [AVCaptureDevice requestAccessForMediaType:AVMediaTypeAudio completionHandler:^(BOOL granted) {
            dispatch_async(dispatch_get_main_queue(), ^{
                if (self.phase != RequestingPermission) {
                    reply(AudioInterrupted, 0, 0, 0);
                } else if (granted) {
                    [self begin:url reply:reply];
                } else {
                    self.phase = Idle;
                    reply(PermissionDenied, 0, 0, 0);
                }
            });
        }];
    }
}

- (void)begin:(NSURL *)url reply:(AudioReply)reply {
    self.phase = Starting;
    self.file = url;
    self.input = [AVCaptureDevice defaultDeviceWithMediaType:AVMediaTypeAudio].uniqueID;
    self.recorder = [[AVAudioRecorder alloc] initWithURL:url settings:@{
        AVFormatIDKey: @(kAudioFormatMPEG4AAC),
        AVSampleRateKey: @16000,
        AVNumberOfChannelsKey: @1
    } error:NULL];
    self.recorder.delegate = self;
    self.recorder.meteringEnabled = YES;
    if (!self.input || ![self.recorder prepareToRecord] || ![self.recorder recordForDuration:recordingLimit]) {
        [self reset:Failed discard:YES];
        reply(AudioFailed, 0, 0, 0);
        return;
    }
    self.phase = Recording;
    reply(AudioOK, 0, 0, 0);
}

- (RecordingError)stop {
    if (self.phase == Recording || self.phase == Ready) {
        [self reset:Idle discard:NO];
        return AudioOK;
    }
    if (self.phase == Interrupted) return AudioInterrupted;
    if (self.phase == Failed) return AudioFailed;
    return NotRecording;
}

- (void)reset:(RecordingPhase)phase discard:(BOOL)discard {
    self.phase = phase;
    self.recorder.delegate = nil;
    [self.recorder stop];
    self.recorder = nil;
    if (discard && self.file) [NSFileManager.defaultManager removeItemAtURL:self.file error:NULL];
    self.file = nil;
    self.input = nil;
}

- (void)status:(AudioReply)reply {
    if (self.phase != Recording) {
        reply(AudioOK, self.phase, self.elapsed, 0);
        return;
    }
    if (![self.input isEqualToString:[AVCaptureDevice defaultDeviceWithMediaType:AVMediaTypeAudio].uniqueID]) {
        [self reset:Interrupted discard:YES];
        reply(AudioOK, Interrupted, self.elapsed, 0);
        return;
    }
    if (!self.recorder.isRecording) {
        reply(AudioOK, Finalizing, self.elapsed, 0);
        return;
    }
    self.elapsed = (uint32_t)(fmin(recordingLimit, fmax(0, self.recorder.currentTime)) * 1000);
    [self.recorder updateMeters];
    float peak = fminf(0, fmaxf(-160, [self.recorder peakPowerForChannel:0]));
    reply(AudioOK, Recording, self.elapsed, powf(10, peak / 20));
}

- (void)audioRecorderDidFinishRecording:(AVAudioRecorder *)recorder successfully:(BOOL)success {
    dispatch_async(dispatch_get_main_queue(), ^{
        if (self.recorder != recorder || self.phase != Recording) return;
        if (success) {
            self.elapsed = (uint32_t)(recordingLimit * 1000);
            self.phase = Ready;
            self.recorder.delegate = nil;
            self.recorder = nil;
        } else {
            [self reset:Failed discard:YES];
        }
    });
}

- (void)audioRecorderEncodeErrorDidOccur:(AVAudioRecorder *)recorder error:(NSError *)error {
    dispatch_async(dispatch_get_main_queue(), ^{
        if (self.recorder == recorder) [self reset:Failed discard:YES];
    });
}
@end

void arthur_macos_audio(int32_t command, const char *path, uintptr_t context, AudioCompletion done) {
    NSString *copied = path ? [NSString stringWithUTF8String:path] : nil;
    dispatch_async(dispatch_get_main_queue(), ^{
        static ArthurMacRecorder *recorder;
        if (!recorder) recorder = [ArthurMacRecorder new];
        AudioReply reply = ^(int32_t error, int32_t value, uint32_t elapsed, float level) {
            done(context, error, value, elapsed, level);
        };
        switch (command) {
            case 0: [recorder start:copied reply:reply]; break;
            case 1: reply([recorder stop], 0, 0, 0); break;
            case 2: [recorder reset:Idle discard:YES]; reply(AudioOK, 0, 0, 0); break;
            case 3: reply(AudioOK, microphonePermission(), 0, 0); break;
            case 4: {
                NSWorkspace *workspace = NSWorkspace.sharedWorkspace;
                NSURL *settings = [workspace URLForApplicationWithBundleIdentifier:@"com.apple.systempreferences"];
                if (!settings) {
                    reply(AudioFailed, 0, 0, 0);
                    break;
                }
                [workspace openApplicationAtURL:settings configuration:NSWorkspaceOpenConfiguration.configuration
                             completionHandler:^(NSRunningApplication *application, NSError *error) {
                    reply(application && !error ? AudioOK : AudioFailed, 0, 0, 0);
                }];
                break;
            }
            case 5: [recorder status:reply]; break;
            default: reply(AudioFailed, 0, 0, 0);
        }
    });
}

typedef NS_ENUM(int32_t, SpeechStatus) {
    SpeechReady, SpeechUnavailable, SpeechUnsupported, SpeechDenied, SpeechFailed
};

static SpeechStatus speechStatus(SFSpeechRecognizer *recognizer) {
    SFSpeechRecognizerAuthorizationStatus permission = SFSpeechRecognizer.authorizationStatus;
    if (permission == SFSpeechRecognizerAuthorizationStatusDenied ||
        permission == SFSpeechRecognizerAuthorizationStatusRestricted) return SpeechDenied;
    if (!recognizer || !recognizer.supportsOnDeviceRecognition) return SpeechUnsupported;
    return recognizer.isAvailable ? SpeechReady : SpeechUnavailable;
}

static void recognizeFile(SFSpeechRecognizer *recognizer, NSString *path, uintptr_t context, SpeechCompletion done) {
    SpeechStatus status = speechStatus(recognizer);
    if (status != SpeechReady) {
        done(context, status, NULL);
        return;
    }
    SFSpeechURLRecognitionRequest *request = [[SFSpeechURLRecognitionRequest alloc]
        initWithURL:[NSURL fileURLWithPath:path]];
    request.requiresOnDeviceRecognition = YES;
    request.shouldReportPartialResults = NO;
    // Serialize completion and cancellation on the main queue. Both a timeout
    // and a result may be queued, but only one may own the Rust response.
    __block BOOL finished = NO;
    __block SFSpeechRecognitionTask *task = nil;
    __block dispatch_block_t timeout = nil;
    void (^finish)(SpeechStatus, NSString *) = ^(SpeechStatus result, NSString *text) {
        if (finished) return;
        finished = YES;
        if (timeout) dispatch_block_cancel(timeout);
        timeout = nil;
        [task cancel];
        task = nil;
        done(context, result, text.UTF8String);
    };
    task = [recognizer recognitionTaskWithRequest:request resultHandler:^(SFSpeechRecognitionResult *result, NSError *error) {
        dispatch_async(dispatch_get_main_queue(), ^{
            if (result.isFinal) finish(SpeechReady, result.bestTranscription.formattedString);
            else if (error) finish(SpeechFailed, nil);
        });
    }];
    timeout = dispatch_block_create(0, ^{ finish(SpeechFailed, nil); });
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 65 * NSEC_PER_SEC), dispatch_get_main_queue(), timeout);
}

void arthur_macos_speech(const char *locale, const char *path, uintptr_t context, SpeechCompletion done) {
    NSString *language = [NSString stringWithUTF8String:locale];
    NSString *copied = path ? [NSString stringWithUTF8String:path] : nil;
    dispatch_async(dispatch_get_main_queue(), ^{
        NSBundle *app = NSBundle.mainBundle;
        // Speech authorization needs a Launch Services application identity.
        // Direct Tauri dev binaries can record, but must not invoke TCC Speech.
        if (![app.bundleURL.pathExtension isEqualToString:@"app"] ||
            ![app objectForInfoDictionaryKey:@"NSSpeechRecognitionUsageDescription"]) {
            done(context, SpeechUnavailable, NULL);
            return;
        }
        NSLocale *region = [[NSLocale alloc] initWithLocaleIdentifier:language];
        SFSpeechRecognizer *recognizer = [[SFSpeechRecognizer alloc] initWithLocale:region];
        SpeechStatus status = speechStatus(recognizer);
        if (!copied || status != SpeechReady) {
            done(context, status, NULL);
        } else {
            __block BOOL awaitingPermission = YES;
            dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 65 * NSEC_PER_SEC), dispatch_get_main_queue(), ^{
                if (!awaitingPermission) return;
                awaitingPermission = NO;
                done(context, SpeechDenied, NULL);
            });
            [SFSpeechRecognizer requestAuthorization:^(SFSpeechRecognizerAuthorizationStatus permission) {
                dispatch_async(dispatch_get_main_queue(), ^{
                    if (!awaitingPermission) return;
                    awaitingPermission = NO;
                    if (permission == SFSpeechRecognizerAuthorizationStatusAuthorized) {
                        recognizeFile(recognizer, copied, context, done);
                    } else {
                        done(context, SpeechDenied, NULL);
                    }
                });
            }];
        }
    });
}
