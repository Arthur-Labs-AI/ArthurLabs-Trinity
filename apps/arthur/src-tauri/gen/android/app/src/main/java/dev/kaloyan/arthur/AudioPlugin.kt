package dev.kaloyan.arthur

import android.Manifest
import android.app.Activity
import android.content.Context
import android.content.Intent
import android.media.AudioManager
import android.media.AudioRecordingConfiguration
import android.media.MediaRecorder
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.provider.Settings
import androidx.appcompat.app.AppCompatActivity
import app.tauri.PermissionState
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.Permission
import app.tauri.annotation.PermissionCallback
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.File

@InvokeArg
class StartRecordingArgs {
    lateinit var path: String
}

/** Native foreground recorder. All state and MediaRecorder callbacks run on the activity's main thread. */
@InvokeArg
class SystemSpeechArgs {
    lateinit var language: String
    var path: String? = null
}

@TauriPlugin(
    permissions = [Permission(strings = [Manifest.permission.RECORD_AUDIO], alias = "microphone")]
)
class AudioPlugin(private val activity: Activity) : Plugin(activity) {
    private enum class Phase(val wire: String) {
        IDLE("idle"), PERMISSION("requesting_permission"), STARTING("starting"),
        RECORDING("recording"), READY("ready"), INTERRUPTED("interrupted"), FAILED("failed")
    }

    private val systemSpeech = SystemSpeech(activity)
    private val main = Handler(Looper.getMainLooper())
    private var phase = Phase.IDLE
    private var recorder: MediaRecorder? = null
    private var recordingCallback: AudioManager.AudioRecordingCallback? = null
    private var file: File? = null
    private var pending: Invoke? = null
    private var paused = false
    private var startedAt = 0L
    private var elapsed = 0L
    private val limit = Runnable { finalizeAtLimit() }

    @Command
    fun systemSpeech(invoke: Invoke) = activity.runOnUiThread {
        try {
            val args = invoke.parseArgs(SystemSpeechArgs::class.java)
            systemSpeech.run(args.language, args.path?.let(::resolveInsideCache)) { status, text ->
                invoke.resolve(JSObject().apply {
                    put("status", status)
                    if (text != null) put("text", text)
                })
            }
        } catch (_: Exception) {
            invoke.resolve(JSObject().apply { put("status", "failed") })
        }
    }

    @Command
    fun startRecording(invoke: Invoke) = activity.runOnUiThread {
        if (phase == Phase.RECORDING || phase == Phase.READY || pending != null) {
            invoke.reject("Already recording", "already_recording")
        } else if (paused) {
            invoke.reject("Recording was interrupted", "recording_interrupted")
        } else {
            elapsed = 0
            if (getPermissionState(MICROPHONE) == PermissionState.GRANTED) {
                begin(invoke)
            } else {
                phase = Phase.PERMISSION
                pending = invoke
                try {
                    requestPermissionForAlias(MICROPHONE, invoke, "onMicrophonePermissionResult")
                } catch (error: Exception) {
                    pending = null
                    phase = Phase.FAILED
                    invoke.reject("Could not request microphone permission", "recording_failed", error)
                }
            }
        }
    }

    @Command
    fun getMicrophonePermission(invoke: Invoke) = activity.runOnUiThread {
        val state = when {
            getPermissionState(MICROPHONE) == PermissionState.GRANTED -> "granted"
            !preferences().getBoolean(ASKED_KEY, false) -> "unknown"
            activity.shouldShowRequestPermissionRationale(Manifest.permission.RECORD_AUDIO) -> "denied"
            else -> "denied_permanently"
        }
        invoke.resolve(JSObject().apply { put("state", state) })
    }

    @Command
    fun openAppSettings(invoke: Invoke) = activity.runOnUiThread {
        try {
            val intent = Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", activity.packageName, null))
            intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            activity.startActivity(intent)
            invoke.resolve()
        } catch (error: Exception) {
            invoke.reject("Settings could not be opened", "recording_failed", error)
        }
    }

    @PermissionCallback
    fun onMicrophonePermissionResult(invoke: Invoke) = activity.runOnUiThread {
        preferences().edit().putBoolean(ASKED_KEY, true).apply()
        if (pending !== invoke) return@runOnUiThread
        if (getPermissionState(MICROPHONE) != PermissionState.GRANTED) {
            pending = null
            phase = Phase.IDLE
            invoke.reject("Microphone permission denied", "microphone_permission_denied")
        } else {
            startWhenResumed()
        }
    }

    @Command
    fun getRecordingStatus(invoke: Invoke) = activity.runOnUiThread {
        val active = recorder
        val level = if (phase == Phase.RECORDING && active != null) {
            elapsed = (SystemClock.elapsedRealtime() - startedAt).coerceIn(0, MAX_DURATION_MS)
            runCatching { active.maxAmplitude.toDouble() / 32767 }.getOrDefault(0.0).coerceIn(0.0, 1.0)
        } else {
            0.0
        }
        invoke.resolve(JSObject().apply {
            put("phase", phase.wire)
            put("elapsedMs", elapsed)
            put("level", level)
        })
    }

    @Command
    fun stopRecording(invoke: Invoke) = activity.runOnUiThread {
        when (phase) {
            Phase.RECORDING -> {
                if (finish()) {
                    file = null // Rust owns the finalized file now.
                    phase = Phase.IDLE
                    invoke.resolve()
                } else {
                    phase = Phase.IDLE
                    invoke.reject("Recording failed", "recording_failed")
                }
            }
            Phase.READY -> {
                file = null
                phase = Phase.IDLE
                invoke.resolve()
            }
            Phase.INTERRUPTED -> {
                phase = Phase.IDLE
                invoke.reject("Recording was interrupted", "recording_interrupted")
            }
            Phase.FAILED -> {
                phase = Phase.IDLE
                invoke.reject("Recording failed", "recording_failed")
            }
            else -> invoke.reject("Not recording", "not_recording")
        }
    }

