package org.byteveda.carrova.platform

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Test

class CaptureTest {
    private fun bytes(vararg values: Int) = ByteArray(values.size) { values[it].toByte() }

    // High profile (0x64), level 3.1 (0x1f): SPS and PPS as MediaCodec hands them, with start codes.
    private val sps = bytes(0x67, 0x64, 0x00, 0x1f, 0xac)
    private val pps = bytes(0x68, 0xee, 0x3c, 0x80)

    @Test
    fun avcc_from_csd() {
        val avcc = avcc(bytes(0, 0, 0, 1) + sps, bytes(0, 0, 0, 1) + pps)
        val expected = bytes(1, 0x64, 0x00, 0x1f, 0xff, 0xe1, 0, 5) + sps + bytes(1, 0, 4) + pps
        assertArrayEquals(expected, avcc)
    }

    @Test
    fun avcc_from_csd0_holding_both() {
        val avcc = avcc(bytes(0, 0, 0, 1) + sps + bytes(0, 0, 1) + pps, ByteArray(0))
        val expected = bytes(1, 0x64, 0x00, 0x1f, 0xff, 0xe1, 0, 5) + sps + bytes(1, 0, 4) + pps
        assertArrayEquals(expected, avcc)
    }

    @Test
    fun frames_carry_length_prefixed_units() {
        val frame = bytes(0, 0, 0, 1, 0x65, 0x88) + bytes(0, 0, 1, 0x41, 0x9a, 0x01)
        assertArrayEquals(bytes(0, 0, 0, 2, 0x65, 0x88, 0, 0, 0, 3, 0x41, 0x9a, 0x01), lengthPrefixed(frame))
    }

    @Test
    fun record_is_big_endian() {
        val record = record(FLAG_KEY, 0x0102, bytes(0xaa))
        assertArrayEquals(bytes(0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 0, 1, 2, 0xaa), record)
    }

    @Test
    fun stop_record_is_empty_with_its_flag() {
        // android/capture.rs reads flag 4 as the user's Stop.
        assertArrayEquals(bytes(0, 0, 0, 0, 4, 0, 0, 0, 0, 0, 0, 0, 0), record(FLAG_STOPPED, 0, ByteArray(0)))
    }

    @Test
    fun fit_caps_the_long_edge() {
        assertEquals(1080 to 1920, fit(1440, 2560, 3840, 2160, 100))
        assertEquals(1920 to 864, fit(2400, 1080, 1920, 1080, 100))
    }

    @Test
    fun fit_never_scales_up_and_keeps_sides_even() {
        assertEquals(720 to 1280, fit(720, 1280, 1920, 1080, 100))
        assertEquals(540 to 960, fit(720, 1280, 1920, 1080, 75))
        assertEquals(400 to 300, fit(401, 301, 1920, 1080, 100))
    }
}
