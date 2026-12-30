package uz.dusmuxamedov.sado.native

/**
 * JNI declarations for the shared Rust core (libsado_core.so).
 * All business logic, storage, model downloads and speech processing live in
 * the audited Rust crates; these methods are thin wrappers only.
 */
object Native {
    init {
        System.loadLibrary("sado_core")
    }

    @JvmStatic external fun initCore(dataDir: String, cacheDir: String): String?
    @JvmStatic external fun settingsJson(): String
    @JvmStatic external fun saveSettingsJson(json: String): Boolean
    @JvmStatic external fun isModelsReady(): Boolean
    @JvmStatic external fun modelStatusesJson(): String
    @JvmStatic external fun getDictionaryJson(): String
    @JvmStatic external fun saveDictionaryJson(json: String): Boolean
    @JvmStatic external fun getSnippetsJson(): String
    @JvmStatic external fun saveSnippetsJson(json: String): Boolean
    @JvmStatic external fun getHistoryJson(limit: Int): String
    @JvmStatic external fun clearHistory(): Boolean
    @JvmStatic external fun removeModel(id: String): Boolean
    @JvmStatic external fun downloadModelStart(id: String): Boolean
    @JvmStatic external fun importModelStart(id: String, path: String): Boolean
    @JvmStatic external fun downloadPoll(): String
    @JvmStatic external fun startSession(): Boolean
    @JvmStatic external fun pushAudio(samples: ShortArray): Boolean
    @JvmStatic external fun stopSession()
    @JvmStatic external fun cancelSession()
    @JvmStatic external fun pollEvents(): String
    @JvmStatic external fun finalizeText(raw: String): String
}
