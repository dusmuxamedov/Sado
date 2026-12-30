package uz.dusmuxamedov.sado

import android.Manifest
import android.app.StatusBarManager
import android.content.ClipData
import android.content.ClipboardManager
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.drawable.Icon
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import android.view.inputmethod.InputMethodManager
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.ScrollableTabRow
import androidx.compose.material3.Slider
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Tab
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import uz.dusmuxamedov.sado.audio.DictationBus
import uz.dusmuxamedov.sado.audio.DictationEngine
import uz.dusmuxamedov.sado.i18n.I18n
import uz.dusmuxamedov.sado.native.Native
import uz.dusmuxamedov.sado.service.SadoBubbleService
import uz.dusmuxamedov.sado.tile.SadoTileService
import java.io.File
import java.util.function.Consumer

private val Accent = Color(0xFF5EEAD4)
private val WarningColor = Color(0xFFFBBF24)
private val BgColor = Color(0xFF0A0F16)
private val CardColor = Color(0xFF111A24)

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val coreError = SadoApp.ensureCore(this)
        val initialTab = intent?.getStringExtra("tab") ?: "home"
        setContent {
            SadoTheme {
                MainScreen(initialTab, coreError)
            }
        }
    }
}

@Composable
private fun SadoTheme(content: @Composable () -> Unit) {
    val colors = darkColorScheme(
        primary = Accent,
        onPrimary = Color(0xFF052E2B),
        secondary = Color(0xFF60A5FA),
        background = BgColor,
        surface = CardColor,
        surfaceVariant = Color(0xFF16232E),
        onBackground = Color(0xFFE6F1F5),
        onSurface = Color(0xFFE6F1F5),
        onSurfaceVariant = Color(0xFFB8CBD5),
    )
    MaterialTheme(colorScheme = colors, content = content)
}

private data class DictItem(var from: String = "", var to: String = "", var caseSensitive: Boolean = false)
private data class SnipItem(var trigger: String = "", var expansion: String = "")
private data class HistoryItem(val id: Long, val text: String, val createdAt: Long)
private data class ModelState(
    val id: String,
    val filename: String,
    val title: String,
    val description: String,
    val size: Long,
    val sha256: String,
    val installed: Boolean,
)
private data class JobState(
    val id: String,
    val kind: String,
    val running: Boolean,
    val done: Boolean,
    val downloaded: Long,
    val total: Long,
    val error: String?,
)

private class SettingsState(initialJson: String) {
    private val base = JSONObject(initialJson)
    var uiLanguage by mutableStateOf(base.optString("ui_language", "uz"))
    var script by mutableStateOf(base.optString("script", "latin_new"))
    var historyEnabled by mutableStateOf(base.optBoolean("history_enabled", false))
    var historyLimit by mutableStateOf(base.optInt("history_limit", 500))
    var fillerRemoval by mutableStateOf(base.optBoolean("filler_removal", false))
    var lowCpu by mutableStateOf(base.optBoolean("low_cpu", false))
    var beam by mutableStateOf(base.optInt("beam", 4))

    fun toJson(): String {
        val o = JSONObject(base.toString())
        o.put("ui_language", uiLanguage)
        o.put("script", script)
        o.put("history_enabled", historyEnabled)
        o.put("history_limit", historyLimit)
        o.put("filler_removal", fillerRemoval)
        o.put("low_cpu", lowCpu)
        o.put("beam", beam)
        return o.toString()
    }
}

private fun parseModels(json: String): List<ModelState> = try {
    val arr = JSONArray(json)
    val out = ArrayList<ModelState>(arr.length())
    for (i in 0 until arr.length()) {
        val o = arr.getJSONObject(i)
        out.add(
            ModelState(
                id = o.optString("id"),
                filename = o.optString("filename"),
                title = o.optString("title"),
                description = o.optString("description"),
                size = o.optLong("size"),
                sha256 = o.optString("sha256"),
                installed = o.optBoolean("installed"),
            ),
        )
    }
    out
} catch (_: Exception) {
    emptyList()
}

private fun parseJob(json: String): JobState? = try {
    val o = JSONObject(json)
    val id = o.optString("id")
    if (id.isEmpty()) null else JobState(
        id = id,
        kind = o.optString("kind", "download"),
        running = o.optBoolean("running"),
        done = o.optBoolean("done"),
        downloaded = o.optLong("downloaded"),
        total = o.optLong("total"),
        error = if (o.isNull("error")) null else o.optString("error"),
    )
} catch (_: Exception) {
    null
}

