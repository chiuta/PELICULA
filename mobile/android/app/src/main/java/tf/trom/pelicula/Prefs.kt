package tf.trom.pelicula

import android.content.Context
import android.content.SharedPreferences

/** Setările aplicației (SharedPreferences). */
class Prefs(context: Context) {
    private val sp: SharedPreferences = context.getSharedPreferences("pelicula", Context.MODE_PRIVATE)

    var language: String
        get() = sp.getString("language", "") ?: ""
        set(v) = sp.edit().putString("language", v).apply()
    var fps: Int
        get() = sp.getInt("fps", 30)
        set(v) = sp.edit().putInt("fps", v.coerceIn(5, 60)).apply()
    /** 0 = scăzută, 1 = medie, 2 = înaltă */
    var quality: Int
        get() = sp.getInt("quality", 1)
        set(v) = sp.edit().putInt("quality", v.coerceIn(0, 2)).apply()
    var countdown: Int
        get() = sp.getInt("countdown", 3)
        set(v) = sp.edit().putInt("countdown", v.coerceIn(0, 30)).apply()
    var maxSeconds: Int
        get() = sp.getInt("max", 0)
        set(v) = sp.edit().putInt("max", v.coerceAtLeast(0)).apply()
    var mic: Boolean
        get() = sp.getBoolean("mic", false)
        set(v) = sp.edit().putBoolean("mic", v).apply()
}
