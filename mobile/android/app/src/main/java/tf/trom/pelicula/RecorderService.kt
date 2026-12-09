package tf.trom.pelicula

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.graphics.Bitmap
import android.graphics.PixelFormat
import android.hardware.display.DisplayManager
import android.hardware.display.VirtualDisplay
import android.media.ImageReader
import android.media.MediaRecorder
import android.media.projection.MediaProjection
import android.media.projection.MediaProjectionManager
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.ParcelFileDescriptor
import android.provider.MediaStore
import android.view.WindowManager
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * Serviciu în prim-plan (tip mediaProjection): înregistrează ecranul în Movies/PELICULA
 * sau face o captură în Pictures/PELICULA.
 */
class RecorderService : Service() {
    private var projection: MediaProjection? = null
    private var recorder: MediaRecorder? = null
    private var display: VirtualDisplay? = null
    private var pfd: ParcelFileDescriptor? = null
    private var uri: Uri? = null
    private val main = Handler(Looper.getMainLooper())
    private var ticks = 0
    private var maxSeconds = 0
    private val ticker = object : Runnable {
        override fun run() {
            if (RecorderState.phase.value == Phase.Recording) {
                ticks += 1
                RecorderState.seconds(ticks)
                if (maxSeconds in 1..ticks) { finishRecording(); return }
            }
            if (RecorderState.phase.value != Phase.Idle) main.postDelayed(this, 1000)
        }
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        when (intent?.action) {
            ACTION_START -> startRecording(intent)
            ACTION_SHOT -> takeShot(intent)
            ACTION_PAUSE -> togglePause()
            ACTION_STOP -> finishRecording()
        }
        return START_NOT_STICKY
    }

    private fun channel() {
        val nm = getSystemService(NotificationManager::class.java)
        nm.createNotificationChannel(NotificationChannel(CH, "PELICULA", NotificationManager.IMPORTANCE_LOW))
    }

