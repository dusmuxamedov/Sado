package uz.dusmuxamedov.sado.ime

import android.content.Intent
import android.content.res.ColorStateList
import android.graphics.Color
import android.graphics.drawable.GradientDrawable
import android.inputmethodservice.InputMethodService
import android.text.InputType
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputMethodManager
import android.widget.Button
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import uz.dusmuxamedov.sado.MainActivity
import uz.dusmuxamedov.sado.R
import uz.dusmuxamedov.sado.SadoApp
import uz.dusmuxamedov.sado.audio.DictationBus
import uz.dusmuxamedov.sado.audio.DictationEngine
import uz.dusmuxamedov.sado.audio.Phase
import uz.dusmuxamedov.sado.audio.Trigger
import uz.dusmuxamedov.sado.i18n.I18n
import uz.dusmuxamedov.sado.native.Native
import uz.dusmuxamedov.sado.service.SadoDictationService
import uz.dusmuxamedov.sado.service.SadoNotifier

/**
 * Default safe dictation method: a minimal voice-only keyboard. Selecting it
 * replaces the active keyboard with a single large microphone button; the user
 * can switch back with the "Keyboard" button. Final text is committed directly
 * into the current input connection, so no AccessibilityService is needed.
 */
class SadoImeService : InputMethodService() {
    private var statusText: TextView? = null
    private var micButton: ImageView? = null
    private var switchButton: Button? = null
    private var settingsButton: Button? = null
    private var i18n: I18n = I18n.load(this, "uz")
    private var consumedSeq: Long = -1L

    private val busListener: () -> Unit = { updateUi() }

    override fun onCreate() {
        super.onCreate()
        SadoApp.ensureCore(this)
        DictationBus.addListener(busListener)
    }

    override fun onDestroy() {
        DictationBus.removeListener(busListener)
        super.onDestroy()
    }

    private fun dp(v: Int): Int = (v * resources.displayMetrics.density).toInt()

    override fun onCreateInputView(): View {
        SadoApp.ensureCore(this)
        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(Color.parseColor("#0B1220"))
            setPadding(dp(16), dp(12), dp(16), dp(12))
        }

        statusText = TextView(this).apply {
            setTextColor(Color.parseColor("#E6F1F5"))
            textSize = 16f
            maxLines = 3
            gravity = Gravity.CENTER
            minHeight = dp(64)
            text = i18n["android_ime_quick_hint"]
        }
        root.addView(
            statusText,
            LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT),
        )

        val micRow = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER
        }
        val size = dp(68)
        micButton = ImageView(this).apply {
            layoutParams = LinearLayout.LayoutParams(size, size)
            setPadding(dp(15), dp(15), dp(15), dp(15))
            setImageResource(R.drawable.sado_mic)
            scaleType = ImageView.ScaleType.CENTER_INSIDE
            background = GradientDrawable().apply {
                shape = GradientDrawable.OVAL
                setColor(Color.parseColor("#123241"))
                setStroke(dp(2), Color.parseColor("#5EEAD4"))
            }
            contentDescription = i18n["android_ime_tap"]
            setOnClickListener { onMicTap() }
        }
        micRow.addView(micButton)
        root.addView(
            micRow,
            LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                topMargin = dp(8)
                bottomMargin = dp(8)
            },
        )

        val bottomRow = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER
        }
        val btnColor = ColorStateList.valueOf(Color.parseColor("#162838"))
        switchButton = Button(this).apply {
            text = i18n["android_ime_switch"]
            setTextColor(Color.parseColor("#E6F1F5"))
            backgroundTintList = btnColor
            setOnClickListener {
                val imm = getSystemService(INPUT_METHOD_SERVICE) as InputMethodManager
                imm.showInputMethodPicker()
            }
        }
        settingsButton = Button(this).apply {
            text = i18n["android_ime_settings"]
            setTextColor(Color.parseColor("#E6F1F5"))
            backgroundTintList = btnColor
            setOnClickListener { openSettings() }
        }
        bottomRow.addView(switchButton)
        bottomRow.addView(settingsButton)
        root.addView(
            bottomRow,
            LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT),
        )
        return root
    }

    override fun onStartInputView(info: EditorInfo?, restarting: Boolean) {
        super.onStartInputView(info, restarting)
        i18n = SadoNotifier.currentI18n(this)
        switchButton?.text = i18n["android_ime_switch"]
        settingsButton?.text = i18n["android_ime_settings"]
        micButton?.contentDescription = i18n["android_ime_tap"]
        // Do not commit a stale final result from a previous text field.
        consumedSeq = DictationBus.seq
        statusText?.text = i18n["android_ime_quick_hint"]
        updateUi()
    }

    override fun onFinishInputView(finishingInput: Boolean) {
        super.onFinishInputView(finishingInput)
        if (DictationBus.trigger == Trigger.IME && (DictationEngine.isRecording || DictationEngine.isProcessing)) {
            DictationEngine.cancel()
        }
    }

    override fun onEvaluateFullscreenMode(): Boolean = false

    override fun onEvaluateInputViewShown(): Boolean = true

    private fun onMicTap() {
        if (!DictationEngine.hasMic(this)) {
            statusText?.text = i18n["android_ime_no_mic"]
            openSettings()
            return
        }
        if (DictationEngine.isRecording) {
            DictationEngine.requestStop()
            return
        }
        if (DictationEngine.isProcessing) return
        if (SadoApp.ensureCore(this) != null || !Native.isModelsReady()) {
            statusText?.text = i18n["android_models_missing"]
            openSettings()
            return
        }
        if (DictationBus.phase != Phase.IDLE) return

        if (!SadoDictationService.start(this, Trigger.IME)) {
            if (!DictationEngine.start(this, Trigger.IME)) {
                statusText?.text = DictationBus.error ?: i18n["error"]
            }
        }
    }

    private fun openSettings() {
        startActivity(
            Intent(this, MainActivity::class.java)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                .putExtra("tab", "home"),
        )
    }

    private fun updateUi() {
        val textView = statusText ?: return
        val mic = micButton ?: return
        val seq = DictationBus.seq
        val event = DictationBus.lastEvent
        val trig = DictationBus.trigger

        if (trig == Trigger.IME && seq != consumedSeq && seq >= 0L) {
            when (event) {
                "final" -> {
                    consumedSeq = seq
                    val text = DictationBus.finalText
                    if (!text.isNullOrBlank()) {
                        currentInputConnection?.commitText(text, 1)
                        textView.text = text
                    } else {
                        textView.text = i18n["android_ime_quick_hint"]
                    }
                }
                "error" -> {
                    consumedSeq = seq
                    textView.text = DictationBus.error ?: i18n["error"]
                }
                "cancelled" -> {
                    consumedSeq = seq
                    textView.text = i18n["android_ime_quick_hint"]
                }
            }
        }

        when {
            DictationBus.phase == Phase.LISTENING && trig == Trigger.IME -> {
                textView.text = DictationBus.partial.ifBlank { i18n["android_ime_listening"] }
            }
            DictationBus.phase == Phase.PROCESSING && trig == Trigger.IME -> {
                textView.text = i18n["android_ime_processing"]
            }
            DictationBus.phase != Phase.IDLE && trig != null && trig != Trigger.IME -> {
                if (event == "started" || event == "partial") {
                    textView.text = i18n["android_ime_quick_hint"]
                }
            }
        }
        mic.isEnabled = DictationBus.phase != Phase.PROCESSING
        mic.alpha = if (DictationEngine.isRecording) 1.0f else 0.88f
    }
}
