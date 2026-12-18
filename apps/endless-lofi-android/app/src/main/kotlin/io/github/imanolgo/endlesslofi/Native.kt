package io.github.imanolgo.endlesslofi

import android.content.Context

/** The engine, in libendless_lofi_android.so (apps/endless-lofi-android/rust). */
object Native {
    init {
        System.loadLibrary("endless_lofi_android")
    }

    /** Once, before [start]: the audio library looks up devices through the context. */
    @JvmStatic external fun init(context: Context)

    /** Start [mood] (an index into the moods) at [seed]; null, or why it could not start. */
    @JvmStatic external fun startVersioned(seed: Long, mood: Int, version: Int): String?

    /** A command, as the core's `Command::encode` gives it. */
    @JvmStatic external fun apply(op: Int, a: Int, b: Int, x: Float, y: Float)

    @JvmStatic external fun suspend()

    @JvmStatic external fun resume()

    @JvmStatic external fun stop()

    /** The latest status JSON, or "" before the first. */
    @JvmStatic external fun status(): String
}