private fun parseDict(json: String): List<DictItem> = try {
    val arr = JSONArray(json)
    val out = ArrayList<DictItem>(arr.length())
    for (i in 0 until arr.length()) {
        val o = arr.getJSONObject(i)
        out.add(DictItem(o.optString("from"), o.optString("to"), o.optBoolean("case_sensitive")))
    }
    out
} catch (_: Exception) {
    emptyList()
}

private fun parseSnippets(json: String): List<SnipItem> = try {
    val arr = JSONArray(json)
    val out = ArrayList<SnipItem>(arr.length())
    for (i in 0 until arr.length()) {
        val o = arr.getJSONObject(i)
        out.add(SnipItem(o.optString("trigger"), o.optString("expansion")))
    }
    out
} catch (_: Exception) {
    emptyList()
}

private fun parseHistory(json: String): List<HistoryItem> = try {
    val arr = JSONArray(json)
    val out = ArrayList<HistoryItem>(arr.length())
    for (i in 0 until arr.length()) {
        val o = arr.getJSONObject(i)
        out.add(HistoryItem(o.optLong("id"), o.optString("text"), o.optLong("created_at")))
    }
    out
} catch (_: Exception) {
    emptyList()
}

private fun isImeEnabled(context: Context): Boolean = try {
    val imm = context.getSystemService(InputMethodManager::class.java)
    imm.enabledInputMethodList.any { it.packageName == context.packageName }
} catch (_: Exception) {
    false
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun MainScreen(initialTab: String, coreError: String?) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val tabs = listOf(
        "home" to "tab_home",
        "models" to "tab_models",
        "history" to "tab_history",
        "dictionary" to "tab_dictionary",
        "snippets" to "tab_snippets",
        "settings" to "tab_settings",
        "privacy" to "tab_privacy",
    )

    var settingsJson by remember { mutableStateOf(runCatching { Native.settingsJson() }.getOrDefault("{}")) }
    val settings = remember(settingsJson) { SettingsState(settingsJson) }
    val i18n = remember(settings.uiLanguage) { I18n.load(context, settings.uiLanguage) }

    var tab by remember { mutableStateOf(if (tabs.any { it.first == initialTab }) initialTab else "home") }
    var tick by remember { mutableStateOf(0) }
    var permsTick by remember { mutableStateOf(0) }
    var modelRefresh by remember { mutableStateOf(0) }
    var models by remember { mutableStateOf(emptyList<ModelState>()) }
    var modelsReady by remember { mutableStateOf(false) }
    var jobPolling by remember { mutableStateOf(false) }
    var lastJob by remember { mutableStateOf<JobState?>(null) }
    var importTarget by remember { mutableStateOf<String?>(null) }
    var dictionary by remember { mutableStateOf(emptyList<DictItem>()) }
    var snippets by remember { mutableStateOf(emptyList<SnipItem>()) }
    var history by remember { mutableStateOf(emptyList<HistoryItem>()) }
    val prefs = remember { context.getSharedPreferences("sado", Context.MODE_PRIVATE) }
    var bubbleEnabled by remember { mutableStateOf(prefs.getBoolean("bubble_enabled", false)) }
    var pendingBubble by remember { mutableStateOf(false) }

    val permsVersion = permsTick
    val hasMic = context.checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED
    val hasNotif = Build.VERSION.SDK_INT < 33 ||
        context.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED
    val canOverlay = Settings.canDrawOverlays(context)
    val imeEnabled = remember(permsVersion, tick) { isImeEnabled(context) }

    fun saveSettings() {
        val ok = runCatching { Native.saveSettingsJson(settings.toJson()) }.getOrDefault(false)
        if (ok) {
            settingsJson = runCatching { Native.settingsJson() }.getOrDefault(settingsJson)
            tick += 1
            Toast.makeText(context, i18n["saved"], Toast.LENGTH_SHORT).show()
        } else {
            Toast.makeText(context, i18n["error"], Toast.LENGTH_SHORT).show()
        }
    }

    fun startDownload(id: String) {
        val ok = runCatching { Native.downloadModelStart(id) }.getOrDefault(false)
        if (ok) {
            lastJob = JobState(id, "download", true, false, 0, 0, null)
            jobPolling = true
        } else {
            Toast.makeText(context, i18n["download_failed"], Toast.LENGTH_SHORT).show()
        }
    }

    fun removeModel(id: String) {
        val ok = runCatching { Native.removeModel(id) }.getOrDefault(false)
        Toast.makeText(context, i18n[if (ok) "model_remove_ok" else "error"], Toast.LENGTH_SHORT).show()
        modelRefresh += 1
    }

    fun startBubble() {
        SadoBubbleService.start(context)
        prefs.edit().putBoolean("bubble_enabled", true).apply()
        bubbleEnabled = true
    }

    fun stopBubble() {
        SadoBubbleService.stop(context)
        prefs.edit().putBoolean("bubble_enabled", false).apply()
        bubbleEnabled = false
    }

    val micPermLauncher = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) {
        permsTick += 1
    }
    val notifPermLauncher = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) {
        permsTick += 1
    }
    val settingsLauncher = rememberLauncherForActivityResult(ActivityResultContracts.StartActivityForResult()) {
        tick += 1
        permsTick += 1
    }
    val overlayLauncher = rememberLauncherForActivityResult(ActivityResultContracts.StartActivityForResult()) {
        permsTick += 1
        if (pendingBubble && Settings.canDrawOverlays(context)) {
            startBubble()
        }
        pendingBubble = false
    }
    val importLauncher = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        val target = importTarget
        importTarget = null
        if (uri != null && target != null) {
            scope.launch {
                val started = withContext(Dispatchers.IO) {
                    try {
                        val file = File(context.cacheDir, "import_${target}.gz")
                        context.contentResolver.openInputStream(uri)?.use { input ->
                            file.outputStream().use { output -> input.copyTo(output) }
                        }
                        val ok = Native.importModelStart(target, file.absolutePath)
                        if (!ok) file.delete()
                        ok
                    } catch (_: Exception) {
                        false
                    }
                }
                if (started) {
                    lastJob = JobState(target, "import", true, false, 0, 0, null)
                    jobPolling = true
                } else {
                    Toast.makeText(context, i18n["model_import_fail"], Toast.LENGTH_LONG).show()
                }
            }
        }
    }

    // Model statuses.
    val openOverlaySettings: () -> Unit = {
        runCatching {
            overlayLauncher.launch(
                Intent(
                    Settings.ACTION_MANAGE_OVERLAY_PERMISSION,
                    Uri.parse("package:${context.packageName}"),
                ),
            )
        }
        Unit
    }

    LaunchedEffect(modelRefresh) {
        models = parseModels(runCatching { Native.modelStatusesJson() }.getOrDefault("[]"))
        modelsReady = runCatching { Native.isModelsReady() }.getOrDefault(false)
    }

    // Tab-scoped data.
    LaunchedEffect(tab, tick) {
        when (tab) {
            "dictionary" -> dictionary = parseDict(runCatching { Native.getDictionaryJson() }.getOrDefault("[]"))
            "snippets" -> snippets = parseSnippets(runCatching { Native.getSnippetsJson() }.getOrDefault("[]"))
            "history" -> history = parseHistory(runCatching { Native.getHistoryJson(500) }.getOrDefault("[]"))
        }
    }

    // Poll one model download/import at a time.
    LaunchedEffect(jobPolling) {
        if (!jobPolling) return@LaunchedEffect
        while (true) {
            val st = parseJob(runCatching { Native.downloadPoll() }.getOrDefault("{}"))
            if (st == null) {
                delay(140)
                continue
            }
            lastJob = st
            if (!st.running && st.done) {
                jobPolling = false
                modelRefresh += 1
                if (st.kind == "import") {
                    runCatching { File(context.cacheDir, "import_${st.id}.gz").delete() }
                }
                if (st.error != null) {
                    val base = i18n[if (st.kind == "import") "model_import_fail" else "download_failed"]
                    Toast.makeText(context, "$base: ${st.error}", Toast.LENGTH_LONG).show()
                } else {
                    Toast.makeText(context, i18n["saved"], Toast.LENGTH_SHORT).show()
                }
                break
            }
            delay(140)
        }
    }

    LaunchedEffect(Unit) {
        if (bubbleEnabled && Settings.canDrawOverlays(context)) {
            SadoBubbleService.start(context)
        }
    }

    Surface(modifier = Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
        Column(modifier = Modifier.fillMaxSize()) {
            Row(
                modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Image(
                    painter = painterResource(R.drawable.sado_mic),
                    contentDescription = null,
                    modifier = Modifier.size(40.dp),
                )
                Spacer(Modifier.width(10.dp))
                Column {
                    Text(
                        i18n["app_name"],
                        style = MaterialTheme.typography.titleLarge,
                        fontWeight = FontWeight.Bold,
                    )
                    Text(
                        i18n["android_zero_telemetry_short"],
                        style = MaterialTheme.typography.labelSmall,
                        color = Accent,
                    )
                }
            }
            ScrollableTabRow(
                selectedTabIndex = tabs.indexOfFirst { it.first == tab }.coerceAtLeast(0),
                edgePadding = 8.dp,
                containerColor = MaterialTheme.colorScheme.background,
                contentColor = Accent,
            ) {
                tabs.forEach { (id, key) ->
                    Tab(
                        selected = tab == id,
                        onClick = { tab = id },
                        text = { Text(i18n[key], maxLines = 1) },
                    )
                }
            }
            Box(modifier = Modifier.fillMaxSize().padding(horizontal = 14.dp)) {
                when (tab) {
                    "home" -> HomeScreen(
                        i18n = i18n,
                        coreError = coreError,
                        modelsReady = modelsReady,
                        hasMic = hasMic,
                        hasNotif = hasNotif,
                        canOverlay = canOverlay,
                        imeEnabled = imeEnabled,
                        bubbleEnabled = bubbleEnabled,
                        onOpenTab = { tab = it },
                        onRequestMic = { micPermLauncher.launch(Manifest.permission.RECORD_AUDIO) },
                        onRequestNotif = {
                            if (Build.VERSION.SDK_INT >= 33) {
                                notifPermLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
                            }
                        },
                        onOpenKeyboardSettings = {
                            runCatching { settingsLauncher.launch(Intent(Settings.ACTION_INPUT_METHOD_SETTINGS)) }
                        },
                        onPickKeyboard = {
                            runCatching {
                                context.getSystemService(InputMethodManager::class.java).showInputMethodPicker()
                            }
                        },
                        onRequestTile = { requestAddTile(context, i18n) },
                        onBubbleToggle = { enable ->
                            if (enable) {
                                if (Settings.canDrawOverlays(context)) startBubble() else {
                                    pendingBubble = true
                                    openOverlaySettings()
                                }
                            } else {
                                stopBubble()
                            }
                        },
                        onGrantOverlay = openOverlaySettings,
                    )
                    "models" -> ModelsScreen(
                        i18n = i18n,
                        models = models,
                        modelsReady = modelsReady,
                        lastJob = lastJob,
                        onRefresh = { modelRefresh += 1 },
                        onDownload = { startDownload(it) },
                        onImport = { id ->
                            importTarget = id
                            importLauncher.launch(arrayOf("*/*"))
                        },
                        onRemove = { removeModel(it) },
                    )
                    "history" -> HistoryScreen(
                        i18n = i18n,
                        settings = settings,
                        history = history,
                        onSave = { saveSettings() },
                        onRefresh = { tick += 1 },
                        onClear = {
                            runCatching { Native.clearHistory() }
                            history = emptyList()
                            Toast.makeText(context, i18n["history_deleted"], Toast.LENGTH_SHORT).show()
                        },
                    )
                    "dictionary" -> DictionaryScreen(
                        i18n = i18n,
                        items = dictionary,
                        onChange = { dictionary = it },
                        onSave = {
                            val arr = JSONArray()
                            dictionary.forEach { e ->
                                if (e.from.isNotBlank()) {
                                    arr.put(
                                        JSONObject()
                                            .put("from", e.from)
                                            .put("to", e.to)
                                            .put("case_sensitive", e.caseSensitive),
                                    )
                                }
                            }
                            val ok = runCatching { Native.saveDictionaryJson(arr.toString()) }.getOrDefault(false)
                            Toast.makeText(context, i18n[if (ok) "dictionary_saved" else "error"], Toast.LENGTH_SHORT).show()
                        },
                    )
                    "snippets" -> SnippetsScreen(
                        i18n = i18n,
                        items = snippets,
                        onChange = { snippets = it },
                        onSave = {
                            val arr = JSONArray()
                            snippets.forEach { e ->
                                if (e.trigger.isNotBlank()) {
                                    arr.put(JSONObject().put("trigger", e.trigger).put("expansion", e.expansion))
                                }
                            }
                            val ok = runCatching { Native.saveSnippetsJson(arr.toString()) }.getOrDefault(false)
                            Toast.makeText(context, i18n[if (ok) "snippets_saved" else "error"], Toast.LENGTH_SHORT).show()
                        },
                    )
                    "settings" -> SettingsScreen(
                        i18n = i18n,
                        settings = settings,
                        onSave = { saveSettings() },
                    )
                    "privacy" -> PrivacyScreen(i18n = i18n)
                }
            }
        }
    }
}

