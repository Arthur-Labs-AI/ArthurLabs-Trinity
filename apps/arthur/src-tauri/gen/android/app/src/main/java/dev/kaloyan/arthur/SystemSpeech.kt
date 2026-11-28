package dev.kaloyan.arthur

import android.app.Activity
import android.content.Intent
import android.media.AudioFormat
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.ParcelFileDescriptor
import android.speech.RecognitionListener
import android.speech.RecognitionSupport
import android.speech.RecognitionSupportCallback
import android.speech.RecognizerIntent
import android.speech.SpeechRecognizer
import androidx.annotation.RequiresApi
import java.io.File
import java.util.Locale

internal class SystemSpeech(private val activity: Activity) {
    private val main = Handler(Looper.getMainLooper())

    fun run(language: String, audio: File?, reply: (String, String?) -> Unit) {
        if (Build.VERSION.SDK_INT < 33 || !SpeechRecognizer.isOnDeviceRecognitionAvailable(activity)) {
            reply("unavailable", null)
            return
        }
        runOnDevice(language, audio, reply)
    }

    @RequiresApi(33)
    private fun runOnDevice(language: String, audio: File?, reply: (String, String?) -> Unit) {
        val recognizer = try {
            SpeechRecognizer.createOnDeviceSpeechRecognizer(activity)
        } catch (_: RuntimeException) {
            reply("unavailable", null)
            return
        }
        var descriptor: ParcelFileDescriptor? = null
        var done = false
        lateinit var timeout: Runnable
        fun finish(status: String, text: String? = null) {
            if (done) return
            done = true
            main.removeCallbacks(timeout)
            recognizer.destroy()
            runCatching { descriptor?.close() }
            reply(status, text)
        }
        timeout = Runnable { finish(if (audio == null) "unavailable" else "failed") }
        main.postDelayed(timeout, 60_000)
        val intent = Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH)
            .putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
            .putExtra(RecognizerIntent.EXTRA_LANGUAGE, language)
            .putExtra(RecognizerIntent.EXTRA_PREFER_OFFLINE, true)
        try {
            recognizer.checkRecognitionSupport(intent, activity.mainExecutor, object : RecognitionSupportCallback {
                override fun onError(error: Int) {
                    finish(errorStatus(error, "unavailable"))
                }

                override fun onSupportResult(support: RecognitionSupport) {
                    if (done) return
                    val installed = support.installedOnDeviceLanguages.firstOrNull { it.equals(language, true) }
                        ?: support.installedOnDeviceLanguages.firstOrNull { sameLanguage(it, language) }
                    if (installed == null) {
                        val supported = (support.supportedOnDeviceLanguages + support.pendingOnDeviceLanguages)
                            .any { sameLanguage(it, language) }
                        finish(if (supported) "language_not_installed" else "unsupported_language")
                        return
                    }
                    if (audio == null) {
                        finish("ready")
                        return
                    }
                    try {
                        descriptor = ParcelFileDescriptor.open(audio, ParcelFileDescriptor.MODE_READ_ONLY)
                        intent.putExtra(RecognizerIntent.EXTRA_LANGUAGE, installed.replace('_', '-'))
                            .putExtra(RecognizerIntent.EXTRA_AUDIO_SOURCE, descriptor)
                            .putExtra(RecognizerIntent.EXTRA_AUDIO_SOURCE_CHANNEL_COUNT, 1)
                            .putExtra(RecognizerIntent.EXTRA_AUDIO_SOURCE_ENCODING, AudioFormat.ENCODING_PCM_16BIT)
                            .putExtra(RecognizerIntent.EXTRA_AUDIO_SOURCE_SAMPLING_RATE, 16_000)
                            .putExtra(RecognizerIntent.EXTRA_SEGMENTED_SESSION, RecognizerIntent.EXTRA_AUDIO_SOURCE)
                        val segments = mutableListOf<String>()
                        recognizer.setRecognitionListener(object : RecognitionListener {
                            override fun onSegmentResults(bundle: Bundle) {
                                bundle.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)
                                    ?.firstOrNull()?.let(segments::add)
                            }
                            override fun onEndOfSegmentedSession() = finish("ready", segments.joinToString(" "))
                            // Some engines ignore the file extra and listen to the mic. Accept only the
                            // segmented session for the supplied file, never the ordinary mic result.
                            override fun onResults(results: Bundle) = finish("unavailable")
                            override fun onError(error: Int) {
                                if (error == SpeechRecognizer.ERROR_NO_MATCH) finish("ready", "")
                                else finish(errorStatus(error, "failed"))
                            }
                            override fun onReadyForSpeech(params: Bundle) = Unit
                            override fun onBeginningOfSpeech() = Unit
                            override fun onRmsChanged(rmsdB: Float) = Unit
                            override fun onBufferReceived(buffer: ByteArray) = Unit
                            override fun onEndOfSpeech() = Unit
                            override fun onPartialResults(partialResults: Bundle) = Unit
                            override fun onEvent(eventType: Int, params: Bundle) = Unit
                        })
                        recognizer.startListening(intent)
                    } catch (_: Exception) {
                        finish("failed")
                    }
                }
            })
        } catch (_: RuntimeException) {
            finish("unavailable")
        }
    }

    private fun sameLanguage(first: String, second: String): Boolean =
        Locale.forLanguageTag(first.replace('_', '-')).language ==
            Locale.forLanguageTag(second.replace('_', '-')).language

    private fun errorStatus(error: Int, fallback: String): String = when (error) {
        SpeechRecognizer.ERROR_LANGUAGE_NOT_SUPPORTED -> "unsupported_language"
        SpeechRecognizer.ERROR_LANGUAGE_UNAVAILABLE -> "language_not_installed"
        SpeechRecognizer.ERROR_INSUFFICIENT_PERMISSIONS -> "permission_denied"
        SpeechRecognizer.ERROR_CANNOT_CHECK_SUPPORT -> "unavailable"
        else -> fallback
    }
}
