package tf.trom.pelicula

import android.content.ContentUris
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.net.Uri
import android.provider.MediaStore
import android.util.Size

/** Un fișier din biblioteca PELICULA (video sau imagine). */
data class Item(val uri: Uri, val name: String, val isVideo: Boolean, val size: Long, val added: Long, val durationMs: Long)

object MediaLib {
    /** Citește fișierele din Movies/PELICULA și Pictures/PELICULA, cele mai noi primele. */
    fun load(ctx: Context): List<Item> {
        val out = ArrayList<Item>()
        fun query(base: Uri, video: Boolean) {
            val proj = arrayOf(
                MediaStore.MediaColumns._ID, MediaStore.MediaColumns.DISPLAY_NAME, MediaStore.MediaColumns.SIZE,
                MediaStore.MediaColumns.DATE_ADDED, if (video) MediaStore.Video.Media.DURATION else MediaStore.MediaColumns._ID,
            )
            val sel = "${MediaStore.MediaColumns.RELATIVE_PATH} LIKE ? AND ${MediaStore.MediaColumns.IS_PENDING}=0"
            val args = arrayOf(if (video) "Movies/PELICULA%" else "Pictures/PELICULA%")
            ctx.contentResolver.query(base, proj, sel, args, "${MediaStore.MediaColumns.DATE_ADDED} DESC")?.use { c ->
                while (c.moveToNext()) {
                    val id = c.getLong(0)
                    out.add(Item(ContentUris.withAppendedId(base, id), c.getString(1) ?: "?", video, c.getLong(2), c.getLong(3), if (video) c.getLong(4) else 0L))
                }
            }
        }
        query(MediaStore.Video.Media.EXTERNAL_CONTENT_URI, true)
        query(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, false)
        return out.sortedByDescending { it.added }
    }

    fun thumb(ctx: Context, item: Item, px: Int): Bitmap? = try {
        ctx.contentResolver.loadThumbnail(item.uri, Size(px, px), null)
    } catch (_: Exception) { null }

    fun open(ctx: Context, item: Item) {
        val i = Intent(Intent.ACTION_VIEW).setDataAndType(item.uri, if (item.isVideo) "video/mp4" else "image/png")
            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
        try { ctx.startActivity(i) } catch (_: Exception) {}
    }

    fun share(ctx: Context, item: Item) {
        val send = Intent(Intent.ACTION_SEND).setType(if (item.isVideo) "video/mp4" else "image/png")
            .putExtra(Intent.EXTRA_STREAM, item.uri).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        try { ctx.startActivity(Intent.createChooser(send, "PELICULA").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) } catch (_: Exception) {}
    }

    /** Șterge un fișier propriu (nu cere confirmare de sistem pentru fișierele create de aplicație). */
    fun delete(ctx: Context, item: Item): Boolean = try {
        ctx.contentResolver.delete(item.uri, null, null) > 0
    } catch (_: SecurityException) { false }
}