private fun requestAddTile(context: Context, i18n: I18n) {
    if (Build.VERSION.SDK_INT >= 33) {
        try {
            val icon = Icon.createWithResource(context, R.drawable.sado_mic)
            val sbm = context.getSystemService(StatusBarManager::class.java)
            val callback = Consumer<Int> { _ -> }
            sbm.requestAddTileService(
                ComponentName(context, SadoTileService::class.java),
                i18n["android_tile_label"],
                icon,
                context.mainExecutor,
                callback,
            )
            Toast.makeText(context, i18n["android_tile_add"], Toast.LENGTH_SHORT).show()
            return
        } catch (_: Exception) {
        }
    }
    Toast.makeText(context, i18n["android_tile_instructions"], Toast.LENGTH_LONG).show()
}

@Composable
private fun SectionCard(title: String? = null, content: @Composable ColumnScope.() -> Unit) {
    Card(
        modifier = Modifier.fillMaxWidth(),
        shape = RoundedCornerShape(16.dp),
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
    ) {
        Column(
            modifier = Modifier.padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            if (title != null) {
                Text(title, style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)
            }
            content()
        }
    }
}

@Composable
private fun StatusLine(label: String, ok: Boolean) {
    Text(
        text = "${if (ok) "OK" else "—"}  $label",
        color = if (ok) Accent else WarningColor,
        style = MaterialTheme.typography.bodyMedium,
    )
}

