package tf.trom.pelicula

import android.Manifest
import android.content.Context
import android.content.Intent
import android.content.res.Configuration
import android.media.projection.MediaProjectionManager
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import java.util.Locale

class MainActivity : ComponentActivity() {
    override fun attachBaseContext(base: Context) {
        val lang = Prefs(base).language
        if (lang.isEmpty()) { super.attachBaseContext(base); return }
        val loc = Locale.forLanguageTag(lang)
        Locale.setDefault(loc)
        val cfg = Configuration(base.resources.configuration)
        cfg.setLocale(loc)
        cfg.setLayoutDirection(loc)
        super.attachBaseContext(base.createConfigurationContext(cfg))
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent { PeliculaTheme { App(this) } }
    }
}

@Composable
fun PeliculaTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = darkColorScheme(
            primary = androidx.compose.ui.graphics.Color(0xFFE5484D),
            secondary = androidx.compose.ui.graphics.Color(0xFF6CB4FF),
            background = androidx.compose.ui.graphics.Color(0xFF101418),
            surface = androidx.compose.ui.graphics.Color(0xFF161C22),
        ),
        content = content,
    )
}

private enum class Tab(val label: Int, val icon: androidx.compose.ui.graphics.vector.ImageVector) {
    Record(R.string.tab_record, Icons.Filled.PlayArrow),
    Capture(R.string.tab_capture, Icons.Filled.Add),
    Library(R.string.tab_library, Icons.Filled.List),
    Settings(R.string.tab_settings, Icons.Filled.Settings),
}

/** Telefon: bară jos. Tabletă (≥ 600 dp): bară laterală; ≥ 840 dp: și panou dublu în bibliotecă. */
@Composable
fun App(activity: MainActivity) {
    val width = LocalConfiguration.current.screenWidthDp
    var tab by remember { mutableStateOf(Tab.Record) }
    val compact = width < 600
    Scaffold(
        containerColor = MaterialTheme.colorScheme.background,
        bottomBar = {
            if (compact) NavigationBar {
                Tab.values().forEach { t ->
                    NavigationBarItem(selected = tab == t, onClick = { tab = t }, icon = { Icon(t.icon, null) }, label = { Text(stringResource(t.label), maxLines = 1, overflow = TextOverflow.Ellipsis) })
                }
            }
        },
    ) { pad ->
        Row(Modifier.padding(pad).fillMaxSize()) {
            if (!compact) NavigationRail {
                Spacer(Modifier.height(12.dp))
                Tab.values().forEach { t ->
                    NavigationRailItem(selected = tab == t, onClick = { tab = t }, icon = { Icon(t.icon, null) }, label = { Text(stringResource(t.label), maxLines = 1) })
                }
            }
            Box(Modifier.weight(1f).fillMaxHeight()) {
                when (tab) {
                    Tab.Record -> RecordScreen(width >= 840)
                    Tab.Capture -> CaptureScreen()
                    Tab.Library -> LibraryScreen(width >= 840)
                    Tab.Settings -> SettingsScreen(activity)
                }
            }
        }
    }
}

@Composable
private fun requestProjection(onResult: (Int, Intent) -> Unit): () -> Unit {
    val ctx = LocalContext.current
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.StartActivityForResult()) { r ->
        val d = r.data
        if (r.resultCode == android.app.Activity.RESULT_OK && d != null) onResult(r.resultCode, d)
    }
    return {
        val mgr = ctx.getSystemService(Context.MEDIA_PROJECTION_SERVICE) as MediaProjectionManager
        launcher.launch(mgr.createScreenCaptureIntent())
    }
}

private fun Context.sendToService(action: String, code: Int = 0, data: Intent? = null) {
    val i = RecorderService.intent(this, action)
    if (data != null) { i.putExtra(RecorderService.EXTRA_CODE, code); i.putExtra(RecorderService.EXTRA_DATA, data) }
    if (Build.VERSION.SDK_INT >= 26) startForegroundService(i) else startService(i)
}

