package uz.dusmuxamedov.sado

import android.app.Activity
import android.content.Intent
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import uz.dusmuxamedov.sado.audio.DictationEngine
import uz.dusmuxamedov.sado.audio.Trigger
import uz.dusmuxamedov.sado.native.Native
import uz.dusmuxamedov.sado.service.SadoDictationService

/**
 * Transparent, no-history trampoline launched from the Quick Settings tile or
 * the floating bubble. Being a briefly-resumed activity lets Android 14+
 * permit starting a microphone foreground service. It finishes itself
 * immediately so the user returns to the previous app.
 */
class TrampolineActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        SadoApp.ensureCore(this)
        val triggerName = intent?.getStringExtra("trigger") ?: Trigger.TILE.name
        val trigger = runCatching { Trigger.valueOf(triggerName.uppercase()) }.getOrDefault(Trigger.TILE)

        if (!Native.isModelsReady() || !DictationEngine.hasMic(this)) {
            val tab = if (!Native.isModelsReady()) "models" else "home"
            startActivity(
                Intent(this, MainActivity::class.java)
                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                    .putExtra("tab", tab),
            )
            finish()
            return
        }

        if (DictationEngine.isRecording) {
            DictationEngine.requestStop()
            finish()
            return
        }
        if (DictationEngine.isProcessing) {
            finish()
            return
        }

        val startedViaService = SadoDictationService.start(this, trigger)
        if (!startedViaService) {
            if (!DictationEngine.start(this, trigger)) {
                startActivity(
                    Intent(this, MainActivity::class.java)
                        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                        .putExtra("tab", "home"),
                )
                finish()
                return
            }
        }
        // Keep the (fully transparent) activity resumed for a short moment so
        // the foreground service's startForeground() runs while the app is
        // still in the foreground on Android 14+.
        Handler(Looper.getMainLooper()).postDelayed({ finish() }, 300L)
    }

    override fun finish() {
        super.finish()
        @Suppress("DEPRECATION")
        overridePendingTransition(0, 0)
    }
}