@Composable
private fun HomeScreen(
    i18n: I18n,
    coreError: String?,
    modelsReady: Boolean,
    hasMic: Boolean,
    hasNotif: Boolean,
    canOverlay: Boolean,
    imeEnabled: Boolean,
    bubbleEnabled: Boolean,
    onOpenTab: (String) -> Unit,
    onRequestMic: () -> Unit,
    onRequestNotif: () -> Unit,
    onOpenKeyboardSettings: () -> Unit,
    onPickKeyboard: () -> Unit,
    onRequestTile: () -> Unit,
    onBubbleToggle: (Boolean) -> Unit,
    onGrantOverlay: () -> Unit,
) {
    Column(
        modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        if (coreError != null) {
            SectionCard(title = i18n["error"]) {
                Text(coreError, color = WarningColor)
            }
        }

        SectionCard(title = i18n["home_title"]) {
            Text(i18n["home_desc_android"])
            Text(i18n["android_zero_telemetry_short"], color = Accent)
            StatusLine(i18n["home_models_ready"], modelsReady)
            if (!modelsReady) {
                Button(onClick = { onOpenTab("models") }) { Text(i18n["home_go_models"]) }
            }
        }

        Text(i18n["android_setup_title"], style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)

        SectionCard(title = i18n["android_step_1"]) {
            Text(if (modelsReady) i18n["model_ready_note"] else i18n["model_missing_note"], color = if (modelsReady) Accent else WarningColor)
            Button(onClick = { onOpenTab("models") }) { Text(i18n["tab_models"]) }
        }

        SectionCard(title = i18n["android_step_2"]) {
            Text(i18n["android_enable_keyboard_desc"])
            StatusLine(i18n["android_enable_keyboard"], imeEnabled)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Button(onClick = onOpenKeyboardSettings) { Text(i18n["android_enable_keyboard"]) }
                if (imeEnabled) {
                    OutlinedButton(onClick = onPickKeyboard) { Text(i18n["android_pick_keyboard"]) }
                }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                StatusLine(i18n["android_mic_permission"], hasMic)
                if (!hasMic) {
                    OutlinedButton(onClick = onRequestMic) { Text(i18n["android_grant_mic"]) }
                }
            }
        }

        SectionCard(title = i18n["android_step_3"]) {
            Text(i18n["android_tile_desc"])
            Text(i18n["android_tile_instructions"], style = MaterialTheme.typography.bodySmall)
            Button(onClick = onRequestTile) { Text(i18n["android_tile_add"]) }
        }

        SectionCard(title = i18n["android_step_4"] + " · " + i18n["android_bubble_title"]) {
            Text(i18n["android_bubble_desc"])
            Row(verticalAlignment = Alignment.CenterVertically) {
                Switch(checked = bubbleEnabled, onCheckedChange = onBubbleToggle)
                Spacer(Modifier.width(10.dp))
                Text(if (bubbleEnabled) i18n["android_bubble_disable"] else i18n["android_bubble_enable"])
            }
            if (!canOverlay) {
                OutlinedButton(onClick = onGrantOverlay) { Text(i18n["android_grant_overlay"]) }
            }
        }

        SectionCard(title = i18n["android_open_privacy"]) {
            Text(i18n["android_permissions_summary"], style = MaterialTheme.typography.bodySmall)
            StatusLine(i18n["android_mic_permission"], hasMic)
            StatusLine(i18n["android_notif_permission"], hasNotif)
            StatusLine(i18n["android_overlay_permission"], canOverlay)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (!hasMic) {
                    OutlinedButton(onClick = onRequestMic) { Text(i18n["android_grant_mic"]) }
                }
                if (!hasNotif && Build.VERSION.SDK_INT >= 33) {
                    OutlinedButton(onClick = onRequestNotif) { Text(i18n["android_grant_notif"]) }
                }
            }
            TextButton(onClick = { onOpenTab("privacy") }) { Text(i18n["tab_privacy"]) }
        }

        SectionCard(title = i18n["android_script_hint"]) {
            val current = runCatching {
                JSONObject(Native.settingsJson()).optString("script", "latin_new")
            }.getOrDefault("latin_new")
            Text(
                when (current) {
                    "latin_old" -> i18n["script_old"]
                    "cyrillic" -> i18n["script_cyrillic"]
                    else -> i18n["script_new"]
                },
                color = Accent,
            )
            Text(i18n["script_desc"], style = MaterialTheme.typography.bodySmall)
            TextButton(onClick = { onOpenTab("settings") }) { Text(i18n["tab_settings"]) }
        }
    }
}

