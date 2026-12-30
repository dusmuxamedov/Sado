package uz.dusmuxamedov.sado.audio

import android.Manifest
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.pm.PackageManager
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.MediaRecorder
import android.os.Handler
import android.os.Looper
import android.os.Process
import android.widget.Toast
import org.json.JSONArray
import uz.dusmuxamedov.sado.SadoApp
import uz.dusmuxamedov.sado.native.Native
import uz.dusmuxamedov.sado.service.SadoNotifier
import java.util.concurrent.CopyOnWriteArraySet

enum class Trigger { IME, TILE, BUBBLE, MAIN }
enum class Phase { IDLE, LISTENING, PROCESSING }

/** In-process state bus shared by the IME, tile/bubble service and UI. */
object DictationBus {
    @Volatile var phase: Phase = Phase.IDLE
    @Volatile var partial: String = ""
    @Volatile var finalText: String? = null
    @Volatile var error: String? = null
    @Volatile var trigger: Trigger? = null
    @Volatile var lastEvent: String = ""
    @Volatile var seq: Long = 0L

    private val listeners = CopyOnWriteArraySet<() -> Unit>()
    private val main = Handler(Looper.getMainLooper())

    fun addListener(l: () -> Unit) { listeners.add(l) }
    fun removeListener(l: () -> Unit) { listeners.remove(l) }

    fun notifyChanged() {
        seq += 1
        main.post { listeners.toList().forEach { runCatching { it() } } }
    }

    fun resetForStart(trigger: Trigger) {
        phase = Phase.LISTENING
        partial = ""
        finalText = null
        error = null
        this.trigger = trigger
        lastEvent = "started"
        notifyChanged()
    }
}

/**
 * Single AudioRecord -> 16 kHz mono PCM16 -> JNI worker.
 *
 * Startup is always user-initiated. Audio is streamed to Rust in 40 ms blocks;
 * partial events update the bus; on stop the Rust side runs the full-context
 * second pass and returns the final transcript, which is post-processed by the
 * shared text pipeline. IME triggers insert into the input connection; tile /
 * bubble triggers copy to the clipboard and post a notification.
 */
object DictationEngine {
    @Volatile var isRecording: Boolean = false
        private set
    @Volatile var isProcessing: Boolean = false
        private set
    @Volatile private var stopRequested = false
    @Volatile private var cancelRequested = false

    private var worker: Thread? = null
    private var record: AudioRecord? = null
    private val main = Handler(Looper.getMainLooper())

    fun hasMic(context: Context): Boolean =
        context.checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED

    fun canStart(context: Context): Boolean =
        SadoApp.ensureCore(context) == null && Native.isModelsReady() && hasMic(context)

    @Synchronized
    fun start(context: Context, trigger: Trigger): Boolean {
        if (isRecording || isProcessing) return false
        SadoApp.ensureCore(context)?.let { fail(trigger, it); return false }
        if (!Native.isModelsReady()) { fail(trigger, "model not installed"); return false }
        if (!hasMic(context)) { fail(trigger, "microphone permission missing"); return false }

        stopRequested = false
        cancelRequested = false
        if (!Native.startSession()) { fail(trigger, "cannot start speech session"); return false }

        val minBuf = AudioRecord.getMinBufferSize(
            16000,
            AudioFormat.CHANNEL_IN_MONO,
            AudioFormat.ENCODING_PCM_16BIT,
        ).coerceAtLeast(3200)

        var rec: AudioRecord? = null
        for (source in intArrayOf(
            MediaRecorder.AudioSource.VOICE_RECOGNITION,
            MediaRecorder.AudioSource.MIC,
        )) {
            try {
                val r = AudioRecord(
                    source,
                    16000,
                    AudioFormat.CHANNEL_IN_MONO,
                    AudioFormat.ENCODING_PCM_16BIT,
                    minBuf * 2,
                )
                if (r.state == AudioRecord.STATE_INITIALIZED) {
                    rec = r
                    break
                } else {
                    r.release()
                }
            } catch (_: Exception) {
            }
        }
        val r = rec ?: run {
            Native.cancelSession()
            fail(trigger, "no microphone available")
            return false
        }
        try {
            r.startRecording()
        } catch (e: Exception) {
            r.release()
            Native.cancelSession()
            fail(trigger, e.message ?: "microphone start failed")
            return false
        }

        record = r
        isRecording = true
        isProcessing = false
        val appCtx = context.applicationContext
        DictationBus.resetForStart(trigger)
        SadoNotifier.requestTileRefresh(appCtx)
        worker = Thread({ audioLoop(r, appCtx, trigger) }, "sado-audio").also { it.start() }
        return true
    }

    fun requestStop() {
        if (isRecording) stopRequested = true
    }

    @Synchronized
    fun cancel() {
        if (isRecording || isProcessing) {
            cancelRequested = true
            stopRequested = true
        }
        if (isProcessing) Native.cancelSession()
    }

    private fun fail(trigger: Trigger, message: String) {
        isRecording = false
        isProcessing = false
        DictationBus.phase = Phase.IDLE
        DictationBus.error = message
        DictationBus.finalText = null
        DictationBus.trigger = trigger
        DictationBus.lastEvent = "error"
        DictationBus.notifyChanged()
    }