    private fun notification(): Notification {
        channel()
        val stop = PendingIntent.getService(
            this, 1, Intent(this, RecorderService::class.java).setAction(ACTION_STOP),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        return Notification.Builder(this, CH)
            .setSmallIcon(R.drawable.ic_stat)
            .setContentTitle(getString(R.string.m_notif_title))
            .setContentText(getString(R.string.m_notif_text))
            .setContentIntent(stop)
            .setOngoing(true)
            .build()
    }

    private fun foreground() {
        val n = notification()
        if (Build.VERSION.SDK_INT >= 29) startForeground(ID, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PROJECTION)
        else startForeground(ID, n)
    }

    private fun screenSize(scale: Float): Triple<Int, Int, Int> {
        val wm = getSystemService(WindowManager::class.java)
        val b = wm.currentWindowMetrics.bounds
        val dpi = resources.displayMetrics.densityDpi
        var w = (b.width() * scale).toInt()
        var h = (b.height() * scale).toInt()
        // Codificatorul H.264 cere dimensiuni pare.
        w -= w % 2; h -= h % 2
        return Triple(w.coerceAtLeast(2), h.coerceAtLeast(2), dpi)
    }

    private fun obtainProjection(intent: Intent): MediaProjection? {
        val code = intent.getIntExtra(EXTRA_CODE, 0)
        @Suppress("DEPRECATION")
        val data: Intent = intent.getParcelableExtra(EXTRA_DATA) ?: return null
        val mgr = getSystemService(Context.MEDIA_PROJECTION_SERVICE) as MediaProjectionManager
        val p = mgr.getMediaProjection(code, data) ?: return null
        p.registerCallback(object : MediaProjection.Callback() {
            override fun onStop() { main.post { finishRecording() } }
        }, main)
        return p
    }

    private fun stamp(): String = SimpleDateFormat("yyyyMMdd-HHmmss", Locale.US).format(Date())

    // ---------- înregistrare ----------
    private fun startRecording(intent: Intent) {
        if (RecorderState.phase.value != Phase.Idle) return
        foreground()
        val prefs = Prefs(this)
        val countdown = prefs.countdown
        projection = obtainProjection(intent)
        if (projection == null) { fail("MediaProjection"); return }
        maxSeconds = prefs.maxSeconds
        val mic = prefs.mic && checkSelfPermission(android.Manifest.permission.RECORD_AUDIO) == android.content.pm.PackageManager.PERMISSION_GRANTED
        RecorderState.error(null)
        if (countdown > 0) {
            RecorderState.phase(Phase.Countdown)
            var left = countdown
            RecorderState.count(left)
            val step = object : Runnable {
                override fun run() {
                    if (RecorderState.phase.value != Phase.Countdown) return
                    left -= 1
                    if (left <= 0) beginRecording(prefs, mic) else { RecorderState.count(left); main.postDelayed(this, 1000) }
                }
            }
            main.postDelayed(step, 1000)
        } else beginRecording(prefs, mic)
    }

    private fun beginRecording(prefs: Prefs, mic: Boolean) {
        try {
            val scale = when (prefs.quality) { 0 -> 0.5f; 1 -> 0.75f; else -> 1.0f }
            var (w, h, dpi) = screenSize(scale)
            // limită de 1920 pe latura mare, ca să meargă pe toate codificatoarele
            val big = maxOf(w, h)
            if (big > 1920) { val k = 1920f / big; w = (w * k).toInt() - ((w * k).toInt() % 2); h = (h * k).toInt() - ((h * k).toInt() % 2) }
            val values = ContentValues().apply {
                put(MediaStore.Video.Media.DISPLAY_NAME, "PELICULA-${stamp()}.mp4")
                put(MediaStore.Video.Media.MIME_TYPE, "video/mp4")
                put(MediaStore.Video.Media.RELATIVE_PATH, "Movies/PELICULA")
                put(MediaStore.Video.Media.IS_PENDING, 1)
            }
            val u = contentResolver.insert(MediaStore.Video.Media.EXTERNAL_CONTENT_URI, values) ?: throw IllegalStateException("MediaStore")
            uri = u
            pfd = contentResolver.openFileDescriptor(u, "w")
            val base = when (prefs.quality) { 0 -> 2_000_000; 1 -> 5_000_000; else -> 10_000_000 }
            val bitrate = (base * prefs.fps.coerceIn(5, 60) / 30).coerceAtLeast(500_000)
            val r = newRecorder()
            if (mic) r.setAudioSource(MediaRecorder.AudioSource.MIC)
            r.setVideoSource(MediaRecorder.VideoSource.SURFACE)
            r.setOutputFormat(MediaRecorder.OutputFormat.MPEG_4)
            r.setOutputFile(pfd!!.fileDescriptor)
            r.setVideoEncoder(MediaRecorder.VideoEncoder.H264)
            if (mic) { r.setAudioEncoder(MediaRecorder.AudioEncoder.AAC); r.setAudioEncodingBitRate(128_000); r.setAudioSamplingRate(44_100) }
            r.setVideoSize(w, h)
            r.setVideoFrameRate(prefs.fps)
            r.setVideoEncodingBitRate(bitrate)
            r.prepare()
            recorder = r
            display = projection!!.createVirtualDisplay("PELICULA", w, h, dpi, DisplayManager.VIRTUAL_DISPLAY_FLAG_AUTO_MIRROR, r.surface, null, null)
            r.start()
            ticks = 0
            RecorderState.seconds(0)
            RecorderState.phase(Phase.Recording)
            main.postDelayed(ticker, 1000)
        } catch (e: Exception) {
            fail(e.message ?: e.javaClass.simpleName)
        }
    }

    @Suppress("DEPRECATION")
    private fun newRecorder(): MediaRecorder =
        if (Build.VERSION.SDK_INT >= 31) MediaRecorder(this) else MediaRecorder()

    private fun togglePause() {
        val r = recorder ?: return
        try {
            when (RecorderState.phase.value) {
                Phase.Recording -> { r.pause(); RecorderState.phase(Phase.Paused) }
                Phase.Paused -> { r.resume(); RecorderState.phase(Phase.Recording) }
                else -> {}
            }
        } catch (_: Exception) {}
    }

    private fun finishRecording() {
        val wasCounting = RecorderState.phase.value == Phase.Countdown
        main.removeCallbacks(ticker)
        var ok = false
        try { recorder?.stop(); ok = !wasCounting && recorder != null } catch (_: Exception) { ok = false }
        try { recorder?.release() } catch (_: Exception) {}
        recorder = null
        display?.release(); display = null
        try { projection?.stop() } catch (_: Exception) {}
        projection = null
        try { pfd?.close() } catch (_: Exception) {}
        pfd = null
        val u = uri; uri = null
        if (u != null) {
            if (ok) {
                val v = ContentValues().apply { put(MediaStore.Video.Media.IS_PENDING, 0) }
                contentResolver.update(u, v, null, null)
                RecorderState.saved(u)
            } else contentResolver.delete(u, null, null)
        }
        RecorderState.phase(Phase.Idle)
        RecorderState.seconds(0)
        stopForeground(STOP_FOREGROUND_REMOVE)
        stopSelf()
    }

    private fun fail(msg: String) {
        RecorderState.error(msg)
        main.removeCallbacks(ticker)
        try { recorder?.release() } catch (_: Exception) {}
        recorder = null
        display?.release(); display = null
        try { projection?.stop() } catch (_: Exception) {}
        projection = null
        try { pfd?.close() } catch (_: Exception) {}
        pfd = null
        uri?.let { contentResolver.delete(it, null, null) }; uri = null
        RecorderState.phase(Phase.Idle)
        stopForeground(STOP_FOREGROUND_REMOVE)
        stopSelf()
    }

    // ---------- captură de ecran ----------
    private fun takeShot(intent: Intent) {
        foreground()
        val p = obtainProjection(intent)
        if (p == null) { fail("MediaProjection"); return }
        projection = p
        val (w, h, dpi) = screenSize(1.0f)
        val reader = ImageReader.newInstance(w, h, PixelFormat.RGBA_8888, 2)
        val vd = p.createVirtualDisplay("PELICULA-shot", w, h, dpi, DisplayManager.VIRTUAL_DISPLAY_FLAG_AUTO_MIRROR, reader.surface, null, null)
        var done = false
        reader.setOnImageAvailableListener({ r ->
            if (done) return@setOnImageAvailableListener
            val img = r.acquireLatestImage() ?: return@setOnImageAvailableListener
            done = true
            try {
                val plane = img.planes[0]
                val pad = (plane.rowStride - plane.pixelStride * w) / plane.pixelStride
                val full = Bitmap.createBitmap(w + pad, h, Bitmap.Config.ARGB_8888)
                full.copyPixelsFromBuffer(plane.buffer)
                val bmp = Bitmap.createBitmap(full, 0, 0, w, h)
                saveShot(bmp)
            } catch (e: Exception) {
                RecorderState.error(e.message ?: e.javaClass.simpleName)
            } finally {
                img.close(); vd.release(); r.close()
                try { p.stop() } catch (_: Exception) {}
                projection = null
                stopForeground(STOP_FOREGROUND_REMOVE)
                stopSelf()
            }
        }, main)
    }

    private fun saveShot(bmp: Bitmap) {
        val values = ContentValues().apply {
            put(MediaStore.Images.Media.DISPLAY_NAME, "PELICULA-${stamp()}.png")
            put(MediaStore.Images.Media.MIME_TYPE, "image/png")
            put(MediaStore.Images.Media.RELATIVE_PATH, "Pictures/PELICULA")
            put(MediaStore.Images.Media.IS_PENDING, 1)
        }
        val u = contentResolver.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, values) ?: return
        contentResolver.openOutputStream(u)?.use { bmp.compress(Bitmap.CompressFormat.PNG, 100, it) }
        contentResolver.update(u, ContentValues().apply { put(MediaStore.Images.Media.IS_PENDING, 0) }, null, null)
        RecorderState.saved(u)
    }

    override fun onDestroy() {
        main.removeCallbacksAndMessages(null)
        super.onDestroy()
    }

    companion object {
        const val ACTION_START = "tf.trom.pelicula.START"
        const val ACTION_SHOT = "tf.trom.pelicula.SHOT"
        const val ACTION_PAUSE = "tf.trom.pelicula.PAUSE"
        const val ACTION_STOP = "tf.trom.pelicula.STOP"
        const val EXTRA_CODE = "code"
        const val EXTRA_DATA = "data"
        private const val CH = "rec"
        private const val ID = 7

        fun intent(ctx: Context, action: String): Intent = Intent(ctx, RecorderService::class.java).setAction(action)
    }
}