@Composable
private fun ModelsScreen(
    i18n: I18n,
    models: List<ModelState>,
    modelsReady: Boolean,
    lastJob: JobState?,
    onRefresh: () -> Unit,
    onDownload: (String) -> Unit,
    onImport: (String) -> Unit,
    onRemove: (String) -> Unit,
) {
    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        item {
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text(i18n["models_title"], style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.Bold)
                Text(i18n["models_desc"], style = MaterialTheme.typography.bodySmall)
                Text(i18n["model_download_hint"], style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                Text(i18n["android_models_import_hint"], style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                StatusLine(if (modelsReady) i18n["android_models_ready"] else i18n["android_models_missing"], modelsReady)
                TextButton(onClick = onRefresh) { Text(i18n["refresh"]) }
            }
        }
        items(models, key = { it.id }) { st ->
            val job = lastJob
            val runningThis = job != null && job.id == st.id && job.running
            val busy = job?.running == true
            SectionCard(title = st.title) {
                Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    StatusLine(if (st.installed) i18n["model_installed"] else i18n["model_not_installed"], st.installed)
                }
                Text(st.description, style = MaterialTheme.typography.bodySmall)
                Text(
                    "${i18n["model_upload_size"]}: ${"%.1f".format(st.size / 1_048_576.0)} MB · ${i18n["model_sha"]}: ${st.sha256.take(16)}…",
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                if (runningThis && job != null) {
                    val total = maxOf(job.total, st.size).coerceAtLeast(1L)
                    val frac = (job.downloaded.toFloat() / total.toFloat()).coerceIn(0f, 1f)
                    LinearProgressIndicator(progress = { frac }, modifier = Modifier.fillMaxWidth())
                    Text(
                        "${i18n["android_downloading"]} ${"%.1f".format(job.downloaded / 1_048_576.0)} / ${"%.1f".format(total / 1_048_576.0)} MB",
                        style = MaterialTheme.typography.labelSmall,
                    )
                } else {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        if (!st.installed) {
                            Button(onClick = { onDownload(st.id) }, enabled = !busy) { Text(i18n["model_download"]) }
                        }
                        OutlinedButton(onClick = { onImport(st.id) }, enabled = !busy) { Text(i18n["model_import"]) }
                        if (st.installed) {
                            TextButton(onClick = { onRemove(st.id) }, enabled = !busy) { Text(i18n["model_remove"]) }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun HistoryScreen(
    i18n: I18n,
    settings: SettingsState,
    history: List<HistoryItem>,
    onSave: () -> Unit,
    onRefresh: () -> Unit,
    onClear: () -> Unit,
) {
    val context = LocalContext.current
    Column(modifier = Modifier.fillMaxSize().padding(vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(i18n["history_title"], style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.Bold)
        SectionCard {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Switch(checked = settings.historyEnabled, onCheckedChange = { settings.historyEnabled = it })
                Spacer(Modifier.width(10.dp))
                Column {
                    Text(i18n["history_enabled"])
                    Text(i18n["history_enabled_desc"], style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(i18n["history_limit"])
                Spacer(Modifier.width(8.dp))
                OutlinedTextField(
                    value = settings.historyLimit.toString(),
                    onValueChange = { v -> v.toIntOrNull()?.let { settings.historyLimit = it.coerceIn(1, 5000) } },
                    modifier = Modifier.width(100.dp),
                    singleLine = true,
                )
                Spacer(Modifier.width(8.dp))
                Button(onClick = onSave) { Text(i18n["save"]) }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                TextButton(onClick = onRefresh) { Text(i18n["refresh"]) }
                TextButton(onClick = onClear) { Text(i18n["history_clear"]) }
                TextButton(onClick = {
                    val arr = JSONArray()
                    history.forEach { h ->
                        arr.put(JSONObject().put("id", h.id).put("text", h.text).put("created_at", h.createdAt))
                    }
                    val share = Intent(Intent.ACTION_SEND).apply {
                        type = "text/plain"
                        putExtra(Intent.EXTRA_TEXT, arr.toString(2))
                    }
                    runCatching { context.startActivity(Intent.createChooser(share, i18n["history_export"])) }
                }) { Text(i18n["android_history_export_share"]) }
            }
        }
        if (history.isEmpty()) {
            Text(i18n["history_empty"], color = MaterialTheme.colorScheme.onSurfaceVariant)
        } else {
            LazyColumn(modifier = Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                items(history, key = { it.id }) { h ->
                    SectionCard {
                        Text(h.text)
                        Row(horizontalArrangement = Arrangement.End, modifier = Modifier.fillMaxWidth()) {
                            TextButton(onClick = {
                                runCatching {
                                    val cm = context.getSystemService(ClipboardManager::class.java)
                                    cm.setPrimaryClip(ClipData.newPlainText("Sado", h.text))
                                    Toast.makeText(context, i18n["android_result_copied"], Toast.LENGTH_SHORT).show()
                                }
                            }) { Text(i18n["copy"]) }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun DictionaryScreen(
    i18n: I18n,
    items: List<DictItem>,
    onChange: (List<DictItem>) -> Unit,
    onSave: () -> Unit,
) {
    Column(modifier = Modifier.fillMaxSize().padding(vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(i18n["dictionary_title"], style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.Bold)
        Text(i18n["dictionary_desc"], style = MaterialTheme.typography.bodySmall)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Button(onClick = { onChange(items + DictItem()) }) { Text(i18n["add"]) }
            Button(onClick = onSave) { Text(i18n["save"]) }
        }
        if (items.isEmpty()) {
            Text(i18n["dictionary_empty"], color = MaterialTheme.colorScheme.onSurfaceVariant)
        } else {
            LazyColumn(modifier = Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                itemsIndexed(items) { index, item ->
                    SectionCard {
                        OutlinedTextField(
                            value = item.from,
                            onValueChange = { v ->
                                val updated = items.toMutableList()
                                updated[index] = item.copy(from = v)
                                onChange(updated)
                            },
                            label = { Text(i18n["dictionary_from"]) },
                            modifier = Modifier.fillMaxWidth(),
                            singleLine = true,
                        )
                        OutlinedTextField(
                            value = item.to,
                            onValueChange = { v ->
                                val updated = items.toMutableList()
                                updated[index] = item.copy(to = v)
                                onChange(updated)
                            },
                            label = { Text(i18n["dictionary_to"]) },
                            modifier = Modifier.fillMaxWidth(),
                            singleLine = true,
                        )
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Switch(
                                checked = item.caseSensitive,
                                onCheckedChange = { v ->
                                    val updated = items.toMutableList()
                                    updated[index] = item.copy(caseSensitive = v)
                                    onChange(updated)
                                },
                            )
                            Spacer(Modifier.width(8.dp))
                            Text(i18n["dictionary_case"], modifier = Modifier.weight(1f))
                            TextButton(onClick = {
                                val updated = items.toMutableList()
                                updated.removeAt(index)
                                onChange(updated)
                            }) { Text(i18n["remove"]) }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun SnippetsScreen(
    i18n: I18n,
    items: List<SnipItem>,
    onChange: (List<SnipItem>) -> Unit,
    onSave: () -> Unit,
) {
    Column(modifier = Modifier.fillMaxSize().padding(vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(i18n["snippets_title"], style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.Bold)
        Text(i18n["snippets_desc"], style = MaterialTheme.typography.bodySmall)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Button(onClick = { onChange(items + SnipItem()) }) { Text(i18n["add"]) }
            Button(onClick = onSave) { Text(i18n["save"]) }
        }
        if (items.isEmpty()) {
            Text(i18n["snippets_empty"], color = MaterialTheme.colorScheme.onSurfaceVariant)
        } else {
            LazyColumn(modifier = Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                itemsIndexed(items) { index, item ->
                    SectionCard {
                        OutlinedTextField(
                            value = item.trigger,
                            onValueChange = { v ->
                                val updated = items.toMutableList()
                                updated[index] = item.copy(trigger = v)
                                onChange(updated)
                            },
                            label = { Text(i18n["snippets_trigger"]) },
                            modifier = Modifier.fillMaxWidth(),
                            singleLine = true,
                        )
                        OutlinedTextField(
                            value = item.expansion,
                            onValueChange = { v ->
                                val updated = items.toMutableList()
                                updated[index] = item.copy(expansion = v)
                                onChange(updated)
                            },
                            label = { Text(i18n["snippets_expansion"]) },
                            modifier = Modifier.fillMaxWidth(),
                        )
                        Row(horizontalArrangement = Arrangement.End, modifier = Modifier.fillMaxWidth()) {
                            TextButton(onClick = {
                                val updated = items.toMutableList()
                                updated.removeAt(index)
                                onChange(updated)
                            }) { Text(i18n["remove"]) }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun SettingsScreen(
    i18n: I18n,
    settings: SettingsState,
    onSave: () -> Unit,
) {
    Column(
        modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text(i18n["settings_title"], style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.Bold)

        SectionCard(title = i18n["ui_language"]) {
            val langs = listOf("uz" to "lang_uz", "ru" to "lang_ru", "en" to "lang_en")
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                langs.forEach { (code, key) ->
                    val selected = settings.uiLanguage == code
                    if (selected) {
                        Button(onClick = { settings.uiLanguage = code }) { Text(i18n[key]) }
                    } else {
                        OutlinedButton(onClick = { settings.uiLanguage = code }) { Text(i18n[key]) }
                    }
                }
            }
        }

        SectionCard(title = i18n["script_title"]) {
            val scripts = listOf(
                "latin_new" to "script_new",
                "latin_old" to "script_old",
                "cyrillic" to "script_cyrillic",
            )
            scripts.forEach { (code, key) ->
                Row(
                    modifier = Modifier.fillMaxWidth().clickable { settings.script = code },
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    RadioButton(selected = settings.script == code, onClick = { settings.script = code })
                    Text(i18n[key])
                }
            }
            Text(i18n["script_desc"], style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            Text(i18n["android_script_hint"], style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }

        SectionCard(title = i18n["settings_behavior"]) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Switch(checked = settings.fillerRemoval, onCheckedChange = { settings.fillerRemoval = it })
                Spacer(Modifier.width(8.dp))
                Column(modifier = Modifier.weight(1f)) {
                    Text(i18n["filler_removal"])
                    Text(i18n["filler_removal_desc"], style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
            Row(verticalAlignment = Alignment.CenterVertically) {
                Switch(checked = settings.lowCpu, onCheckedChange = { settings.lowCpu = it })
                Spacer(Modifier.width(8.dp))
                Column(modifier = Modifier.weight(1f)) {
                    Text(i18n["low_cpu"])
                    Text(i18n["low_cpu_desc"], style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
            Text("${i18n["beam"]}: ${settings.beam}")
            Slider(
                value = settings.beam.toFloat(),
                onValueChange = { settings.beam = it.toInt().coerceIn(1, 8) },
                valueRange = 1f..8f,
                steps = 6,
            )
        }

        Button(onClick = onSave, modifier = Modifier.fillMaxWidth()) { Text(i18n["save"]) }
    }
}

@Composable
private fun PrivacyScreen(i18n: I18n) {
    val context = LocalContext.current
    val version = remember {
        runCatching { context.packageManager.getPackageInfo(context.packageName, 0).versionName }.getOrNull() ?: "0.1.0"
    }
    Column(
        modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text(i18n["privacy_title"], style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.Bold)

        SectionCard(title = i18n["privacy_zero_telemetry"]) {
            Text(i18n["privacy_offline"])
            Text(i18n["privacy_network"], style = MaterialTheme.typography.bodySmall)
            Text(i18n["privacy_storage"], style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }

        SectionCard(title = i18n["privacy_permissions"]) {
            Text(i18n["android_permissions_summary"], style = MaterialTheme.typography.bodySmall)
            Text("• ${i18n["privacy_perm_mic"]}")
            Text("• ${i18n["privacy_perm_net"]}")
            Text("• ${i18n["privacy_perm_fgs"]}")
            Text("• ${i18n["privacy_perm_overlay"]}")
            Text("• ${i18n["privacy_perm_notif"]}")
        }

        SectionCard(title = i18n["license_label"]) {
            Text(i18n["privacy_license"], style = MaterialTheme.typography.bodySmall)
            Text("${i18n["version_label"]}: $version")
            Text("${i18n["license_label"]}: MIT")
            Text("github.com/dusmuxamedov/Sado", style = MaterialTheme.typography.bodySmall, color = Accent)
            Text(i18n["android_about_desc"], style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }

        SectionCard(title = i18n["privacy_audit_title"]) {
            Text(
                i18n["privacy_audit_prompt"],
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Button(onClick = {
                runCatching {
                    val cm = context.getSystemService(ClipboardManager::class.java)
                    cm.setPrimaryClip(ClipData.newPlainText("Sado audit prompt", i18n["privacy_audit_prompt"]))
                    Toast.makeText(context, i18n["privacy_audit_copied"], Toast.LENGTH_SHORT).show()
                }
            }) { Text(i18n["privacy_audit_copy"]) }
        }
    }
}
