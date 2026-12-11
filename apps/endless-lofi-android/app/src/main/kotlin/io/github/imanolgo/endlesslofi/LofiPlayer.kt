package io.github.imanolgo.endlesslofi

import android.os.Looper
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.Player
import androidx.media3.common.SimpleBasePlayer
import com.google.common.util.concurrent.Futures
import com.google.common.util.concurrent.ListenableFuture

/**
 * The engine as Media3 sees it, for the media session: one endless item
 * whose title is what plays. It doesn't play anything itself. Commands from
 * the notification, the lock screen and headset buttons go to the page
 * ([onCommand]: "play", "pause", "next"), which plays, pauses and skips
 * as its own buttons do and reports back through [show].
 */
class LofiPlayer(private val onCommand: (String) -> Unit) :
    SimpleBasePlayer(Looper.getMainLooper()) {

    private var started = false
    private var playing = false
    private var title = "endless-lofi"
    private var detail = ""

    /** What plays, from the page (on the main thread). */
    fun show(title: String, detail: String, playing: Boolean) {
        this.started = true
        this.title = title
        this.detail = detail
        this.playing = playing
        invalidateState()
    }

    override fun getState(): State {
        val metadata = MediaMetadata.Builder()
            .setTitle(title)
            .setArtist("endless-lofi")
            .setAlbumTitle(detail)
            .build()
        val item = MediaItemData.Builder("endless-lofi")
            .setMediaItem(MediaItem.Builder().setMediaId("endless-lofi").build())
            .setMediaMetadata(metadata)
            .setIsSeekable(false)
            .setIsDynamic(true)
            .setDurationUs(C.TIME_UNSET)
            .build()
        val commands = Player.Commands.Builder()
            .addAll(
                Player.COMMAND_PLAY_PAUSE,
                Player.COMMAND_STOP,
                Player.COMMAND_SEEK_TO_NEXT,
                Player.COMMAND_SEEK_TO_NEXT_MEDIA_ITEM,
                Player.COMMAND_GET_CURRENT_MEDIA_ITEM,
                Player.COMMAND_GET_TIMELINE,
                Player.COMMAND_GET_METADATA,
            )
            .build()
        return State.Builder()
            .setAvailableCommands(commands)
            .setPlaylist(listOf(item))
            .setCurrentMediaItemIndex(0)
            .setPlaybackState(if (started) Player.STATE_READY else Player.STATE_IDLE)
            .setPlayWhenReady(playing, Player.PLAY_WHEN_READY_CHANGE_REASON_USER_REQUEST)
            .build()
    }

    override fun handleSetPlayWhenReady(playWhenReady: Boolean): ListenableFuture<*> {
        playing = playWhenReady
        onCommand(if (playWhenReady) "play" else "pause")
        return Futures.immediateVoidFuture()
    }

    override fun handleStop(): ListenableFuture<*> {
        playing = false
        onCommand("pause")
        return Futures.immediateVoidFuture()
    }

    override fun handleSeek(
        mediaItemIndex: Int,
        positionMs: Long,
        seekCommand: @Player.Command Int,
    ): ListenableFuture<*> {
        if (seekCommand == Player.COMMAND_SEEK_TO_NEXT ||
            seekCommand == Player.COMMAND_SEEK_TO_NEXT_MEDIA_ITEM
        ) {
            onCommand("next")
        }
        return Futures.immediateVoidFuture()
    }

    override fun handlePrepare(): ListenableFuture<*> = Futures.immediateVoidFuture()
}
