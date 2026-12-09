package tf.trom.pelicula

import android.net.Uri
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow

enum class Phase { Idle, Countdown, Recording, Paused }

/** Starea partajată între serviciu și interfață. */
object RecorderState {
    private val _phase = MutableStateFlow(Phase.Idle)
    private val _seconds = MutableStateFlow(0)
    private val _count = MutableStateFlow(0)
    private val _last = MutableStateFlow<Uri?>(null)
    private val _error = MutableStateFlow<String?>(null)
    private val _revision = MutableStateFlow(0)

    val phase: StateFlow<Phase> = _phase
    val seconds: StateFlow<Int> = _seconds
    val count: StateFlow<Int> = _count
    val last: StateFlow<Uri?> = _last
    val error: StateFlow<String?> = _error
    /** Crește la fiecare fișier nou, ca biblioteca să se reîncarce. */
    val revision: StateFlow<Int> = _revision

    fun phase(p: Phase) { _phase.value = p }
    fun seconds(s: Int) { _seconds.value = s }
    fun count(c: Int) { _count.value = c }
    fun saved(u: Uri) { _last.value = u; _revision.value += 1 }
    fun error(e: String?) { _error.value = e }
}