private fun fmt(s: Int) = "%02d:%02d".format(s / 60, s % 60)

@Composable
private fun RecordScreen(wide: Boolean) {
    val ctx = LocalContext.current
    val phase by RecorderState.phase.collectAsState()
    val seconds by RecorderState.seconds.collectAsState()
    val count by RecorderState.count.collectAsState()
    val err by RecorderState.error.collectAsState()
    val last by RecorderState.last.collectAsState()
    val notif = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) {}
    val mic = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) {}
    val begin = requestProjection { code, data -> ctx.sendToService(RecorderService.ACTION_START, code, data) }
    LaunchedEffect(Unit) {
        if (Build.VERSION.SDK_INT >= 33) notif.launch(Manifest.permission.POST_NOTIFICATIONS)
        if (Prefs(ctx).mic) mic.launch(Manifest.permission.RECORD_AUDIO)
    }
    val status = when (phase) {
        Phase.Idle -> stringResource(R.string.ready)
        Phase.Countdown -> "$count…"
        Phase.Recording -> stringResource(R.string.recording) + "  " + fmt(seconds)
        Phase.Paused -> stringResource(R.string.paused) + "  " + fmt(seconds)
    }
    val controls: @Composable ColumnScope.() -> Unit = {
        Text(status, style = MaterialTheme.typography.headlineMedium)
        Spacer(Modifier.height(16.dp))
        when (phase) {
            Phase.Idle -> Button(onClick = begin, modifier = Modifier.fillMaxWidth().height(56.dp)) { Text(stringResource(R.string.start)) }
            Phase.Countdown -> OutlinedButton(onClick = { ctx.sendToService(RecorderService.ACTION_STOP) }, modifier = Modifier.fillMaxWidth()) { Text(stringResource(R.string.cancel)) }
            else -> Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                OutlinedButton(onClick = { ctx.sendToService(RecorderService.ACTION_PAUSE) }, modifier = Modifier.weight(1f).height(56.dp)) {
                    Text(stringResource(if (phase == Phase.Paused) R.string.resume else R.string.pause))
                }
                Button(onClick = { ctx.sendToService(RecorderService.ACTION_STOP) }, modifier = Modifier.weight(1f).height(56.dp)) { Text(stringResource(R.string.stop)) }
            }
        }
        if (err != null) { Spacer(Modifier.height(12.dp)); Text(err!!, color = MaterialTheme.colorScheme.error) }
        Spacer(Modifier.height(12.dp))
        Text(stringResource(R.string.m_rec_hint), style = MaterialTheme.typography.bodyMedium)
    }
    if (wide) Row(Modifier.fillMaxSize().padding(24.dp), horizontalArrangement = Arrangement.spacedBy(24.dp)) {
        Column(Modifier.weight(1f), content = controls)
        Column(Modifier.weight(1f)) { LastPreview(last) }
    } else Column(Modifier.fillMaxSize().padding(16.dp).verticalScroll(rememberScrollState())) {
        controls()
        Spacer(Modifier.height(16.dp))
        LastPreview(last)
    }
}

@Composable
private fun LastPreview(uri: android.net.Uri?) {
    if (uri == null) return
    val ctx = LocalContext.current
    val item = remember(uri) { MediaLib.load(ctx).firstOrNull { it.uri == uri } } ?: return
    Text(stringResource(R.string.saved) + ": " + item.name, style = MaterialTheme.typography.titleSmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
    Spacer(Modifier.height(8.dp))
    Thumb(item, 320)
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.padding(top = 8.dp)) {
        OutlinedButton(onClick = { MediaLib.open(ctx, item) }) { Text(stringResource(R.string.open)) }
        OutlinedButton(onClick = { MediaLib.share(ctx, item) }) { Text(stringResource(R.string.share)) }
    }
}

@Composable
private fun Thumb(item: Item, px: Int) {
    val ctx = LocalContext.current
    val bmp = remember(item.uri) { MediaLib.thumb(ctx, item, px) }
    if (bmp != null) Image(bmp.asImageBitmap(), null, modifier = Modifier.heightIn(max = (px / 2).dp))
    else Box(Modifier.size((px / 3).dp))
}

