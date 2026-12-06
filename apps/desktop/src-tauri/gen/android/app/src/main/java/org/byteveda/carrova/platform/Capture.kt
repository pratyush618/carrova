package org.byteveda.carrova.platform

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.hardware.display.DisplayManager
import android.hardware.display.VirtualDisplay
import android.media.MediaCodec
import android.media.MediaCodecInfo
import android.media.MediaCodecList
import android.media.MediaFormat
import android.media.projection.MediaProjection
import android.media.projection.MediaProjectionManager
import android.os.Bundle
import android.os.Handler
import android.os.HandlerThread
import android.os.ParcelFileDescriptor
import android.util.DisplayMetrics
import android.view.Display
import android.view.Surface
import java.io.BufferedOutputStream
import java.io.ByteArrayOutputStream
import java.io.DataOutputStream
import java.io.OutputStream
import java.nio.ByteBuffer
import java.util.concurrent.CompletableFuture
import java.util.concurrent.TimeUnit
import java.util.concurrent.TimeoutException

/**
 * Screen capture glue for `carrova-platform` (android/capture.rs): MediaProjection into a MediaCodec
 * encoder, whose output goes to a pipe Rust reads as records (`u32 len, u8 flags, u64 pts_us, len
 * bytes`, big-endian; flag 1 = key, 2 = codec config `u32 w, u32 h, description`, 4 = the user
 * pressed Stop in the notification, written last). Rust decides when a capture runs and at what
 * rate.
 */
object Capture {
    /** An unanswered consent screen counts as refused after this long. */
    private const val CONSENT_SECONDS = 60L

    /** Codecs by the names Rust uses, most preferred first. */
    private val CODECS = listOf("h264" to MediaFormat.MIMETYPE_VIDEO_AVC, "vp8" to MediaFormat.MIMETYPE_VIDEO_VP8)

    @Volatile private var consent: CompletableFuture<Intent?>? = null
    private var live: Session? = null

    /** Names of the codecs the device encodes from a surface, comma-separated. */
    @JvmStatic
    fun encoders(): String = CODECS.filter { (_, mime) -> hasEncoder(mime) }.joinToString(",") { it.first }

    /**
     * Ask for consent, then capture in [codec] within [maxW] x [maxH] (either orientation) for
     * [viewer] (named in the notification). Returns the pipe's read end, detached for Rust, or -1
     * if the user refused or did not answer. Blocks (called off the main thread).
     */
    @JvmStatic
    fun start(context: Context, codec: String, viewer: String, maxW: Int, maxH: Int, kbps: Int, fps: Int): Int {
        val mime = CODECS.toMap()[codec] ?: throw IllegalArgumentException("codec")
        val granted = ask(context) ?: return -1
        synchronized(this) {
            live?.stop()
            live = null
            // Android 14: the service must hold the mediaProjection type before getMediaProjection.
            Service.projecting(viewer)
            try {
                val projection = context.getSystemService(MediaProjectionManager::class.java)
                    .getMediaProjection(Activity.RESULT_OK, granted) ?: throw IllegalStateException("no projection")
                val (read, write) = ParcelFileDescriptor.createPipe()
                val output = ParcelFileDescriptor.AutoCloseOutputStream(write)
                live = Session(context.applicationContext, projection, mime, maxW to maxH, kbps, fps, output)
                return read.detachFd()
            } catch (e: Exception) {
                Service.projecting(null)
                throw e
            }
        }
    }

    /** Aim the running capture at [kbps] and [fps], scaled to [scalePct] of its capped size. */
    @JvmStatic
    @Synchronized
    fun setTarget(kbps: Int, fps: Int, scalePct: Int) {
        live?.setTarget(kbps, fps, scalePct)
    }

    @JvmStatic
    @Synchronized
    fun keyframe() {
        live?.keyframe()
    }

    /** Stop the running capture: the projection ends and Rust reads the pipe's end. */
    @JvmStatic
    @Synchronized
    fun stop() {
        live?.stop()
    }

    /** The user pressed Stop in the notification: as [stop], and Rust reads it as the user's Stop. */
    @Synchronized
    fun stopByUser() {
        live?.stop(byUser = true)
    }