    private data class EvResult(
        val finalRaw: String? = null,
        val terminal: Boolean = false,
        val cancelled: Boolean = false,
        val error: String? = null,
    )

    private fun handleEvents(json: String, notify: Boolean): EvResult {
        try {
            val arr = JSONArray(json)
            for (i in 0 until arr.length()) {
                val o = arr.getJSONObject(i)
                when (o.optString("kind")) {
                    "partial" -> {
                        val t = o.optString("text")
                        if (t != DictationBus.partial) {
                            DictationBus.partial = t
                            if (notify) DictationBus.notifyChanged()
                        }
                    }
                    "final" -> return EvResult(finalRaw = o.optString("text"), terminal = true)
                    "cancelled" -> return EvResult(terminal = true, cancelled = true)
                    "error" -> return EvResult(terminal = true, error = o.optString("message", "error"))
                }
            }
        } catch (_: Exception) {
        }
        return EvResult()
    }

    private fun audioLoop(rec: AudioRecord, context: Context, trigger: Trigger) {
        try {
            Process.setThreadPriority(Process.THREAD_PRIORITY_URGENT_AUDIO)
        } catch (_: Exception) {
        }
        val buf = ShortArray(640)
        var result = EvResult()
        var loopError: String? = null

        while (!stopRequested && !cancelRequested) {
            val n = try {
                rec.read(buf, 0, buf.size)
            } catch (e: Exception) {
                loopError = e.message ?: "microphone read failed"
                -1
            }
            if (n > 0) {
                val arr = if (n == buf.size) buf else buf.copyOf(n)
                Native.pushAudio(arr)
            }
            val r = handleEvents(Native.pollEvents(), notify = true)
            if (r.terminal) {
                result = r
                break
            }
            if (n < 0) break
        }
        if (loopError != null && !cancelRequested) {
            result = result.copy(terminal = true, error = loopError)
        }

        try { rec.stop() } catch (_: Exception) {}
        try { rec.release() } catch (_: Exception) {}
        record = null
        isRecording = false

        if (cancelRequested) {
            Native.cancelSession()
            isProcessing = false
            DictationBus.phase = Phase.IDLE
            DictationBus.lastEvent = "cancelled"
            DictationBus.error = null
            DictationBus.finalText = null
            DictationBus.notifyChanged()
            SadoNotifier.requestTileRefresh(context)
            return
        }

        if (!result.terminal) {
            isProcessing = true
            DictationBus.phase = Phase.PROCESSING
            DictationBus.notifyChanged()
            Native.stopSession()
            val deadline = System.currentTimeMillis() + 35_000L
            while (System.currentTimeMillis() < deadline) {
                if (cancelRequested) break
                val r = handleEvents(Native.pollEvents(), notify = true)
                if (r.terminal) {
                    result = r
                    break
                }
                try {
                    Thread.sleep(25)
                } catch (_: InterruptedException) {
                    break
                }
            }
            if (!result.terminal) {
                Native.cancelSession()
                if (cancelRequested) {
                    isProcessing = false
                    DictationBus.phase = Phase.IDLE
                    DictationBus.lastEvent = "cancelled"
                    DictationBus.error = null
                    DictationBus.finalText = null
                    DictationBus.notifyChanged()
                    SadoNotifier.requestTileRefresh(context)
                    return
                }
                result = EvResult(terminal = true, error = "speech processing timeout")
            }
        } else {
            Native.pollEvents()
        }

        isRecording = false
        isProcessing = false
        val error = result.error
        when {
            error != null -> {
                DictationBus.phase = Phase.IDLE
                DictationBus.error = error
                DictationBus.finalText = null
                DictationBus.lastEvent = "error"
                DictationBus.notifyChanged()
                main.post { Toast.makeText(context, error, Toast.LENGTH_SHORT).show() }
            }
            result.cancelled -> {
                DictationBus.phase = Phase.IDLE
                DictationBus.lastEvent = "cancelled"
                DictationBus.error = null
                DictationBus.finalText = null
                DictationBus.notifyChanged()
            }
            result.finalRaw != null -> {
                val raw = result.finalRaw ?: ""
                val processed = if (raw.isBlank()) "" else Native.finalizeText(raw)
                if (processed.isBlank()) {
                    DictationBus.phase = Phase.IDLE
                    DictationBus.finalText = ""
                    DictationBus.error = null
                    DictationBus.lastEvent = "final"
                    DictationBus.notifyChanged()
                } else {
                    if (trigger != Trigger.IME) {
                        main.post {
                            try {
                                val cm = context.getSystemService(ClipboardManager::class.java)
                                cm.setPrimaryClip(ClipData.newPlainText("Sado", processed))
                            } catch (_: Exception) {
                            }
                            SadoNotifier.notifyCopied(context, processed)
                            Toast.makeText(
                                context,
                                SadoNotifier.currentI18n(context)["android_result_copied"],
                                Toast.LENGTH_SHORT,
                            ).show()
                        }
                    }
                    DictationBus.phase = Phase.IDLE
                    DictationBus.finalText = processed
                    DictationBus.error = null
                    DictationBus.lastEvent = "final"
                    DictationBus.notifyChanged()
                }
            }
            else -> {
                DictationBus.phase = Phase.IDLE
                DictationBus.lastEvent = "cancelled"
                DictationBus.notifyChanged()
            }
        }
        SadoNotifier.requestTileRefresh(context)
    }
}