@Composable
private fun CaptureScreen() {
    val ctx = LocalContext.current
    val last by RecorderState.last.collectAsState()
    val err by RecorderState.error.collectAsState()
    val shoot = requestProjection { code, data -> ctx.sendToService(RecorderService.ACTION_SHOT, code, data) }
    Column(Modifier.fillMaxSize().padding(16.dp).verticalScroll(rememberScrollState())) {
        Button(onClick = shoot, modifier = Modifier.fillMaxWidth().height(56.dp)) { Text(stringResource(R.string.shot_now)) }
        Spacer(Modifier.height(12.dp))
        Text(stringResource(R.string.m_perm_screen))
        if (err != null) { Spacer(Modifier.height(8.dp)); Text(err!!, color = MaterialTheme.colorScheme.error) }
        Spacer(Modifier.height(16.dp))
        LastPreview(last)
    }
}

@Composable
private fun LibraryScreen(twoPane: Boolean) {
    val ctx = LocalContext.current
    val rev by RecorderState.revision.collectAsState()
    var version by remember { mutableIntStateOf(0) }
    val items = remember(rev, version) { MediaLib.load(ctx) }
    var query by remember { mutableStateOf("") }
    var selected by remember { mutableStateOf<Item?>(null) }
    var confirm by remember { mutableStateOf<Item?>(null) }
    val shown = items.filter { query.isBlank() || it.name.contains(query, true) }
    val list: @Composable () -> Unit = {
        Column(Modifier.fillMaxSize()) {
            OutlinedTextField(query, { query = it }, label = { Text(stringResource(R.string.search)) }, singleLine = true, modifier = Modifier.fillMaxWidth().padding(12.dp))
            if (shown.isEmpty()) Text(stringResource(R.string.empty_library), Modifier.padding(16.dp))
            LazyColumn(Modifier.fillMaxSize()) {
                items(shown, key = { it.uri.toString() }) { it ->
                    ListItem(
                        headlineContent = { Text(it.name, maxLines = 1, overflow = TextOverflow.Ellipsis) },
                        supportingContent = { Text((if (it.isVideo) fmt((it.durationMs / 1000).toInt()) + " · " else "") + "%.1f MiB".format(it.size / 1048576.0)) },
                        leadingContent = { Icon(if (it.isVideo) Icons.Filled.PlayArrow else Icons.Filled.Star, null) },
                        modifier = Modifier.clickable { selected = it; if (!twoPane) MediaLib.open(ctx, it) },
                    )
                }
            }
        }
    }
    val detail: @Composable () -> Unit = {
        val s = selected
        Column(Modifier.fillMaxSize().padding(16.dp).verticalScroll(rememberScrollState())) {
            if (s == null) Text(stringResource(R.string.empty_library)) else {
                Text(s.name, style = MaterialTheme.typography.titleMedium)
                Spacer(Modifier.height(8.dp))
                Thumb(s, 640)
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.padding(top = 12.dp)) {
                    Button(onClick = { MediaLib.open(ctx, s) }) { Text(stringResource(R.string.open)) }
                    OutlinedButton(onClick = { MediaLib.share(ctx, s) }) { Text(stringResource(R.string.share)) }
                    OutlinedButton(onClick = {
                        if (confirm == s) { MediaLib.delete(ctx, s); confirm = null; selected = null; version += 1 } else confirm = s
                    }) { Text(if (confirm == s) stringResource(R.string.confirm_delete) else stringResource(R.string.delete)) }
                }
            }
        }
    }
    if (twoPane) Row(Modifier.fillMaxSize()) {
        Box(Modifier.weight(0.45f)) { list() }
        Box(Modifier.weight(0.55f)) { detail() }
    } else list()
}

