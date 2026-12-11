package io.github.imanolgo.endlesslofi

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import androidx.media3.session.MediaSession
import androidx.media3.session.MediaSessionService

/**
 * Keeps the music playing when the app is in the background: a foreground
 * service of type mediaPlayback with a media session (the notification,
 * lock-screen controls, headset and Bluetooth buttons, all from Media3).
 * It also takes audio focus while playing, so a call or another player
 * pauses the music, and pauses when headphones are unplugged.
 *
 * The page plays and pauses the engine; this follows it ([Playback]).
 */
class PlaybackService : MediaSessionService() {
    private var session: MediaSession? = null
    private lateinit var audio: AudioManager
    private var focus: AudioFocusRequest? = null
    private var noisyRegistered = false
    /** Paused for a moment by another app (a call, a notification sound). */
    private var pausedForFocus = false

    private val noisy = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            if (intent.action == AudioManager.ACTION_AUDIO_BECOMING_NOISY) {
                Playback.command("pause")
            }
        }
    }

    override fun onCreate() {
        super.onCreate()
        audio = getSystemService(AudioManager::class.java)
        val player = LofiPlayer { Playback.command(it) }
        val open = PendingIntent.getActivity(
            this,
            0,
            Intent(this, MainActivity::class.java),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        session = MediaSession.Builder(this, player).setSessionActivity(open).build()
        Playback.service = this
    }

    override fun onGetSession(controllerInfo: MediaSession.ControllerInfo): MediaSession? =
        session

    /** What plays, from the page. */
    fun show(title: String, detail: String, playing: Boolean) {
        (session?.player as? LofiPlayer)?.show(title, detail, playing)
        if (playing) takeFocus() else if (!pausedForFocus) dropFocus()
    }

    private fun takeFocus() {
        pausedForFocus = false
        if (focus == null) {
            val request = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
                .setAudioAttributes(
                    AudioAttributes.Builder()
                        .setUsage(AudioAttributes.USAGE_MEDIA)
                        .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
                        .build(),
                )
                // Android lowers the volume by itself for short sounds.
                .setOnAudioFocusChangeListener { change ->
                    when (change) {
                        AudioManager.AUDIOFOCUS_LOSS -> Playback.command("pause")
                        AudioManager.AUDIOFOCUS_LOSS_TRANSIENT -> {
                            pausedForFocus = true
                            Playback.command("pause")
                        }
                        AudioManager.AUDIOFOCUS_GAIN -> if (pausedForFocus) {
                            pausedForFocus = false
                            Playback.command("play")
                        }
                    }
                }
                .build()
            focus = request
            audio.requestAudioFocus(request)
        }
        if (!noisyRegistered) {
            registerReceiver(noisy, IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY))
            noisyRegistered = true
        }
    }

    private fun dropFocus() {
        focus?.let { audio.abandonAudioFocusRequest(it) }
        focus = null
        if (noisyRegistered) {
            unregisterReceiver(noisy)
            noisyRegistered = false
        }
    }

    /** Swiping the app away stops the music: the page that plays it is gone. */
    override fun onTaskRemoved(rootIntent: Intent?) {
        Native.stop()
        pauseAllPlayersAndStopSelf()
    }

    override fun onDestroy() {
        dropFocus()
        session?.run {
            player.release()
            release()
        }
        session = null
        Playback.service = null
        super.onDestroy()
    }
}
