package uz.dusmuxamedov.sado.tile

import android.app.PendingIntent
import android.content.Intent
import android.os.Build
import android.service.quicksettings.Tile
import android.service.quicksettings.TileService
import uz.dusmuxamedov.sado.R
import uz.dusmuxamedov.sado.TrampolineActivity
import uz.dusmuxamedov.sado.audio.DictationEngine
import uz.dusmuxamedov.sado.service.SadoNotifier

/**
 * Quick Settings tile: tap to start recording (via the transparent trampoline
 * so the microphone foreground service can start), tap again to stop. The
 * result is copied to the clipboard with a notification.
 */
class SadoTileService : TileService() {
    override fun onStartListening() {
        super.onStartListening()
        updateTile()
    }

    override fun onClick() {
        super.onClick()
        if (DictationEngine.isRecording) {
            DictationEngine.requestStop()
            SadoNotifier.requestTileRefresh(this)
            return
        }
        if (isLocked) return
        if (DictationEngine.isProcessing) return

        val intent = Intent(this, TrampolineActivity::class.java)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            .putExtra("trigger", "TILE")
        if (Build.VERSION.SDK_INT >= 34) {
            val pi = PendingIntent.getActivity(
                this,
                101,
                intent,
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )
            startActivityAndCollapse(pi)
        } else {
            @Suppress("DEPRECATION")
            startActivityAndCollapse(intent)
        }
    }

    private fun updateTile() {
        val tile = qsTile ?: return
        tile.state = if (DictationEngine.isRecording) Tile.STATE_ACTIVE else Tile.STATE_INACTIVE
        tile.label = getString(R.string.app_name)
        tile.updateTile()
    }
}
