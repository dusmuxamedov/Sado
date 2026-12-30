package uz.dusmuxamedov.sado.service

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import uz.dusmuxamedov.sado.audio.DictationEngine

class SadoNotificationReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        when (intent.action) {
            SadoDictationService.ACTION_STOP -> DictationEngine.requestStop()
            SadoDictationService.ACTION_CANCEL -> DictationEngine.cancel()
        }
    }
}