    /** [session] ended (stopped, or Android ended the projection). */
    @Synchronized
    internal fun ended(session: Session) {
        if (live === session) {
            live = null
            Service.projecting(null)
        }
    }

    internal fun deliver(granted: Intent?) {
        consent?.complete(granted)
    }

    private fun ask(context: Context): Intent? {
        val answer = CompletableFuture<Intent?>()
        consent?.complete(null) // a newer request replaces an unanswered one
        consent = answer
        context.startActivity(Intent(context, CaptureActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        return try {
            answer.get(CONSENT_SECONDS, TimeUnit.SECONDS)
        } catch (e: TimeoutException) {
            null
        } finally {
            if (consent === answer) consent = null
        }
    }

    private fun hasEncoder(mime: String): Boolean {
        val format = MediaFormat.createVideoFormat(mime, 1280, 720)
        format.setInteger(MediaFormat.KEY_COLOR_FORMAT, MediaCodecInfo.CodecCapabilities.COLOR_FormatSurface)
        return MediaCodecList(MediaCodecList.REGULAR_CODECS).findEncoderForFormat(format) != null
    }
}

/** One capture. Everything runs on its own thread, in order. */
internal class Session(
    private val context: Context,
    private val projection: MediaProjection,
    private val mime: String,
    private val box: Pair<Int, Int>,
    private var kbps: Int,
    private var fps: Int,
    output: OutputStream,
) {
    private val thread = HandlerThread("carrova-capture").apply { start() }
    private val handler = Handler(thread.looper)
    private val out = DataOutputStream(BufferedOutputStream(output))
    private val displays = context.getSystemService(DisplayManager::class.java)
    private var scalePct = 100
    private var source = screenSize()
    /** Android reports the captured content's size (14+, also for one shared app). */
    private var contentSized = false
    private var size = 0 to 0
    private var codec: MediaCodec? = null
    private var surface: Surface? = null
    private var display: VirtualDisplay? = null
    private var stopped = false

    private val projected = object : MediaProjection.Callback() {
        override fun onStop() = teardown()

        override fun onCapturedContentResize(width: Int, height: Int) = guarded {
            contentSized = true
            resize(width to height)
        }
    }

    private val rotated = object : DisplayManager.DisplayListener {
        override fun onDisplayChanged(displayId: Int) = guarded {
            if (displayId == Display.DEFAULT_DISPLAY && !contentSized) resize(screenSize())
        }

        override fun onDisplayAdded(displayId: Int) {}

        override fun onDisplayRemoved(displayId: Int) {}
    }

    private val encoded = object : MediaCodec.Callback() {
        override fun onInputBufferAvailable(codec: MediaCodec, index: Int) {}

        override fun onOutputFormatChanged(codec: MediaCodec, format: MediaFormat) = guarded(codec) {
            val description = if (mime == MediaFormat.MIMETYPE_VIDEO_AVC) {
                avcc(format.bytes("csd-0"), format.bytes("csd-1"))
            } else {
                ByteArray(0)
            }
            val dims = ByteBuffer.allocate(8).putInt(size.first).putInt(size.second).array()
            write(FLAG_CONFIG, 0, dims + description)
        }

        override fun onOutputBufferAvailable(codec: MediaCodec, index: Int, info: MediaCodec.BufferInfo) =
            guarded(codec) {
                val buffer = codec.getOutputBuffer(index)
                // Codec-config buffers repeat the csd already sent in the config record.
                if (buffer != null && info.size > 0 && info.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG == 0) {
                    val bytes = ByteArray(info.size)
                    buffer.position(info.offset)
                    buffer.get(bytes)
                    val key = info.flags and MediaCodec.BUFFER_FLAG_KEY_FRAME != 0
                    val data = if (mime == MediaFormat.MIMETYPE_VIDEO_AVC) lengthPrefixed(bytes) else bytes
                    write(if (key) FLAG_KEY else 0, info.presentationTimeUs, data)
                }
                codec.releaseOutputBuffer(index, false)
            }

        override fun onError(codec: MediaCodec, e: MediaCodec.CodecException) = guarded(codec) { teardown() }
    }

    init {
        handler.post {
            guarded {
                // Android 14: the callback must be registered before the virtual display.
                projection.registerCallback(projected, handler)
                displays.registerDisplayListener(rotated, handler)
                configure()
            }
        }
    }

    fun setTarget(kbps: Int, fps: Int, scalePct: Int) {
        handler.post {
            guarded {
                val resized = fps != this.fps || scalePct != this.scalePct
                val rated = kbps != this.kbps
                this.kbps = kbps
                this.fps = fps
                this.scalePct = scalePct
                if (resized) {
                    configure()
                } else if (rated) {
                    codec?.setParameters(Bundle().apply { putInt(MediaCodec.PARAMETER_KEY_VIDEO_BITRATE, kbps * 1000) })
                }
            }
        }
    }

    fun keyframe() {
        handler.post {
            guarded { codec?.setParameters(Bundle().apply { putInt(MediaCodec.PARAMETER_KEY_REQUEST_SYNC_FRAME, 0) }) }
        }
    }

    fun stop(byUser: Boolean = false) {
        handler.post { teardown(byUser) }
    }

    private fun resize(next: Pair<Int, Int>) {
        if (next != source) {
            source = next
            configure()
        }
    }

    /** (Re)start the encoder at the current size and target; its first output is a config, then a key. */
    private fun configure() {
        size = fit(source.first, source.second, box.first, box.second, scalePct)
        val (w, h) = size
        val format = MediaFormat.createVideoFormat(mime, w, h).apply {
            setInteger(MediaFormat.KEY_COLOR_FORMAT, MediaCodecInfo.CodecCapabilities.COLOR_FormatSurface)
            setInteger(MediaFormat.KEY_BIT_RATE, kbps * 1000)
            setInteger(MediaFormat.KEY_FRAME_RATE, fps)
            setFloat(MediaFormat.KEY_MAX_FPS_TO_ENCODER, fps.toFloat())
            setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, KEY_INTERVAL_SECONDS)
            // A still screen sends only on change, plus this keep-alive.
            setLong(MediaFormat.KEY_REPEAT_PREVIOUS_FRAME_AFTER, KEEP_ALIVE_US)
            setInteger(MediaFormat.KEY_PRIORITY, 0) // realtime
        }
        val next = MediaCodec.createEncoderByType(mime)
        next.setCallback(encoded, handler)
        next.configure(format, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE)
        val input = next.createInputSurface()
        val (old, oldSurface) = codec to surface
        codec = next
        surface = input
        val dpi = context.resources.displayMetrics.densityDpi
        val shown = display
        if (shown == null) {
            display = projection.createVirtualDisplay(
                "carrova", w, h, dpi, DisplayManager.VIRTUAL_DISPLAY_FLAG_AUTO_MIRROR, input, null, null,
            )
        } else {
            shown.resize(w, h, dpi)
            shown.surface = input
        }
        old?.stop()
        old?.release()
        oldSurface?.release()
        next.start()
    }

    private fun write(flags: Int, ptsUs: Long, payload: ByteArray) {
        out.write(record(flags, ptsUs, payload))
        out.flush()
    }

    /** Run [block] unless stopped or [from] is a replaced encoder; any failure ends the capture. */
    private fun guarded(from: MediaCodec? = null, block: () -> Unit) {
        if (stopped || (from != null && from !== codec)) return
        try {
            block()
        } catch (e: Exception) {
            teardown()
        }
    }

    private fun teardown(byUser: Boolean = false) {
        if (stopped) return
        stopped = true
        runCatching { displays.unregisterDisplayListener(rotated) }
        runCatching { projection.unregisterCallback(projected) }
        runCatching { codec?.stop() }
        runCatching { codec?.release() }
        runCatching { display?.release() }
        runCatching { surface?.release() }
        runCatching { projection.stop() }
        if (byUser) runCatching { write(FLAG_STOPPED, 0, ByteArray(0)) }
        runCatching { out.close() } // Rust reads the end
        Capture.ended(this)
        thread.quitSafely()
    }

    @Suppress("DEPRECATION") // WindowMetrics needs a visual context; the service has none.
    private fun screenSize(): Pair<Int, Int> {
        val metrics = DisplayMetrics()
        displays.getDisplay(Display.DEFAULT_DISPLAY).getRealMetrics(metrics)
        return metrics.widthPixels to metrics.heightPixels
    }

    private fun MediaFormat.bytes(key: String): ByteArray {
        val buffer = getByteBuffer(key) ?: return ByteArray(0)
        return ByteArray(buffer.remaining()).also { buffer.duplicate().get(it) }
    }

    private companion object {
        const val KEY_INTERVAL_SECONDS = 10
        const val KEEP_ALIVE_US = 1_000_000L
    }
}

internal const val FLAG_KEY = 1
internal const val FLAG_CONFIG = 2
internal const val FLAG_STOPPED = 4

/** Long edge cap of a shared picture. */
internal const val MAX_LONG_EDGE = 1920

/** One pipe record, as android/capture.rs reads it. */
internal fun record(flags: Int, ptsUs: Long, payload: ByteArray): ByteArray =
    ByteBuffer.allocate(13 + payload.size).putInt(payload.size).put(flags.toByte()).putLong(ptsUs).put(payload).array()

/**
 * [w] x [h] scaled to fit [maxW] x [maxH] in either orientation and [MAX_LONG_EDGE], then to
 * [scalePct]; never up, even sides (encoders need them).
 */
internal fun fit(w: Int, h: Int, maxW: Int, maxH: Int, scalePct: Int): Pair<Int, Int> {
    val long = maxOf(w, h).toDouble()
    val short = minOf(w, h).toDouble()
    val fits = minOf(1.0, minOf(maxOf(maxW, maxH), MAX_LONG_EDGE) / long, minOf(maxW, maxH) / short)
    val scale = fits * scalePct / 100.0
    fun even(side: Int) = maxOf(2, (side * scale).toInt() and 1.inv())
    return even(w) to even(h)
}

/** The NAL units of an Annex-B stream (start codes removed); one unit if it has no start code. */
internal fun nalUnits(stream: ByteArray): List<ByteArray> {
    val starts = mutableListOf<Pair<Int, Int>>() // start code begins, unit begins
    var i = 0
    while (i + 2 < stream.size) {
        if (stream[i] == 0.toByte() && stream[i + 1] == 0.toByte() && stream[i + 2] == 1.toByte()) {
            starts += (if (i > 0 && stream[i - 1] == 0.toByte()) i - 1 else i) to i + 3
            i += 3
        } else {
            i++
        }
    }
    if (starts.isEmpty()) return listOf(stream)
    return starts.mapIndexed { n, (_, begin) ->
        stream.copyOfRange(begin, starts.getOrNull(n + 1)?.first ?: stream.size)
    }
}

/** An Annex-B frame with each NAL unit prefixed by its 4-byte length (what an avcC stream carries). */
internal fun lengthPrefixed(stream: ByteArray): ByteArray {
    val out = ByteArrayOutputStream(stream.size + 16)
    val data = DataOutputStream(out)
    for (unit in nalUnits(stream)) {
        data.writeInt(unit.size)
        data.write(unit)
    }
    return out.toByteArray()
}

/** The H.264 avcC record from MediaCodec's csd-0 (SPS) and csd-1 (PPS), 4-byte NAL lengths. */
internal fun avcc(csd0: ByteArray, csd1: ByteArray): ByteArray {
    val units = (nalUnits(csd0) + nalUnits(csd1)).filter { it.isNotEmpty() }
    val sps = units.first { it[0].toInt() and 0x1f == 7 }
    val pps = units.first { it[0].toInt() and 0x1f == 8 }
    val out = ByteArrayOutputStream()
    val data = DataOutputStream(out)
    data.writeByte(1) // version
    data.write(sps, 1, 3) // profile, compatibility, level
    data.writeByte(0xff) // 4-byte NAL lengths
    data.writeByte(0xe1) // one SPS
    data.writeShort(sps.size)
    data.write(sps)
    data.writeByte(1) // one PPS
    data.writeShort(pps.size)
    data.write(pps)
    return out.toByteArray()
}
