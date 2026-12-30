package uz.dusmuxamedov.sado.service

import android.app.NotificationManager
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import android.widget.Toast
import uz.dusmuxamedov.sado.audio.DictationBus
import uz.dusmuxamedov.sado.audio.DictationEngine
import uz.dusmuxamedov.sado.audio.Phase
import uz.dusmuxamedov.sado.audio.Trigger

/**
 * Foreground microphone service used by the Quick Settings tile, the optional
 * floating bubble, and (when permitted) the voice keyboard. It always shows a
 * visible recording notification while the microphone is active.
 */
class SadoDictationService : Service() {
    private val listener: () -> Unit = { onBusChanged() }

    override fun onCreate() {
        super.onCreate()
        SadoNotifier.ensureChannels(this)
        DictationBus.addListener(listener)
    }

    override fun onDestroy() {
        DictationBus.removeListener(listener)
        super.onDestroy()
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        when (intent?.action) {
            ACTION_STOP -> {
                DictationEngine.requestStop()
                return START_NOT_STICKY
            }
            ACTION_CANCEL -> {
                DictationEngine.cancel()
                stopEverything()
                return START_NOT_STICKY
            }
        }

        val triggerName = intent?.getStringExtra(EXTRA_TRIGGER) ?: "TILE"
        val trigger = runCatching { Trigger.valueOf(triggerName.uppercase()) }.getOrDefault(Trigger.TILE)
        val i18n = SadoNotifier.currentI18n(this)
        val notif = SadoNotifier.buildRecordingNotification(this, i18n["android_recording_notification_text"])

        val foregroundOk = try {
            if (Build.VERSION.SDK_INT >= 29) {
                startForeground(
                    SadoNotifier.NOTIF_RECORDING,
                    notif,
                    ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE,
                )
            } else {
                startForeground(SadoNotifier.NOTIF_RECORDING, notif)
            }
            true
        } catch (e: Exception) {
            false
        }

        if (!foregroundOk) {
            // Fall back to in-process recording (e.g. from the visible IME);
            // the system may reject a background FGS start on newer releases.
            DictationEngine.start(this, trigger)
            stopSelf()
            return START_NOT_STICKY
        }

        if (!DictationEngine.start(this, trigger)) {
            Toast.makeText(this, DictationBus.error ?: i18n["error"], Toast.LENGTH_SHORT).show()
            stopEverything()
        }
        return START_NOT_STICKY
    }

    private fun onBusChanged() {
        when (DictationBus.lastEvent) {
            "final", "error", "cancelled" -> stopEverything()
            "partial", "started" -> {
                if (DictationBus.phase == Phase.IDLE) {
                    stopEverything()
                } else {
                    val i18n = SadoNotifier.currentI18n(this)
                    val text = DictationBus.partial.ifBlank { i18n["android_recording_notification_text"] }
                    val notif = SadoNotifier.buildRecordingNotification(this, text)
                    getSystemService(NotificationManager::class.java)
                        .notify(SadoNotifier.NOTIF_RECORDING, notif)
                }
            }
        }
    }

    private fun stopEverything() {
        try {
            stopForeground(STOP_FOREGROUND_REMOVE)
        } catch (_: Exception) {
        }
        stopSelf()
    }

    override fun onBind(intent: Intent?): IBinder? = null

    companion object {
        const val ACTION_START = "uz.dusmuxamedov.sado.action.START"
        const val ACTION_STOP = "uz.dusmuxamedov.sado.action.STOP"
        const val ACTION_CANCEL = "uz.dusmuxamedov.sado.action.CANCEL"
        const val EXTRA_TRIGGER = "trigger"

        fun start(context: Context, trigger: Trigger): Boolean {
            val intent = Intent(context, SadoDictationService::class.java)
                .setAction(ACTION_START)
                .putExtra(EXTRA_TRIGGER, trigger.name)
            return try {
                if (Build.VERSION.SDK_INT >= 26) {
                    context.startForegroundService(intent)
                } else {
                    context.startService(intent)
                }
                true
            } catch (_: Exception) {
                false
            }
        }
    }
}