@Composable
private fun SettingsScreen(activity: MainActivity) {
    val ctx = LocalContext.current
    val prefs = remember { Prefs(ctx) }
    var fps by remember { mutableIntStateOf(prefs.fps) }
    var quality by remember { mutableIntStateOf(prefs.quality) }
    var countdown by remember { mutableIntStateOf(prefs.countdown) }
    var mic by remember { mutableStateOf(prefs.mic) }
    var maxSec by remember { mutableIntStateOf(prefs.maxSeconds) }
    var menu by remember { mutableStateOf(false) }
    val langs = remember { ctx.assets.open("languages.tsv").bufferedReader().readLines().mapNotNull { l -> l.split("\t").takeIf { it.size == 2 }?.let { it[0] to it[1] } } }
    val micPerm = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { ok -> mic = ok; prefs.mic = ok }
    val current = langs.firstOrNull { it.first == prefs.language }?.second ?: stringResource(R.string.default_dev)
    Column(Modifier.fillMaxSize().padding(16.dp).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Text(stringResource(R.string.language), style = MaterialTheme.typography.titleSmall)
        Box {
            OutlinedButton(onClick = { menu = true }) { Text(current); Icon(Icons.Filled.ArrowDropDown, null) }
            DropdownMenu(expanded = menu, onDismissRequest = { menu = false }) {
                DropdownMenuItem(text = { Text(stringResource(R.string.default_dev)) }, onClick = { prefs.language = ""; menu = false; activity.recreate() })
                langs.forEach { (code, name) ->
                    DropdownMenuItem(text = { Text(name) }, onClick = { prefs.language = code; menu = false; activity.recreate() })
                }
            }
        }
        Text(stringResource(R.string.fps) + ": $fps")
        Slider(fps.toFloat(), { fps = it.toInt(); prefs.fps = fps }, valueRange = 10f..60f, steps = 4)
        Text(stringResource(R.string.quality))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            listOf(R.string.q_low, R.string.q_medium, R.string.q_high).forEachIndexed { i, r ->
                FilterChip(selected = quality == i, onClick = { quality = i; prefs.quality = i }, label = { Text(stringResource(r)) })
            }
        }
        Text(stringResource(R.string.countdown) + ": $countdown")
        Slider(countdown.toFloat(), { countdown = it.toInt(); prefs.countdown = countdown }, valueRange = 0f..10f, steps = 9)
        Text(stringResource(R.string.max_duration) + ": $maxSec")
        Slider(maxSec.toFloat(), { maxSec = (it / 30).toInt() * 30; prefs.maxSeconds = maxSec }, valueRange = 0f..3600f, steps = 119)
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(stringResource(R.string.mic), Modifier.weight(1f))
            Switch(mic, { on ->
                if (on && ctx.checkSelfPermission(Manifest.permission.RECORD_AUDIO) != android.content.pm.PackageManager.PERMISSION_GRANTED) micPerm.launch(Manifest.permission.RECORD_AUDIO)
                else { mic = on; prefs.mic = on }
            })
        }
        if (mic) Text(stringResource(R.string.m_perm_mic), style = MaterialTheme.typography.bodySmall)
        HorizontalDivider()
        Text(stringResource(R.string.tab_about), style = MaterialTheme.typography.titleSmall)
        Text(stringResource(R.string.about_text))
        Text(stringResource(R.string.m_version) + ": " + BuildConfigVersion.name(ctx))
        // Aplicația nu are permisiunea INTERNET: doar deschide pagina de lansări în browser, și numai la apăsare.
        OutlinedButton(onClick = {
            try { ctx.startActivity(Intent(Intent.ACTION_VIEW, android.net.Uri.parse(RELEASES_PAGE))) } catch (_: android.content.ActivityNotFoundException) {}
        }) { Text(stringResource(R.string.update_check)) }
        Text(stringResource(R.string.m_update_note), style = MaterialTheme.typography.bodySmall)
    }
}

private const val RELEASES_PAGE = "https://github.com/chiuta/PELICULA/releases"

object BuildConfigVersion {
    fun name(ctx: Context): String = try { ctx.packageManager.getPackageInfo(ctx.packageName, 0).versionName ?: "?" } catch (_: Exception) { "?" }
}
