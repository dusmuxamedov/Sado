package uz.dusmuxamedov.sado.service

import android.app.Service
import android.content.Context
import android.content.Intent
import android.graphics.Color
import android.graphics.PixelFormat
import android.graphics.drawable.GradientDrawable
import android.os.Build
import android.os.IBinder
import android.provider.Settings
import android.view.Gravity
import android.view.WindowManager
import android.widget.ImageView
import uz.dusmuxamedov.sado.MainActivity
import uz.dusmuxamedov.sado.R
import uz.dusmuxamedov.sado.TrampolineActivity
import uz.dusmuxamedov.sado.audio.DictationEngine
import uz.dusmuxamedov.sado.audio.Trigger
import uz.dusmuxamedov.sado.native.Native

/**
 * Optional, opt-in floating microphone bubble (requires SYSTEM_ALERT_WINDOW).
 * Tapping it either stops an active recording or launches the transparent
 * trampoline so the dictation foreground service can start while the app has
 * a visible foreground component (Android 14+ while-in-use rule).
 */
class SadoBubbleService : Service() {
    private var view: ImageView? = null
    private var windowManager: WindowManager? = null

    override fun onCreate() {
        super.onCreate()
        if (!Settings.canDrawOverlays(this)) {
            stopSelf()
            return
        }
        showBubble()
    }

    private fun showBubble() {
        val wm = getSystemService(WindowManager::class.java)
        windowManager = wm
        val density = resources.displayMetrics.density
        val size = (56 * density).toInt()
        val image = ImageView(this).apply {
            setImageResource(R.drawable.sado_mic)
            scaleType = ImageView.ScaleType.CENTER_INSIDE
            setPadding((12 * density).toInt(), (12 * density).toInt(), (12 * density).toInt(), (12 * density).toInt())
            background = GradientDrawable().apply {
                shape = GradientDrawable.OVAL
                setColor(Color.parseColor("#EE0B1220"))
                setStroke((2 * density).toInt(), Color.parseColor("#5EEAD4"))
            }
            contentDescription = "Sado"
            setOnClickListener {
                if (DictationEngine.isRecording) {
                    DictationEngine.requestStop()
                } else if (DictationEngine.isProcessing) {
                    // Wait for the current second pass to finish.
                } else if (!DictationEngine.canStart(this@SadoBubbleService)) {
                    val tab = if (!Native.isModelsReady()) "models" else "home"
                    startActivity(
                        Intent(this@SadoBubbleService, MainActivity::class.java)
                            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                            .putExtra("tab", tab),
                    )
                } else {
                    startActivity(
                        Intent(this@SadoBubbleService, TrampolineActivity::class.java)
                            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                            .putExtra("trigger", Trigger.BUBBLE.name),
                    )
                }
            }
        }
        val type = if (Build.VERSION.SDK_INT >= 26) {
            WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY
        } else {
            @Suppress("DEPRECATION")
            WindowManager.LayoutParams.TYPE_PHONE
        }
        val params = WindowManager.LayoutParams(
            size,
            size,
            type,
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE,
            PixelFormat.TRANSLUCENT,
        ).apply {
            gravity = Gravity.TOP or Gravity.END
            x = (16 * density).toInt()
            y = (280 * density).toInt()
        }
        try {
            wm.addView(image, params)
            view = image
        } catch (_: Exception) {
            stopSelf()
        }
    }

    override fun onDestroy() {
        view?.let { v ->
            runCatching { windowManager?.removeView(v) }
        }
        view = null
        super.onDestroy()
    }

    override fun onBind(intent: Intent?): IBinder? = null

    companion object {
        fun start(context: Context) {
            runCatching { context.startService(Intent(context, SadoBubbleService::class.java)) }
        }

        fun stop(context: Context) {
            runCatching { context.stopService(Intent(context, SadoBubbleService::class.java)) }
        }
    }
}
