package uz.dusmuxamedov.sado

import android.app.Application
import android.content.Context
import uz.dusmuxamedov.sado.native.Native

class SadoApp : Application() {
    override fun onCreate() {
        super.onCreate()
        ensureCore(this)
    }

    companion object {
        @Volatile
        private var initialized = false

        @Synchronized
        fun ensureCore(context: Context): String? {
            if (initialized) return null
            val app = context.applicationContext
            val err = try {
                Native.initCore(app.filesDir.absolutePath, app.cacheDir.absolutePath)
            } catch (e: Throwable) {
                e.message ?: "native core failed to load"
            }
            if (err == null) initialized = true
            return err
        }
    }
}
