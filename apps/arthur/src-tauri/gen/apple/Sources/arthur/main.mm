#include <stdint.h>
#include "bindings/bindings.h"

extern "C" {
    typedef void (*ArthurAudioCompletion)(uintptr_t, int32_t, int32_t, uint32_t, float);
    typedef void (*ArthurAudioDispatch)(int32_t, const char *, uintptr_t, ArthurAudioCompletion);
    void arthur_ios_audio(int32_t, const char *, uintptr_t, ArthurAudioCompletion);
    void arthur_install_ios_audio(ArthurAudioDispatch);
    typedef void (*ArthurSpeechCompletion)(uintptr_t, int32_t, const char *);
    typedef void (*ArthurSpeechDispatch)(const char *, const char *, uintptr_t, ArthurSpeechCompletion);
    void arthur_ios_system_speech(const char *, const char *, uintptr_t, ArthurSpeechCompletion);
    void arthur_install_ios_system_speech(ArthurSpeechDispatch);
}

int main(int argc, char * argv[]) {
	arthur_install_ios_audio(arthur_ios_audio);
	arthur_install_ios_system_speech(arthur_ios_system_speech);
	ffi::start_app();
	return 0;
}
