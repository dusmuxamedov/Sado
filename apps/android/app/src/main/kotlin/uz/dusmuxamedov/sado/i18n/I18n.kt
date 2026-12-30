package uz.dusmuxamedov.sado.i18n

import android.content.Context
import org.json.JSONObject

class I18n(
    private val map: Map<String, String>,
    private val fallback: Map<String, String>,
) {
    operator fun get(key: String): String = map[key] ?: fallback[key] ?: key

    companion object {
        fun normalizeLang(lang: String): String = when (lang.trim().lowercase()) {
            "ru" -> "ru"
            "en" -> "en"
            else -> "uz"
        }

        fun load(context: Context, lang: String): I18n {
            val fallback = read(context, "uz")
            val code = normalizeLang(lang)
            val map = if (code == "uz") fallback else read(context, code).ifEmpty { fallback }
            return I18n(map, fallback)
        }

        private fun read(context: Context, lang: String): Map<String, String> {
            return try {
                val text = context.assets.open("$lang.json").bufferedReader().use { it.readText() }
                val obj = JSONObject(text)
                val out = HashMap<String, String>(obj.length())
                val keys = obj.keys()
                while (keys.hasNext()) {
                    val k = keys.next()
                    out[k] = obj.optString(k, k)
                }
                out
            } catch (_: Exception) {
                emptyMap()
            }
        }
    }
}