    @Command
    fun cancelRecording(invoke: Invoke) = activity.runOnUiThread {
        interruptPending()
        discard(Phase.IDLE)
        invoke.resolve()
    }

    override fun onResume(activity: AppCompatActivity) {
        paused = false
        startWhenResumed()
    }

    @Suppress("OVERRIDE_DEPRECATION")
    override fun onPause() {
        paused = true
        if (phase == Phase.RECORDING || phase == Phase.READY) discard(Phase.INTERRUPTED)
    }

    override fun onStop(activity: AppCompatActivity) {
        interruptPending()
    }

    override fun onDestroy(activity: AppCompatActivity) {
        interruptPending()
        discard(Phase.INTERRUPTED)
    }

    private fun startWhenResumed() {
        val invoke = pending ?: return
        if (!paused && getPermissionState(MICROPHONE) == PermissionState.GRANTED) {
            pending = null
            begin(invoke)
        }
    }

    private fun interruptPending() {
        val invoke = pending ?: return
        pending = null
        phase = Phase.INTERRUPTED
        invoke.reject("Recording was interrupted", "recording_interrupted")
    }

    private fun preferences() = activity.getSharedPreferences(PREFERENCES, Context.MODE_PRIVATE)

    private fun begin(invoke: Invoke) {
        phase = Phase.STARTING
        try {
            val target = resolveInsideCache(invoke.parseArgs(StartRecordingArgs::class.java).path)
            val active = newRecorder()
            recorder = active
            file = target
            active.setAudioSource(MediaRecorder.AudioSource.MIC)
            active.setOutputFormat(MediaRecorder.OutputFormat.MPEG_4)
            active.setAudioEncoder(MediaRecorder.AudioEncoder.AAC)
            active.setAudioChannels(1)
            active.setAudioSamplingRate(SAMPLE_RATE_HZ)
            active.setAudioEncodingBitRate(BIT_RATE)
            // The main-thread timer normally finalizes at the limit. This cap also stops the mic if that thread stalls.
            active.setMaxDuration((MAX_DURATION_MS + 1000).toInt())
            active.setOnInfoListener { sender, what, _ ->
                if (sender === recorder && what == MediaRecorder.MEDIA_RECORDER_INFO_MAX_DURATION_REACHED) {
                    // The platform already owns stop in this fallback. Avoid issuing another stop against it.
                    discard(Phase.FAILED, stop = false)
                }
            }
            active.setOnErrorListener { sender, _, _ ->
                if (sender === recorder) discard(Phase.FAILED)
            }
            active.setOutputFile(target.path)
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) watchCapture(active)
            active.prepare()
            active.start()
            startedAt = SystemClock.elapsedRealtime()
            phase = Phase.RECORDING
            main.postDelayed(limit, MAX_DURATION_MS)
            invoke.resolve()
        } catch (error: Exception) {
            discard(Phase.FAILED)
            invoke.reject("Recording failed", "recording_failed", error)
        }
    }

    @android.annotation.TargetApi(Build.VERSION_CODES.Q)
    private fun watchCapture(active: MediaRecorder) {
        val callback = object : AudioManager.AudioRecordingCallback() {
            override fun onRecordingConfigChanged(configs: MutableList<AudioRecordingConfiguration>) {
                if (active === recorder && phase == Phase.RECORDING &&
                    active.activeRecordingConfiguration?.isClientSilenced == true
                ) {
                    discard(Phase.INTERRUPTED)
                }
            }
        }
        active.registerAudioRecordingCallback(activity.mainExecutor, callback)
        recordingCallback = callback
    }

    private fun finalizeAtLimit() {
        if (phase != Phase.RECORDING) return
        if (finish()) phase = Phase.READY
    }

    private fun finish(): Boolean {
        val active = recorder ?: return false
        elapsed = (SystemClock.elapsedRealtime() - startedAt).coerceIn(0, MAX_DURATION_MS)
        return try {
            active.stop()
            release()
            true
        } catch (_: RuntimeException) {
            // MediaRecorder can fail on immediate stop before valid audio was encoded.
            discard(Phase.FAILED, stop = false)
            false
        }
    }

    private fun resolveInsideCache(path: String): File {
        val root = activity.cacheDir.canonicalFile
        val target = File(path).canonicalFile
        require(target.path.startsWith(root.path + File.separator))
        return target
    }

    @Suppress("DEPRECATION")
    private fun newRecorder(): MediaRecorder =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) MediaRecorder(activity) else MediaRecorder()

    private fun release() {
        main.removeCallbacks(limit)
        val active = recorder
        recorder = null
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            recordingCallback?.let { runCatching { active?.unregisterAudioRecordingCallback(it) } }
        }
        recordingCallback = null
        runCatching { active?.release() }
    }

    private fun discard(next: Phase, stop: Boolean = true) {
        phase = next
        if (stop) runCatching { recorder?.stop() }
        release()
        file?.delete()
        file = null
    }

    private companion object {
        const val MICROPHONE = "microphone"
        const val PREFERENCES = "arthur-audio"
        const val ASKED_KEY = "microphone-permission-asked"
        const val SAMPLE_RATE_HZ = 16_000
        const val BIT_RATE = 64_000
        const val MAX_DURATION_MS = 120_000L
    }
}
