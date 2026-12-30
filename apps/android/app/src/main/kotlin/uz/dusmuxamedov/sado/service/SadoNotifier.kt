package uz.dusmuxamedov.sado.service

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.graphics.drawable.Icon
import android.os.Build
import android.service.quicksettings.TileService
import org.json.JSONObject
import uz.dusmuxamedov.sado.MainActivity
import uz.dusmuxamedov.sado.R
import uz.dusmuxamedov.sado.i18n.I18n
import uz.dusmuxamedov.sado.native.Native
import uz.dusmuxamedov.sado.tile.SadoTileService

object SadoNotifier {
    const val CHANNEL_RECORDING = "sado_recording"
    const val CHANNEL_RESULT = "sado_result"
    const val NOTIF_RECORDING = 1001
    const val NOTIF_COPIED = 1002

    fun currentLang(context: Context): String {
        return try {
            JSONObject(Native.settingsJson()).optString("ui_language", "uz")
        } catch (_: Exception) {
            "uz"
        }
    }

    fun currentI18n(context: Context): I18n = I18n.load(context, currentLang(context))

    fun ensureChannels(context: Context) {
        val nm = context.getSystemService(NotificationManager::class.java)
        val rec = NotificationChannel(
            CHANNEL_RECORDING,
            context.getString(R.string.app_name),
            NotificationManager.IMPORTANCE_LOW,
        ).apply { setShowBadge(false) }
        val result = NotificationChannel(
            CHANNEL_RESULT,
            context.getString(R.string.app_name),
            NotificationManager.IMPORTANCE_DEFAULT,
        )
        nm.createNotificationChannel(rec)
        nm.createNotificationChannel(result)
    }

    private fun openAppIntent(context: Context): PendingIntent {
        val intent = Intent(context, MainActivity::class.java)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP)
        return PendingIntent.getActivity(
            context,
            0,
            intent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
    }

    fun buildRecordingNotification(context: Context, text: String): Notification {
        ensureChannels(context)
        val i18n = currentI18n(context)
        val stop = PendingIntent.getBroadcast(
            context,
            1,
            Intent(context, SadoNotificationReceiver::class.java).setAction(SadoDictationService.ACTION_STOP),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        return Notification.Builder(context, CHANNEL_RECORDING)
            .setSmallIcon(R.drawable.ic_stat_mic)
            .setContentTitle(i18n["android_recording_notification"])
            .setContentText(text)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setContentIntent(openAppIntent(context))
            .addAction(
                Notification.Action.Builder(
                    Icon.createWithResource(context, R.drawable.ic_stat_mic),
                    i18n["android_stop"],
                    stop,
                ).build(),
            )
            .build()
    }

    fun notifyCopied(context: Context, text: String) {
        ensureChannels(context)
        val i18n = currentI18n(context)
        val notif = Notification.Builder(context, CHANNEL_RESULT)
            .setSmallIcon(R.drawable.ic_stat_mic)
            .setContentTitle(i18n["android_copied_title"])
            .setContentText(i18n["android_copied_text"])
            .setStyle(Notification.BigTextStyle().bigText(text))
            .setAutoCancel(true)
            .setContentIntent(openAppIntent(context))
            .build()
        context.getSystemService(NotificationManager::class.java).notify(NOTIF_COPIED, notif)
    }

    fun requestTileRefresh(context: Context) {
        if (Build.VERSION.SDK_INT < 24) return
        runCatching {
            TileService.requestListeningState(
                context,
                ComponentName(context, SadoTileService::class.java),
            )
        }
    }
}
